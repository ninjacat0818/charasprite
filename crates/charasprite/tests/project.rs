//! Reads whole projects.

mod common;

use std::fs;

use charasprite::{Character, CharacterProblem, EditError, Project, SaveError, format::DataId};
use common::*;

/// A copy of `examples` with some files changed.
struct Files(tempfile::TempDir);

impl Files {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        copy(&examples(), dir.path());
        Files(dir)
    }

    fn edit(&self, file: &str, old: &str, new: &str) -> &Self {
        let path = self.0.path().join(file);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(old), "{file} does not contain {old}");
        fs::write(path, text.replace(old, new)).unwrap();
        self
    }

    fn load(&self) -> Project {
        Project::load(self.0.path()).unwrap()
    }

    fn problems(&self) -> Vec<String> {
        let project = self.load();
        project.problems().iter().map(|p| p.to_string()).collect()
    }
}

fn open(project: &Project, look: &str) -> Character {
    project.open(look).unwrap().unwrap()
}

#[test]
fn examples_have_no_problems() {
    let project = Project::load(examples()).unwrap();
    assert_eq!(project.problems(), []);
    assert_eq!(project.characters().len(), 2);
    for name in project.looks().keys() {
        open(&project, name);
    }
    assert!(project.open("nothing").is_none());
}

#[test]
fn only_the_components_of_the_character_can_be_worn() {
    let project = Project::load(examples()).unwrap();
    let mut hero = open(&project, "hero-normal");
    let coat = node("coat").component;
    let usable: Vec<DataId> = hero.usable().map(|(id, _)| id).collect();
    assert!(usable.contains(&hero.resolve(&node("cap").component)));
    assert!(!usable.contains(&hero.resolve(&coat)));

    let before = hero.look().clone();
    let error = hero.attach(&path("root"), "outfit", node("coat"));
    let Err(EditError::Invalid(problems)) = error else {
        panic!("wore a component that the character cannot use");
    };
    assert!(matches!(problems[..], [CharacterProblem::NotUsable { .. }]));
    assert_eq!(*hero.look(), before);
    // The same package, but in `components`
    hero.attach(&path("head[0]"), "headwear", node("cap"))
        .unwrap();

    // The same rule applies to looks made elsewhere, such as saved data
    let mut other = look("winter-cat-normal");
    other.character = "hero".to_owned();
    let problems = project.wear(other).unwrap_err();
    assert!(matches!(problems[..], [CharacterProblem::NotUsable { .. }]));
    let mut other = look("hero-normal");
    other.character = "nobody".to_owned();
    let problems = project.wear(other).unwrap_err();
    assert_eq!(
        problems,
        [CharacterProblem::UnknownCharacter("nobody".into())]
    );
}

#[test]
fn colors_of_the_character_are_fixed() {
    let project = Project::load(examples()).unwrap();
    let tan = Some(color("#BD7C54"));
    let mut cat = open(&project, "winter-cat-normal");
    assert_eq!(cat.shared_color("skin"), tan);
    let fixed = CharacterProblem::FixedColor {
        name: "skin".into(),
    };
    let error = cat.set_shared_color("skin", color("#000000")).unwrap_err();
    assert_eq!(error, EditError::Invalid(vec![fixed]));
    assert_eq!(cat.shared_color("skin"), tan);
    // Others can be changed in the look
    let mut hero = open(&project, "hero-normal");
    hero.set_shared_color("skin", color("#BD7C54")).unwrap();
    let again = project.wear(hero.to_look()).unwrap();
    assert_eq!(again.shared_color("skin"), tan);
}

