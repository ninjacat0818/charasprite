use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    path::{Path, PathBuf},
};

use charasprite_format::{
    Component, DataId, ExtraArt, FORMAT, GridName, Package, PackageId, Readable, References, Rig,
    Shape, Version, View, from_str, is_valid_name,
};

use crate::{
    drawing::{Drawing, Drawings, ShadowFile, read_grid, read_text},
    limits, validate,
};

/// A problem in an asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// Folder of the package.
    pub package: String,
    /// File in the package.
    pub file: String,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}: {}", self.package, self.file, self.message)
    }
}

#[derive(Debug, thiserror::Error)]
#[error("cannot read `{path}`: {source}")]
pub struct LoadError {
    pub path: PathBuf,
    pub source: std::io::Error,
}

/// Contents of one package. Every key is a name (`id`).
#[derive(Debug, Clone)]
pub struct PackageData {
    pub manifest: Package,
    pub rigs: BTreeMap<String, Rig>,
    pub views: BTreeMap<String, View>,
    pub shapes: BTreeMap<String, Shape>,
    pub components: BTreeMap<String, Component>,
    pub arts: BTreeMap<String, ExtraArt>,
    /// The drawings that belong to each file, by its folder and name, such as `components/coat`.
    drawings: BTreeMap<String, Drawings>,
}

impl PackageData {
    /// The drawings that belong to a file, such as `coat` in `components`.
    pub fn drawings(&self, folder: &str, name: &str) -> &Drawings {
        static NONE: Drawings = BTreeMap::new();
        self.drawings
            .get(&format!("{folder}/{name}"))
            .unwrap_or(&NONE)
    }

    /// Reads the files. Checks only their syntax and file names.
    pub fn read(dir: &Path) -> Result<Self, Vec<Problem>> {
        let mut reader = Reader {
            dir,
            files: 0,
            drawings: BTreeMap::new(),
            problems: Vec::new(),
        };
        let manifest: Option<Package> =
            reader.parse(&dir.join("chara-package.yaml"), "chara-package.yaml");
        macro_rules! folder {
            ($name:literal, $type:ty) => {
                reader.folder($name, |data: &$type| &data.id)
            };
        }
        let rigs = folder!("rigs", Rig);
        let views = folder!("views", View);
        let shapes = folder!("shapes", Shape);
        let components = folder!("components", Component);
        let arts = folder!("arts", ExtraArt);
        match manifest {
            Some(manifest) if reader.problems.is_empty() => Ok(PackageData {
                manifest,
                rigs,
                views,
                shapes,
                components,
                arts,
                drawings: reader.drawings,
            }),
            _ => Err(reader.problems),
        }
    }

    /// The ID including the series.
    fn id(&self) -> PackageId {
        self.manifest.id.at(self.manifest.version.series())
    }

    /// Determines the series of the references from `dependencies`. Leaves those not in `dependencies` undetermined.
    fn bind(&mut self) {
        let own = self.id();
        let dependencies = &self.manifest.dependencies;
        let mut bind = |id: &mut PackageId| {
            if *id == self.manifest.id {
                *id = own.clone();
            } else if let Some(version) = dependencies.get(id) {
                *id = id.at(version.series());
            }
        };
        macro_rules! each {
            ($($field:ident)*) => {$(
                for data in self.$field.values_mut() {
                    data.each_package(&mut bind);
                }
            )*};
        }
        each!(views shapes components arts);
    }
}

