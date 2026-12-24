use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    path::{Path, PathBuf},
};

use charasprite_format::{
    Component, DataId, ExtraArt, FORMAT, OutlineType, Package, PackageId, Palette, Readable, Rig,
    View, from_str, is_valid_name,
};

use crate::{
    images::{ImageCache, limits},
    validate,
};

/// 素材の問題。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// パッケージのIDかフォルダ。
    pub package: String,
    /// パッケージの中のファイル。
    pub file: String,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}: {}", self.package, self.file, self.message)
    }
}

#[derive(Debug, thiserror::Error)]
#[error("`{path}` を読めません: {source}")]
pub struct LoadError {
    pub path: PathBuf,
    pub source: std::io::Error,
}

/// 1つのパッケージの中身。どのデータも、キーは名前(`id`)。
#[derive(Debug, Clone)]
pub struct PackageData {
    pub dir: PathBuf,
    pub manifest: Package,
    pub rigs: BTreeMap<String, Rig>,
    pub views: BTreeMap<String, View>,
    pub body_types: BTreeMap<String, OutlineType>,
    pub head_types: BTreeMap<String, OutlineType>,
    pub palettes: BTreeMap<String, Palette>,
    pub components: BTreeMap<String, Component>,
    pub arts: BTreeMap<String, ExtraArt>,
}

impl PackageData {
    /// ファイルを読む。確かめるのは、書式とファイル名だけ。
    pub fn read(dir: &Path) -> Result<Self, Vec<Problem>> {
        let mut reader = Reader {
            dir,
            files: 0,
            problems: Vec::new(),
        };
        let manifest: Option<Package> = reader.parse(&dir.join("package.ron"), "package.ron");
        macro_rules! folder {
            ($name:literal, $type:ty) => {
                reader.folder($name, |data: &$type| &data.id)
            };
        }
        let rigs = folder!("rigs", Rig);
        let views = folder!("views", View);
        let body_types = folder!("body_types", OutlineType);
        let head_types = folder!("head_types", OutlineType);
        let palettes = folder!("palettes", Palette);
        let components = folder!("components", Component);
        let arts = folder!("arts", ExtraArt);
        match manifest {
            Some(manifest) if reader.problems.is_empty() => Ok(PackageData {
                dir: dir.to_owned(),
                manifest,
                rigs,
                views,
                body_types,
                head_types,
                palettes,
                components,
                arts,
            }),
            _ => Err(reader.problems),
        }
    }
}

struct Reader<'a> {
    dir: &'a Path,
    files: usize,
    problems: Vec<Problem>,
}

impl Reader<'_> {
    fn problem(&mut self, file: &str, message: impl fmt::Display) {
        self.problems.push(Problem {
            package: self.dir.display().to_string(),
            file: file.to_owned(),
            message: message.to_string(),
        });
    }

    fn parse<T: Readable>(&mut self, path: &Path, label: &str) -> Option<T> {
        let text = fs::metadata(path).and_then(|meta| {
            if meta.len() > limits::RON_BYTES {
                return Err(std::io::Error::other("ファイルが大きすぎます"));
            }
            fs::read_to_string(path)
        });
        let result = text
            .map_err(|e| e.to_string())
            .and_then(|text| from_str(&text).map_err(|e| e.to_string()));
        result.map_err(|e| self.problem(label, e)).ok()
    }

    fn folder<T: Readable>(
        &mut self,
        name: &str,
        id: impl Fn(&T) -> &String,
    ) -> BTreeMap<String, T> {
        let mut found = BTreeMap::new();
        let folder = self.dir.join(name);
        if !folder.exists() {
            return found;
        }
        let mut paths = match list(&folder) {
            Ok(paths) => paths,
            Err(e) => {
                self.problem(name, e);
                return found;
            }
        };
        paths.retain(|path| path.extension().is_some_and(|e| e == "ron"));
        self.files += paths.len();
        if self.files > limits::FILES {
            self.problem(name, "ファイルが多すぎます");
            return found;
        }
        for path in paths {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let label = format!("{name}/{stem}.ron");
            let Some(data) = self.parse::<T>(&path, &label) else {
                continue;
            };
            if !is_valid_name(id(&data)) {
                self.problem(&label, format!("`{}` は名前に使えません", id(&data)));
            } else if *id(&data) != stem {
                let message = format!("`id` が `{}` で、ファイル名と違います", id(&data));
                self.problem(&label, message);
            } else {
                found.insert(stem.into_owned(), data);
            }
        }
        found
    }
}

fn list(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    Ok(paths)
}

/// 検証を通ったパッケージの集まり。
#[derive(Debug, Default)]
pub struct Library {
    packages: BTreeMap<PackageId, PackageData>,
    excluded: BTreeMap<String, Vec<Problem>>,
    warnings: Vec<Problem>,
    pub(crate) images: ImageCache,
}

macro_rules! lookup {
    ($($method:ident, $field:ident, $type:ty;)*) => {$(
        pub fn $method(&self, id: &DataId) -> Option<&$type> {
            self.package(id.package())?.$field.get(id.name())
        }
    )*};
}

