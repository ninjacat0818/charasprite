#![allow(dead_code)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use charasprite::{
    Character, CharacterProblem, Dependencies, Library, NodePath, Rendered,
    format::{
        self, CharacterDef, DataId, Direction, Display, Look, Node, ProjectDef, Shadow, Usable,
    },
};

pub const VIEW: &str = "@charasprite/base/humanoid-quarter-48-48";

pub fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

pub fn id(text: &str) -> DataId {
    text.parse().unwrap()
}

/// Makes a component from a name without `@example/starter/`.
pub fn node(name: &str) -> Node {
    Node::new(match name {
        "coat" | "cap" => id(&format!("@example/winter/{name}")),
        _ => id(&format!("@example/starter/{name}")),
    })
}

pub fn color(text: &str) -> format::Color {
    text.parse().unwrap()
}

pub fn path(text: &str) -> NodePath {
    text.parse().unwrap()
}

fn read<T: format::Readable>(file: &str) -> T {
    let text = fs::read_to_string(examples().join(file)).unwrap();
    format::from_str(&text).unwrap()
}

pub fn look(name: &str) -> Look {
    read(&format!("{name}.chara-look.yaml"))
}

pub fn def(name: &str) -> CharacterDef {
    read(&format!("{name}.chara.yaml"))
}

pub fn dependencies() -> Dependencies {
    read::<ProjectDef>("charasprite.yaml").dependencies
}

/// Wears a look, with every package in `dependencies` usable.
pub fn wear(
    library: Arc<Library>,
    dependencies: Dependencies,
    look: Look,
) -> Result<Character, Vec<CharacterProblem>> {
    let mut def = def(&look.character);
    def.components = dependencies.keys().cloned().map(Usable::Package).collect();
    Character::new(library, Arc::new(dependencies), def, look)
}

pub fn character(name: &str) -> Character {
    let library = Library::load(examples().join("packages")).unwrap();
    wear(Arc::new(library), dependencies(), look(name)).unwrap()
}

pub fn display(pose: &str, direction: Direction) -> Display {
    Display {
        view: id(VIEW),
        pose: pose.to_owned(),
        direction,
        time_ms: 0,
        shadow: Shadow::Off,
    }
}

pub fn render(character: &Character, pose: &str, direction: Direction) -> Rendered {
    character.render(&display(pose, direction), None).unwrap()
}

pub fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

/// A copy of `examples` that tests can modify.
pub struct Copy(tempfile::TempDir);

impl Copy {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        copy(&examples().join("packages"), dir.path());
        Copy(dir)
    }

    pub fn path(&self, file: &str) -> PathBuf {
        self.0.path().join(file)
    }

    pub fn write(&self, file: &str, text: &str) {
        fs::create_dir_all(self.path(file).parent().unwrap()).unwrap();
        fs::write(self.path(file), text).unwrap();
    }

    /// Copies the drawings of one file to another.
    pub fn copy_drawings(&self, from: &str, to: &str) {
        copy(&self.path(from), &self.path(to));
    }

    /// Replaces one or more places in a file.
    pub fn edit(&self, file: &str, old: &str, new: &str) -> &Self {
        let text = fs::read_to_string(self.path(file)).unwrap();
        assert!(text.contains(old), "{file} does not contain {old}");
        self.write(file, &text.replace(old, new));
        self
    }

    pub fn load(&self) -> Library {
        Library::load(self.0.path()).unwrap()
    }

    pub fn character(&self, name: &str) -> Character {
        let library = self.load();
        assert!(library.excluded().is_empty(), "{:#?}", library.excluded());
        let mut dependencies = dependencies();
        // Extra art is chosen by a view of `base`, and tests add their own package as `patch`
        for package in ["@charasprite/base", "@example/patch"] {
            let package = package.parse().unwrap();
            if library.series_of(&package).next().is_some() {
                dependencies.insert(package, "0.1.0".parse().unwrap());
            }
        }
        wear(Arc::new(library), dependencies, look(name)).unwrap()
    }
}