#[test]
fn problems_name_the_file() {
    let hero = "hero.chara.yaml";
    let cases = [
        (
            hero,
            "default: hero-normal",
            "default: none",
            "`none` does not exist",
        ),
        (
            hero,
            "default: hero-normal",
            "default: winter-cat-normal",
            "is for `winter-cat`",
        ),
        (
            hero,
            "winter/cap",
            "winter/crown",
            "`@example/winter/crown` does not exist",
        ),
        (
            hero,
            "@example/winter/cap",
            "@bob/hats",
            "has no `@bob/hats`",
        ),
        (
            "hero-normal.chara-look.yaml",
            "character: hero",
            "character: her",
            "`her` does not exist",
        ),
        (
            "hero-normal.chara-look.yaml",
            "root:",
            "roots:",
            "unknown field `roots`",
        ),
        (
            "charasprite.yaml",
            "\"@example/winter\": \"0.1.0\"",
            "\"@example/winter\": \"0.1.9\"",
            "0.1.9 is required",
        ),
    ];
    for (file, old, new, expected) in cases {
        let files = Files::new();
        let found = files.edit(file, old, new).problems();
        let named = |p: &String| p.starts_with(file) && p.contains(expected);
        assert!(found.iter().any(named), "{expected}: {found:#?}");
    }
    // One broken file does not affect the others
    let files = Files::new();
    let project = files.edit(hero, "format: 1", "format: 9").load();
    assert!(project.open("hero-normal").unwrap().is_err());
    open(&project, "winter-cat-normal");
}

#[test]
fn a_project_needs_its_manifest() {
    let files = Files::new();
    fs::remove_file(files.0.path().join("charasprite.yaml")).unwrap();
    let error = Project::load(files.0.path()).unwrap_err().to_string();
    assert!(error.starts_with("charasprite.yaml: "), "{error}");
}

#[test]
fn looks_are_saved_and_added() {
    let files = Files::new();
    let mut project = files.load();
    let mut hero = open(&project, "hero-normal");
    hero.attach(&path("head[0]"), "headwear", node("cap"))
        .unwrap();
    let worn = hero.to_look();
    project.add_look("hero-冬", worn.clone()).unwrap();
    assert_eq!(files.load().looks()["hero-冬"], worn);
    assert_eq!(files.load().looks()["hero-normal"], look("hero-normal"));

    assert!(project.has_comments("hero-normal"));
    project.save_look("hero-normal", worn.clone()).unwrap();
    assert!(!project.has_comments("hero-normal"));
    // Again, because the file is now the one that was saved
    project.save_look("hero-normal", worn.clone()).unwrap();
    let again = files.load();
    assert_eq!(again.looks()["hero-normal"], worn);
    assert_eq!(again.problems(), []);
    // No temporary file is left
    let count = |dir: &std::path::Path| fs::read_dir(dir).unwrap().count();
    assert_eq!(count(files.0.path()), count(&examples()) + 1);
}

#[test]
fn saving_does_not_destroy_other_data() {
    let files = Files::new();
    let mut project = files.load();
    let file = files.0.path().join("hero-normal.chara-look.yaml");
    let before = fs::read_to_string(&file).unwrap();
    let hero = look("hero-normal");
    let error = project.add_look("hero-normal", hero.clone());
    assert!(matches!(error, Err(SaveError::Exists(_))));
    let error = project.save_look("nothing", hero.clone());
    assert!(matches!(error, Err(SaveError::Missing(_))));
    for name in [
        "", " ", "../a", "a/b", "a\\b", "C:a", ".a", "a ", "nul", "COM1.x",
    ] {
        let error = project.add_look(name, hero.clone());
        assert!(matches!(error, Err(SaveError::Name(_))), "{name:?}");
    }
    // A look that the character cannot wear
    let mut other = look("winter-cat-normal");
    other.character = "hero".to_owned();
    let error = project.save_look("hero-normal", other);
    assert!(matches!(error, Err(SaveError::Invalid(_))));
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    // Edited by hand while it was open
    let edited = format!("{before}# note\n");
    fs::write(&file, &edited).unwrap();
    let error = project.save_look("hero-normal", hero);
    assert!(matches!(error, Err(SaveError::Changed(_))));
    assert_eq!(fs::read_to_string(&file).unwrap(), edited);
}