struct Reader<'a> {
    dir: &'a Path,
    files: usize,
    drawings: BTreeMap<String, Drawings>,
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
        let result = read_text(path).and_then(|text| from_str(&text).map_err(|e| e.to_string()));
        result.map_err(|e| self.problem(label, e)).ok()
    }

    /// The files and the folders directly in a folder of the package, with their names.
    fn entries(&mut self, folder: &str) -> (Vec<(PathBuf, String)>, Vec<String>) {
        let path = self.dir.join(folder);
        let (mut files, mut folders) = (Vec::new(), Vec::new());
        if !path.exists() {
            return (files, folders);
        }
        let paths = match list(&path) {
            Ok(paths) => paths,
            Err(e) => {
                self.problem(folder, e);
                return (files, folders);
            }
        };
        for path in paths {
            let name = path.file_name().unwrap_or_default();
            let name = name.to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(name);
            } else {
                files.push((path, name));
            }
        }
        self.files += files.len();
        if self.files > limits::FILES {
            self.problem(folder, "too many files");
            return (Vec::new(), Vec::new());
        }
        (files, folders)
    }

    fn folder<T: Readable>(
        &mut self,
        name: &str,
        id: impl Fn(&T) -> &String,
    ) -> BTreeMap<String, T> {
        let mut found = BTreeMap::new();
        let (files, folders) = self.entries(name);
        for owner in folders {
            let folder = format!("{name}/{owner}");
            let yaml = file_name(name, &owner);
            if files.iter().any(|(_, file)| *file == yaml) {
                let drawings = self.drawings_in(&folder);
                self.drawings.insert(folder, drawings);
            } else {
                let message = format!("there is no `{yaml}` next to the folder");
                self.problem(&folder, message);
            }
        }
        for (path, file) in files {
            let label = format!("{name}/{file}");
            let suffix = file_name(name, "");
            let Some(stem) = file.strip_suffix(&suffix) else {
                if file.ends_with(".yaml") || file.ends_with(".yml") {
                    self.problem(&label, format!("the file name must end with `{suffix}`"));
                }
                continue;
            };
            let Some(data) = self.parse::<T>(&path, &label) else {
                continue;
            };
            if !is_valid_name(id(&data)) {
                self.problem(&label, format!("`{}` cannot be used as a name", id(&data)));
            } else if *id(&data) != stem {
                let message = format!("`id` is `{}`, which differs from the file name", id(&data));
                self.problem(&label, message);
            } else {
                found.insert(stem.to_owned(), data);
            }
        }
        found
    }

    /// Reads the pixels in the folder that belongs to a file. Only finds the shadows.
    fn drawings_in(&mut self, owner: &str) -> Drawings {
        let mut found = Drawings::new();
        let mut waiting = vec![String::new()];
        while let Some(name) = waiting.pop() {
            // The names start with `/`, except for the folder itself
            let folder = format!("{owner}{name}");
            if name.matches('/').count() > limits::FOLDERS {
                self.problem(&folder, "the folders are nested too deeply");
                break;
            }
            let (mut files, folders) = self.entries(&folder);
            waiting.extend(folders.iter().map(|inner| format!("{name}/{inner}")));
            files.retain(|(_, file)| file.ends_with(".txt"));
            if files.is_empty() {
                continue;
            }
            let Some(name) = name.strip_prefix('/') else {
                let message = "drawings must be in a folder inside this one, such as `stand/down`";
                self.problem(&folder, message);
                continue;
            };
            match name.parse::<GridName>() {
                Ok(name) => {
                    let drawings = self.numbered(&folder, files);
                    found.insert(name, drawings);
                }
                Err(e) => self.problem(&folder, e),
            }
        }
        found
    }

    /// The drawings of one folder, in the order of their numbers.
    fn numbered(&mut self, folder: &str, files: Vec<(PathBuf, String)>) -> Vec<Drawing> {
        let mut pixels = BTreeMap::new();
        let mut shadows = Vec::new();
        for (path, file) in files {
            let label = format!("{folder}/{file}");
            let mut parts = file.trim_end_matches(".txt").split('.');
            let number = parts.next().unwrap_or_default();
            let content = parts.next().unwrap_or_default();
            // `01` would be another name for `1`
            let number = number
                .parse::<u32>()
                .ok()
                .filter(|n| *n < limits::FRAMES && n.to_string() == number);
            let (Some(number), "pixels" | "shade" | "cast", None) = (number, content, parts.next())
            else {
                let message = "the file name must be a number from 0 followed by `.pixels.txt`, `.shade.txt` or `.cast.txt`";
                self.problem(&label, message);
                continue;
            };
            if content != "pixels" {
                shadows.push((number, content == "shade", ShadowFile::new(path), label));
                continue;
            }
            match read_grid(&path) {
                Ok(grid) => {
                    let drawing = Drawing {
                        pixels: grid,
                        shade: None,
                        cast: None,
                    };
                    pixels.insert(number, drawing);
                }
                Err(e) => self.problem(&label, e),
            }
        }
        for (number, is_shade, file, label) in shadows {
            match pixels.get_mut(&number) {
                Some(drawing) if is_shade => drawing.shade = Some(file),
                Some(drawing) => drawing.cast = Some(file),
                None => self.problem(&label, format!("there is no `{number}.pixels.txt`")),
            }
        }
        if let Some(missing) = (0..).zip(pixels.keys()).find(|(i, n)| i != *n) {
            let missing = missing.0;
            self.problem(folder, format!("`{missing}.pixels.txt` is missing"));
        }
        pixels.into_values().collect()
    }
}

