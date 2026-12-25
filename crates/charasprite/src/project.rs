use std::{
    collections::BTreeMap,
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

use charasprite_format::{CharacterDef, FORMAT, Look, ProjectDef, Readable, from_str, to_string};

use crate::{
    Character, CharacterProblem, Library, LoadError,
    character::{Dependencies, check_dependency, check_file},
    drawing::read_text,
};

const MANIFEST: &str = "charasprite.yaml";
const CHARACTER: &str = ".chara.yaml";
const LOOK: &str = ".chara-look.yaml";

/// Why a project cannot be used at all.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("{MANIFEST}: {0}")]
    Manifest(String),
    #[error("cannot read the project folder: {0}")]
    Folder(#[from] std::io::Error),
    #[error(transparent)]
    Library(#[from] LoadError),
}

/// A problem in one file of a project.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{file}: {message}")]
pub struct FileProblem {
    pub file: String,
    pub message: String,
}

/// Why a look was not saved. Nothing changes then.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("`{0}` cannot be used as a file name")]
    Name(String),
    #[error("look `{0}` already exists")]
    Exists(String),
    #[error("look `{0}` does not exist")]
    Missing(String),
    #[error("the file of look `{0}` was changed after it was loaded")]
    Changed(String),
    #[error("{}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))]
    Invalid(Vec<CharacterProblem>),
    #[error("{0}")]
    Write(String),
}

/// A folder with `charasprite.yaml`, `packages/`, characters and their looks.
#[derive(Debug)]
pub struct Project {
    dir: PathBuf,
    library: Arc<Library>,
    dependencies: Arc<Dependencies>,
    characters: BTreeMap<String, CharacterDef>,
    looks: BTreeMap<String, Look>,
    /// Contents of the files of the looks when they were read or saved.
    texts: BTreeMap<String, String>,
    problems: Vec<FileProblem>,
}

impl Project {
    /// Reads the project. Leaves out the files that cannot be read, with the reasons in
    /// [`Project::problems`].
    pub fn load(dir: impl AsRef<Path>) -> Result<Self, ProjectError> {
        let dir = dir.as_ref();
        let def: ProjectDef = read(&dir.join(MANIFEST)).map_err(ProjectError::Manifest)?;
        if def.format != FORMAT {
            let problem = CharacterProblem::Format(def.format);
            return Err(ProjectError::Manifest(problem.to_string()));
        }
        let mut project = Project {
            dir: dir.to_owned(),
            library: Arc::new(Library::load(dir.join("packages"))?),
            dependencies: Arc::new(def.dependencies),
            characters: BTreeMap::new(),
            looks: BTreeMap::new(),
            texts: BTreeMap::new(),
            problems: Vec::new(),
        };
        let mut files = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            files.push((
                entry.file_name().to_string_lossy().into_owned(),
                entry.path(),
            ));
        }
        files.sort();
        for (file, path) in files {
            let result = if let Some(name) = file.strip_suffix(CHARACTER) {
                read(&path).map(|def| drop(project.characters.insert(name.to_owned(), def)))
            } else if let Some(name) = file.strip_suffix(LOOK) {
                read_text(&path).and_then(|text| {
                    let look = from_str(&text).map_err(|e| e.to_string())?;
                    project.looks.insert(name.to_owned(), look);
                    project.texts.insert(name.to_owned(), text);
                    Ok(())
                })
            } else {
                continue;
            };
            if let Err(message) = result {
                project.problems.push(FileProblem { file, message });
            }
        }
        project.check();
        Ok(project)
    }

    /// Checks everything except what the looks wear, which is checked by [`Project::wear`].
    fn check(&mut self) {
        let mut found = Vec::new();
        for (id, required) in &*self.dependencies {
            if let Some(problem) = check_dependency(&self.library, id, *required) {
                found.push((MANIFEST.to_owned(), problem.to_string()));
            }
        }
        for (name, def) in &self.characters {
            let file = format!("{name}{CHARACTER}");
            for problem in check_file(&self.library, &self.dependencies, def) {
                found.push((file.clone(), problem.to_string()));
            }
            let message = match self.looks.get(&def.default) {
                None => format!("look `{}` does not exist", def.default),
                Some(look) if look.character != *name => {
                    format!("look `{}` is for `{}`", def.default, look.character)
                }
                Some(_) => continue,
            };
            found.push((file, message));
        }
        for (name, look) in &self.looks {
            if !self.characters.contains_key(&look.character) {
                let problem = CharacterProblem::UnknownCharacter(look.character.clone());
                found.push((format!("{name}{LOOK}"), problem.to_string()));
            }
        }
        let found = found.into_iter();
        self.problems
            .extend(found.map(|(file, message)| FileProblem { file, message }));
    }

    pub fn library(&self) -> &Arc<Library> {
        &self.library
    }

    /// The packages that the characters can use and the minimum versions required.
    pub fn dependencies(&self) -> &Arc<Dependencies> {
        &self.dependencies
    }

    /// The characters by name, which is the file name without `.chara.yaml`.
    pub fn characters(&self) -> &BTreeMap<String, CharacterDef> {
        &self.characters
    }

    /// The looks by name, which is the file name without `.chara-look.yaml`.
    pub fn looks(&self) -> &BTreeMap<String, Look> {
        &self.looks
    }

    /// Problems in the files, except those of the packages and of what the looks wear.
    pub fn problems(&self) -> &[FileProblem] {
        &self.problems
    }

    /// The character wearing one of the looks in the project. `None` if there is no such look.
    pub fn open(&self, look: &str) -> Option<Result<Character, Vec<CharacterProblem>>> {
        Some(self.wear(self.looks.get(look)?.clone()))
    }

    /// The character wearing any look, such as one in saved data.
    pub fn wear(&self, look: Look) -> Result<Character, Vec<CharacterProblem>> {
        let Some(def) = self.characters.get(&look.character) else {
            return Err(vec![CharacterProblem::UnknownCharacter(look.character)]);
        };
        let (library, dependencies) = (self.library.clone(), self.dependencies.clone());
        Character::new(library, dependencies, def.clone(), look)
    }

    /// Writes over a look of the project. Comments and anchors in the file are not kept.
    ///
    /// Fails if the file was changed by something else after it was loaded.
    pub fn save_look(&mut self, name: &str, look: Look) -> Result<(), SaveError> {
        let old = self.texts.get(name);
        let old = old.ok_or_else(|| SaveError::Missing(name.to_owned()))?;
        let text = self.write_look(&look)?;
        let path = self.look_path(name);
        if read_text(&path).map_err(SaveError::Write)? != *old {
            return Err(SaveError::Changed(name.to_owned()));
        }
        // Replaced at once, so that a failure while writing does not break the file
        let temporary = self.dir.join(format!(".{name}{LOOK}.tmp"));
        let written = fs::write(&temporary, &text).and_then(|()| fs::rename(&temporary, &path));
        if let Err(error) = written {
            let _ = fs::remove_file(&temporary);
            return Err(SaveError::Write(error.to_string()));
        }
        self.keep_look(name, look, text);
        Ok(())
    }

    /// Adds a look to the project in a new file.
    pub fn add_look(&mut self, name: &str, look: Look) -> Result<(), SaveError> {
        if !is_file_name(name) {
            return Err(SaveError::Name(name.to_owned()));
        }
        let text = self.write_look(&look)?;
        let path = self.look_path(name);
        let file = fs::File::create_new(&path);
        let mut file = file.map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => SaveError::Exists(name.to_owned()),
            _ => SaveError::Write(error.to_string()),
        })?;
        if let Err(error) = file.write_all(text.as_bytes()) {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(SaveError::Write(error.to_string()));
        }
        self.keep_look(name, look, text);
        Ok(())
    }

    /// Whether the file of a look has comments, which are lost by [`Project::save_look`].
    pub fn has_comments(&self, look: &str) -> bool {
        self.texts.get(look).is_some_and(|text| {
            let mut lines = text.lines();
            lines.any(|line| line.starts_with('#') || line.contains(" #"))
        })
    }

    fn look_path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}{LOOK}"))
    }

    /// The text of a look that can be worn.
    fn write_look(&self, look: &Look) -> Result<String, SaveError> {
        self.wear(look.clone()).map_err(SaveError::Invalid)?;
        to_string(look).map_err(|e| SaveError::Write(e.to_string()))
    }

    fn keep_look(&mut self, name: &str, look: Look, text: String) {
        self.looks.insert(name.to_owned(), look);
        self.texts.insert(name.to_owned(), text);
    }
}

fn read<T: Readable>(path: &Path) -> Result<T, String> {
    from_str(&read_text(path)?).map_err(|e| e.to_string())
}

/// Whether the text can be the first part of a file name on every platform.
fn is_file_name(name: &str) -> bool {
    let reserved = |name: &str| {
        let name = name.to_ascii_uppercase();
        let port = name.strip_prefix("COM").or(name.strip_prefix("LPT"));
        matches!(&name[..], "CON" | "PRN" | "AUX" | "NUL")
            || port.is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
    };
    !name.is_empty()
        && name.len() <= 200
        && name.trim() == name
        && !name.starts_with('.')
        && !name.contains(|c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c))
        && !reserved(name.split('.').next().unwrap_or_default())
}