impl Library {
    /// `packages/` を読む。問題のあるパッケージと、それに依存するものだけを除外する。
    /// 除外した理由は [`Library::excluded`] で分かる。
    pub fn load(packages: impl AsRef<Path>) -> Result<Self, LoadError> {
        let root = packages.as_ref();
        let mut library = Library::default();
        let mut waiting = BTreeMap::new();
        for (dir, folder) in package_dirs(root)? {
            let result = PackageData::read(&dir).and_then(|data| {
                let mut messages = Vec::new();
                let manifest = &data.manifest;
                if manifest.id.to_string() != folder {
                    messages.push(format!("`id` が `{}` で、フォルダと違います", manifest.id));
                }
                if manifest.format != FORMAT {
                    messages.push(format!("データ形式の版 {} には未対応です", manifest.format));
                }
                if manifest.license.trim().is_empty() {
                    messages.push("`license` が空です".to_owned());
                }
                if manifest.credits.is_empty()
                    || manifest.credits.iter().any(|c| c.name.trim().is_empty())
                {
                    messages.push("`credits` に名前がありません".to_owned());
                }
                if messages.is_empty() {
                    Ok(data)
                } else {
                    Err(problems(&folder, "package.ron", messages))
                }
            });
            match result {
                Ok(data) => {
                    waiting.insert(data.manifest.id.clone(), data);
                }
                Err(mut problems) => {
                    for problem in &mut problems {
                        problem.package = folder.clone();
                    }
                    library.excluded.insert(folder, problems);
                }
            }
        }
        library.add_in_order(waiting);
        Ok(library)
    }

    /// 依存先から順に検証して加える。
    fn add_in_order(&mut self, mut waiting: BTreeMap<PackageId, PackageData>) {
        while !waiting.is_empty() {
            let ready = waiting
                .iter()
                .find(|(_, data)| {
                    let mut requires = data.manifest.requires.keys();
                    !requires.any(|id| waiting.contains_key(id))
                })
                .map(|(id, _)| id.clone());
            let Some(id) = ready else {
                // 残りはすべて、循環しているか、循環に依存している
                for id in waiting.into_keys() {
                    let message = vec!["依存が循環しています".to_owned()];
                    let id = id.to_string();
                    self.excluded
                        .insert(id.clone(), problems(&id, "package.ron", message));
                }
                return;
            };
            let data = waiting.remove(&id).expect("一覧から選んだ");
            self.add(id, data);
        }
    }

    fn add(&mut self, id: PackageId, data: PackageData) {
        let label = id.to_string();
        let mut messages = Vec::new();
        for (required, version) in &data.manifest.requires {
            match self.packages.get(required) {
                Some(found) if found.manifest.version.satisfies(*version) => {}
                Some(found) => messages.push(format!(
                    "`{required}` の {version} が必要ですが、{} があります",
                    found.manifest.version
                )),
                None if self.excluded.contains_key(&required.to_string()) => {
                    messages.push(format!("依存する `{required}` に問題があります"));
                }
                None => messages.push(format!("依存する `{required}` がありません")),
            }
        }
        if !messages.is_empty() {
            let found = problems(&label, "package.ron", messages);
            self.excluded.insert(label, found);
            return;
        }
        self.packages.insert(id.clone(), data);
        let report = validate::package(self, &id);
        if report.errors.is_empty() {
            self.warnings.extend(report.warnings);
        } else {
            self.packages.remove(&id);
            self.excluded.insert(label, report.errors);
        }
    }

    pub fn packages(&self) -> &BTreeMap<PackageId, PackageData> {
        &self.packages
    }

    pub fn package(&self, id: &PackageId) -> Option<&PackageData> {
        self.packages.get(id)
    }

    /// 除外したパッケージと、その理由。
    pub fn excluded(&self) -> &BTreeMap<String, Vec<Problem>> {
        &self.excluded
    }

    pub fn warnings(&self) -> &[Problem] {
        &self.warnings
    }

    lookup! {
        rig, rigs, Rig;
        view, views, View;
        body_type, body_types, OutlineType;
        head_type, head_types, OutlineType;
        palette, palettes, Palette;
        component, components, Component;
        extra_art, arts, ExtraArt;
    }

    /// ある骨組みのビューのID。
    pub fn views_of(&self, rig: &DataId) -> Vec<DataId> {
        self.packages
            .iter()
            .flat_map(|(id, data)| {
                data.views
                    .values()
                    .filter(|view| view.rig == *rig)
                    .filter_map(|view| id.data(&view.id))
            })
            .collect()
    }
}

fn problems(package: &str, file: &str, messages: Vec<String>) -> Vec<Problem> {
    messages
        .into_iter()
        .map(|message| Problem {
            package: package.to_owned(),
            file: file.to_owned(),
            message,
        })
        .collect()
}

/// `packages/@namespace/package` のフォルダと、対応するID。
fn package_dirs(root: &Path) -> Result<BTreeSet<(PathBuf, String)>, LoadError> {
    let list = |dir: &Path| {
        list(dir).map_err(|source| LoadError {
            path: dir.to_owned(),
            source,
        })
    };
    let name = |path: &Path| {
        let name = path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    let mut found = BTreeSet::new();
    for namespace in list(root)? {
        if !namespace.is_dir() || !name(&namespace).starts_with('@') {
            continue;
        }
        for package in list(&namespace)? {
            if package.is_dir() {
                let id = format!("{}/{}", name(&namespace), name(&package));
                found.insert((package, id));
            }
        }
    }
    Ok(found)
}