/// The name of a file in a folder of the package, such as `coat.chara-component.yaml` in `components`.
/// The kind of data is in the name so that editors can choose a schema by it.
pub(crate) fn file_name(folder: &str, name: &str) -> String {
    let data = folder.strip_suffix('s').unwrap_or(folder);
    format!("{name}.chara-{data}.yaml")
}

fn list(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    Ok(paths)
}

/// The packages that passed validation. Different series of the same package can be placed side by side.
///
/// IDs passed as arguments must have a series. IDs obtained from [`Library::packages`] or
/// [`Character`] have one. For IDs made from text, use [`Character::resolve`].
///
/// [`Character`]: crate::Character
/// [`Character::resolve`]: crate::Character::resolve
#[derive(Debug, Default)]
pub struct Library {
    packages: BTreeMap<PackageId, PackageData>,
    excluded: BTreeMap<String, Vec<Problem>>,
    warnings: Vec<Problem>,
}

macro_rules! lookup {
    ($($method:ident, $field:ident, $type:ty;)*) => {$(
        pub fn $method(&self, id: &DataId) -> Option<&$type> {
            self.package(id.package())?.$field.get(id.name())
        }
    )*};
}

impl Library {
    /// Reads `packages/`. Excludes only packages with problems and those that depend on them.
    /// The reasons are in [`Library::excluded`].
    ///
    /// The shadows in the drawings are read later, so the files must stay in place.
    pub fn load(packages: impl AsRef<Path>) -> Result<Self, LoadError> {
        let root = packages.as_ref();
        let mut library = Library::default();
        let mut waiting = BTreeMap::new();
        for (dir, folder) in package_dirs(root)? {
            if folder.matches('/').count() == 1 {
                let message = "must be inside a series folder, such as `1` or `0.1`".to_owned();
                let found = problems(&folder, "chara-package.yaml", vec![message]);
                library.excluded.insert(folder, found);
                continue;
            }
            let result = PackageData::read(&dir).and_then(|data| {
                let mut messages = Vec::new();
                let manifest = &data.manifest;
                let expected = data.id().folder();
                if expected != folder {
                    messages.push(format!(
                        "`id` is `{}` and `version` is {}, which differ from the folder (expected `{expected}`)",
                        manifest.id, manifest.version
                    ));
                }
                if manifest.dependencies.contains_key(&manifest.id) {
                    messages.push("`dependencies` cannot contain the package itself".to_owned());
                }
                if manifest.format != FORMAT {
                    messages.push(format!("format version {} is not supported", manifest.format));
                }
                if manifest.license.trim().is_empty() {
                    messages.push("`license` is empty".to_owned());
                }
                if manifest.credits.is_empty()
                    || manifest.credits.iter().any(|c| c.name.trim().is_empty())
                {
                    messages.push("`credits` has no name".to_owned());
                }
                if messages.is_empty() {
                    Ok(data)
                } else {
                    Err(problems(&folder, "chara-package.yaml", messages))
                }
            });
            match result {
                Ok(mut data) => {
                    data.bind();
                    waiting.insert(data.id(), data);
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

    /// Validates and adds packages, dependencies first.
    fn add_in_order(&mut self, mut waiting: BTreeMap<PackageId, PackageData>) {
        while !waiting.is_empty() {
            let ready = waiting
                .iter()
                .find(|(_, data)| {
                    let mut dependencies = data.manifest.dependencies.iter();
                    !dependencies
                        .any(|(id, version)| waiting.contains_key(&id.at(version.series())))
                })
                .map(|(id, _)| id.clone());
            let Some(id) = ready else {
                // Everything left is in a cycle or depends on one
                for id in waiting.into_keys() {
                    let message = vec!["circular dependency".to_owned()];
                    let id = id.folder();
                    self.excluded
                        .insert(id.clone(), problems(&id, "chara-package.yaml", message));
                }
                return;
            };
            let data = waiting.remove(&id).expect("chosen from the list");
            self.add(id, data);
        }
    }

    fn add(&mut self, id: PackageId, data: PackageData) {
        let label = id.folder();
        let mut messages = Vec::new();
        for (required, version) in &data.manifest.dependencies {
            let bound = required.at(version.series());
            let found = self.version(&bound);
            if found.is_some_and(|found| found.satisfies(*version)) {
                continue;
            }
            messages.push(if self.excluded.contains_key(&bound.folder()) {
                format!("dependency `{}` has problems", bound.folder())
            } else {
                format!(
                    "`{required}` {version} is required, but {}",
                    found_text(&self.versions(required))
                )
            });
        }
        if !messages.is_empty() {
            let found = problems(&label, "chara-package.yaml", messages);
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

    pub(crate) fn version(&self, id: &PackageId) -> Option<Version> {
        Some(self.package(id)?.manifest.version)
    }

    /// The loaded series of the same package, oldest first.
    pub fn series_of(&self, id: &PackageId) -> impl DoubleEndedIterator<Item = &PackageId> {
        let id = id.without_series();
        self.packages
            .keys()
            .filter(move |found| found.without_series() == id)
    }

    pub(crate) fn versions(&self, id: &PackageId) -> Vec<Version> {
        self.series_of(id)
            .filter_map(|id| self.version(id))
            .collect()
    }

    /// Folders of the excluded packages and the reasons.
    pub fn excluded(&self) -> &BTreeMap<String, Vec<Problem>> {
        &self.excluded
    }

    pub fn warnings(&self) -> &[Problem] {
        &self.warnings
    }

    /// Reads all shadows and returns the problems in them.
    ///
    /// [`Library::load`] does not read them, and drawing with a broken one fails.
    pub fn check_shadows(&self) -> Vec<Problem> {
        let mut found = Vec::new();
        for (id, data) in &self.packages {
            let folders = data.drawings.iter().flat_map(|(owner, drawings)| {
                let folders = drawings.iter();
                folders.map(move |(name, drawings)| (format!("{owner}/{name}"), drawings))
            });
            let drawings = folders.flat_map(|(folder, drawings)| {
                let drawings = drawings.iter().enumerate();
                drawings.map(move |(number, drawing)| (format!("{folder}/{number}"), drawing))
            });
            for (name, drawing) in drawings {
                let results = [
                    ("shade", drawing.shade().err()),
                    ("cast", drawing.cast().err()),
                ];
                for (content, error) in results {
                    let file = format!("{name}.{content}.txt");
                    found.extend(problems(&id.folder(), &file, error.into_iter().collect()));
                }
            }
        }
        found
    }

    lookup! {
        rig, rigs, Rig;
        view, views, View;
        shape, shapes, Shape;
        component, components, Component;
        extra_art, arts, ExtraArt;
    }

    /// IDs of the views of a rig.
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

/// Says what is available instead of a missing version.
pub(crate) fn found_text(found: &[Version]) -> String {
    if found.is_empty() {
        return "none was found".to_owned();
    }
    let found: Vec<_> = found.iter().map(Version::to_string).collect();
    format!("found only {}", found.join(", "))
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

/// The `packages/@namespace/package/series` folders and their paths relative to `packages/`.
/// Those not divided into series folders are returned as `@namespace/package`.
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
            if !package.is_dir() {
                continue;
            }
            let folder = format!("{}/{}", name(&namespace), name(&package));
            if package.join("chara-package.yaml").exists() {
                found.insert((package, folder));
                continue;
            }
            for series in list(&package)? {
                if series.is_dir() {
                    let folder = format!("{folder}/{}", name(&series));
                    found.insert((series, folder));
                }
            }
        }
    }
    Ok(found)
}
