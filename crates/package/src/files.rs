use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::Path,
};

use charasprite_format::{
    DATA_FOLDERS, FORMAT, PACKAGE_FILE, Package, file_name, from_str, is_reserved_name,
    is_valid_name, limits,
};

use crate::{ContentHash, EXTENSION, Error};

/// Bytes in the path of a file.
const PATH_BYTES: usize = 200;

/// The files of one version of a package, in memory.
#[derive(Debug, Clone, PartialEq)]
pub struct PackageFiles {
    manifest: Package,
    /// Text of the files by path, such as `components/coat.chara-component.yaml`.
    files: BTreeMap<String, String>,
}

impl PackageFiles {
    /// Reads the files of a package from its folder. Also returns the paths that are not part of a
    /// package and were left out. Those of folders end with `/`.
    pub fn from_folder(dir: &Path) -> Result<(Self, Vec<String>), Error> {
        let mut files = Files::default();
        let mut left_out = Vec::new();
        let mut waiting = vec![String::new()];
        while let Some(folder) = waiting.pop() {
            let error = |source| Error::Io {
                path: dir.join(&folder).display().to_string(),
                source,
            };
            for entry in fs::read_dir(dir.join(&folder)).map_err(error)? {
                let entry = entry.map_err(error)?;
                let path = format!("{folder}{}", entry.file_name().to_string_lossy());
                // Does not follow links
                let kind = entry.file_type().map_err(error)?;
                if !is_known_folder(&path) && !is_known_file(&path) {
                    left_out.push(if kind.is_dir() { path + "/" } else { path });
                } else if kind.is_dir() && is_known_folder(&path) {
                    waiting.push(path + "/");
                } else if kind.is_file() && is_known_file(&path) {
                    let text = read(&entry.path(), &path)?;
                    files.add(path, text.replace("\r\n", "\n"))?;
                } else {
                    let message = "must be a regular file or folder, not a link".to_owned();
                    return Err(Error::File { path, message });
                }
            }
        }
        left_out.sort();
        Ok((files.finish()?, left_out))
    }

    pub fn manifest(&self) -> &Package {
        &self.manifest
    }

    /// The path and the text of each file, sorted by path.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files.iter().map(|(path, text)| (&path[..], &text[..]))
    }

    pub fn content_hash(&self) -> ContentHash {
        ContentHash::of(self.iter())
    }

    /// The usual file name of the archive, such as `alice-winter-clothes-1.2.0.charapack`.
    pub fn archive_name(&self) -> String {
        let (id, version) = (&self.manifest.id, self.manifest.version);
        let (namespace, name) = (id.namespace(), id.name());
        format!("{namespace}-{name}-{version}.{EXTENSION}")
    }

    /// Writes the files to a new folder. If it fails, the folder may be left incomplete.
    pub fn write_to(&self, dir: &Path) -> Result<(), Error> {
        let write = |path: &Path, result: io::Result<()>| {
            result.map_err(|source| Error::Io {
                path: path.display().to_string(),
                source,
            })
        };
        write(dir, fs::create_dir(dir))?;
        for (path, text) in &self.files {
            let path = dir.join(path);
            if let Some(folder) = path.parent() {
                write(folder, fs::create_dir_all(folder))?;
            }
            write(&path, fs::write(&path, text))?;
        }
        Ok(())
    }
}

/// Files being collected. Accepts only what a package can contain.
#[derive(Default)]
pub(crate) struct Files {
    files: BTreeMap<String, String>,
    /// Number of files in the folders. Those next to the manifest are not counted when loading either.
    in_folders: usize,
}

impl Files {
    pub(crate) fn add(&mut self, path: String, text: String) -> Result<(), Error> {
        let problem = if !is_known_file(&path) {
            return Err(Error::Unexpected(path));
        } else if path.len() > PATH_BYTES {
            "the path is too long"
        } else if path.split('/').any(is_reserved_name) {
            "the path has a name that Windows reserves"
        } else if text.contains('\r') {
            "the lines must end with LF"
        } else if self.files.contains_key(&path) {
            "the file appears twice"
        } else {
            self.in_folders += usize::from(path.contains('/'));
            self.files.insert(path, text);
            if self.in_folders > limits::FILES {
                return Err(Error::TooLarge("there are too many files".to_owned()));
            }
            return Ok(());
        };
        let message = problem.to_owned();
        Err(Error::File { path, message })
    }

    pub(crate) fn finish(self) -> Result<PackageFiles, Error> {
        let text = self.files.get(PACKAGE_FILE);
        let text = text.ok_or(Error::Missing(PACKAGE_FILE))?;
        let manifest: Package = from_str(text).map_err(|e| Error::File {
            path: PACKAGE_FILE.to_owned(),
            message: e.to_string(),
        })?;
        if manifest.format != FORMAT {
            return Err(Error::Format(manifest.format));
        }
        Ok(PackageFiles {
            manifest,
            files: self.files,
        })
    }
}

/// Reads text up to the limit on the size of a file.
fn read(file: &Path, path: &str) -> Result<String, Error> {
    let mut bytes = Vec::new();
    fs::File::open(file)
        .and_then(|file| file.take(limits::FILE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|source| Error::Io {
            path: path.to_owned(),
            source,
        })?;
    text(path, bytes)
}

pub(crate) fn text(path: &str, bytes: Vec<u8>) -> Result<String, Error> {
    if bytes.len() as u64 > limits::FILE_BYTES {
        return Err(Error::TooLarge(path.to_owned()));
    }
    String::from_utf8(bytes).map_err(|_| Error::File {
        path: path.to_owned(),
        message: "not UTF-8 text".to_owned(),
    })
}

/// Whether a folder can contain files of a package.
fn is_known_folder(path: &str) -> bool {
    let mut parts = path.split('/');
    parts.next().is_some_and(|name| DATA_FOLDERS.contains(&name))
        && parts.clone().all(is_valid_name)
        // The first one belongs to a file, and the drawings are in those inside it
        && parts.count() <= limits::FOLDERS + 1
}

fn is_known_file(path: &str) -> bool {
    let Some((folder, file)) = path.rsplit_once('/') else {
        return [PACKAGE_FILE, "README.md", "LICENSE"].contains(&path);
    };
    if DATA_FOLDERS.contains(&folder) {
        let name = file.strip_suffix(&file_name(folder, ""));
        return name.is_some_and(is_valid_name);
    }
    is_known_folder(folder) && folder.split('/').count() > 2 && is_drawing(file)
}

/// Whether the name is like `0.pixels.txt`.
fn is_drawing(file: &str) -> bool {
    let Some((number, content)) = file.split_once('.') else {
        return false;
    };
    ["pixels.txt", "shade.txt", "cast.txt"].contains(&content)
        // `01` would be another name for `1`
        && number.parse::<u32>().is_ok_and(|n| n < limits::FRAMES && n.to_string() == number)
}
