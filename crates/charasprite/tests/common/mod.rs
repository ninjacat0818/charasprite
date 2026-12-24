#![allow(dead_code)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use charasprite::{
    Character, Library, NodePath, Rendered,
    format::{self, CharacterDef, DataId, Direction, Display, Node},
};

pub const VIEW: &str = "@charasprite/base/humanoid-quarter";

pub fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

pub fn id(text: &str) -> DataId {
    text.parse().unwrap()
}

/// `@example/starter/` を省いた名前から部品を作る。
pub fn node(name: &str) -> Node {
    Node::new(match name {
        "coat" | "cap" => id(&format!("@example/winter/{name}")),
        _ => id(&format!("@example/starter/{name}")),
    })
}

pub fn path(text: &str) -> NodePath {
    text.parse().unwrap()
}

pub fn def(name: &str) -> CharacterDef {
    let text = fs::read_to_string(examples().join(name)).unwrap();
    format::from_str(&text).unwrap()
}

pub fn character(name: &str) -> Character {
    let library = Library::load(examples().join("packages")).unwrap();
    Character::new(Arc::new(library), def(name)).unwrap()
}

pub fn display(pose: &str, direction: Direction) -> Display {
    Display {
        view: id(VIEW),
        pose: pose.to_owned(),
        direction,
        time_ms: 0,
        light: None,
    }
}

pub fn render(character: &Character, pose: &str, direction: Direction) -> Rendered {
    character.render(&display(pose, direction), None).unwrap()
}

/// 書き換えて試すための、examplesの写し。
pub struct Copy(tempfile::TempDir);

impl Copy {
    pub fn new() -> Self {
        fn copy(from: &Path, to: &Path) {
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

    /// ファイルの中の1か所以上を置き換える。
    pub fn edit(&self, file: &str, old: &str, new: &str) -> &Self {
        let text = fs::read_to_string(self.path(file)).unwrap();
        assert!(text.contains(old), "{file} に {old} がない");
        self.write(file, &text.replace(old, new));
        self
    }

    pub fn load(&self) -> Library {
        Library::load(self.0.path()).unwrap()
    }

    pub fn character(&self, name: &str) -> Character {
        let library = self.load();
        assert!(library.excluded().is_empty(), "{:#?}", library.excluded());
        Character::new(Arc::new(library), def(name)).unwrap()
    }
}
