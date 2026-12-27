//! Uses different series of the same package side by side.

mod common;

use std::{fs, path::Path, sync::Arc};

use charasprite::{
    Character, CharacterProblem, Dependencies, EditError, Library, PackageData, compat,
    format::{Direction, PackageId},
};
use common::*;

/// Places the `0.1` of a package as `0.2` as well, changing only the series.
fn add_series(copy: &Copy, package: &str) {
    fn walk(copy: &Copy, from: &str, to: &str) {
        fs::create_dir_all(copy.path(to)).unwrap();
        for entry in fs::read_dir(copy.path(from)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let (from, to) = (format!("{from}/{name}"), format!("{to}/{name}"));
            if copy.path(&from).is_dir() {
                walk(copy, &from, &to);
            } else {
                fs::copy(copy.path(&from), copy.path(&to)).unwrap();
            }
        }
    }
    let [old, new] = ["0.1", "0.2"].map(|series| format!("{package}/{series}"));
    walk(copy, &old, &new);
    let manifest = format!("{new}/chara-package.yaml");
    copy.edit(&manifest, "version: \"0.1.0\"", "version: \"0.2.0\"");
}

fn require_new_base(copy: &Copy, package: &str) {
    let manifest = format!("{package}/0.2/chara-package.yaml");
    let base = |version| format!("\"@charasprite/base\": \"{version}\"");
    copy.edit(&manifest, &base("0.1.0"), &base("0.2.0"));
}

/// `base` 0.2 with a breaking change in the rig, and the assets that support it.
fn two_generations() -> Copy {
    let copy = Copy::new();
    for package in ["@charasprite/base", "@example/starter", "@example/winter"] {
        add_series(&copy, package);
    }
    require_new_base(&copy, "@example/starter");
    require_new_base(&copy, "@example/winter");
    copy.edit(
        "@charasprite/base/0.2/rigs/humanoid.chara-rig.yaml",
        "      tail:   {accepts: [tail], count: Optional}\n",
        "",
    );
    copy.edit(
        "@charasprite/base/0.2/views/humanoid-quarter-48-48.chara-view.yaml",
        "    tail:  [24, 34]\n",
        "",
    );
    // The tail slot is gone, so remove its offsets from the body too
    let body = "@example/starter/0.2/components/body-a.chara-component.yaml";
    let text = fs::read_to_string(copy.path(body)).unwrap();
    let start = text.find("      tail:\n").unwrap();
    let end = start + text[start..].find("      wings:\n").unwrap();
    copy.write(body, &format!("{}{}", &text[..start], &text[end..]));
    copy
}

fn load(copy: &Copy) -> Arc<Library> {
    let library = copy.load();
    assert!(library.excluded().is_empty(), "{:#?}", library.excluded());
    Arc::new(library)
}

fn old_hero(library: &Arc<Library>) -> Character {
    wear(library.clone(), dependencies(), look("hero-normal")).unwrap()
}

/// The same look in a project that uses `0.2`.
fn new_hero(library: &Arc<Library>) -> Character {
    wear(library.clone(), new_dependencies(), look("hero-normal")).unwrap()
}

fn new_dependencies() -> Dependencies {
    let mut dependencies = dependencies();
    for version in dependencies.values_mut() {
        *version = "0.2.0".parse().unwrap();
    }
    dependencies
}

fn package(text: &str) -> PackageId {
    text.parse().unwrap()
}

#[test]
fn the_project_decides_the_series() {
    let copy = two_generations();
    let library = load(&copy);
    assert_eq!(library.packages().len(), 6);
    let old = old_hero(&library);
    let new = new_hero(&library);
    assert_ne!(old.rig(), new.rig());
    // The appearance has not changed, so the images are the same
    let shot = |c: &Character| render(c, "stand", Direction::Down).image;
    assert_eq!(shot(&old), shot(&new));
    for character in [&old, &new] {
        let views = library.views_of(character.rig());
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].package(), character.rig().package());
        // Looks do not contain the series, so they need no changes to follow the project
        assert_eq!(character.to_look(), look("hero-normal"));
    }
}

#[test]
fn components_of_another_series_cannot_be_worn() {
    let library = load(&two_generations());
    let mut old = old_hero(&library);
    let mut new = new_hero(&library);
    // An ID made from text gets the series that fits the rig of the wearer
    for (character, series) in [(&mut old, "0.1"), (&mut new, "0.2")] {
        let at = character
            .attach(&path("root"), "outfit", node("coat"))
            .unwrap();
        let coat = character.get(&at).unwrap().component.package();
        assert_eq!(coat.folder(), format!("@example/winter/{series}"));
        character.detach(&at).unwrap();
    }
    let tail = node("cat-tail");
    old.attach(&path("root"), "tail", tail.clone()).unwrap();
    assert!(new.attach(&path("root"), "tail", tail).is_err());
    let coat = new.resolve(&node("coat").component);
    let coat = charasprite::format::Node::new(coat);
    let Err(EditError::Invalid(problems)) = old.attach(&path("root"), "outfit", coat) else {
        panic!("wore clothes for another rig");
    };
    let other = |p: &CharacterProblem| matches!(p, CharacterProblem::OtherRig { .. });
    assert!(problems.iter().any(other), "{problems:#?}");
}

#[test]
fn a_project_uses_one_series_of_a_package() {
    // Only the clothes package is newer, with the same rig
    let copy = Copy::new();
    add_series(&copy, "@example/winter");
    let library = load(&copy);
    let mut cat = wear(library.clone(), dependencies(), look("winter-cat-normal")).unwrap();
    let coat = cat.get(&path("outfit[2]")).unwrap().component.clone();
    assert_eq!(coat.package().folder(), "@example/winter/0.1");
    let newest = library.series_of(&package("@example/winter")).next_back();
    let newer = newest.unwrap().data("coat").unwrap();
    assert_eq!(newer.package().folder(), "@example/winter/0.2");
    let Err(EditError::Invalid(problems)) = cat.replace(&path("outfit[2]"), newer) else {
        panic!("used a series that is not in the project");
    };
    let text = problems[0].to_string();
    assert!(text.contains("no `@example/winter/0.2`"), "{text}");
}

#[test]
fn packages_must_be_in_the_project() {
    let library = load(&Copy::new());
    let mut unlisted = dependencies();
    unlisted.remove(&package("@example/winter"));
    let problems = wear(library.clone(), unlisted.clone(), look("winter-cat-normal")).unwrap_err();
    assert_eq!(
        problems,
        [CharacterProblem::Unlisted(package("@example/winter"))]
    );
    let mut hero = wear(library.clone(), unlisted, look("hero-normal")).unwrap();
    let before = hero.look().clone();
    assert!(hero.attach(&path("root"), "outfit", node("coat")).is_err());
    assert_eq!(*hero.look(), before);
    let mut absent = dependencies();
    absent.insert(package("@example/winter"), "1.0.0".parse().unwrap());
    let problems = wear(library, absent, look("winter-cat-normal")).unwrap_err();
    let text = problems[0].to_string();
    assert!(text.contains("1.0.0 is required"), "{text}");
    assert!(text.contains("0.1.0"), "{text}");
}

#[test]
fn folders_must_match_the_series() {
    let winter = "@example/winter";
    let excluded = |change: &dyn Fn(&Path)| {
        let copy = Copy::new();
        change(&copy.path(winter));
        let library = copy.load();
        assert_eq!(library.packages().len(), 2);
        let (folder, problems) = library.excluded().first_key_value().unwrap();
        (folder.clone(), problems[0].message.clone())
    };
    let (folder, message) = excluded(&|dir| {
        fs::rename(dir.join("0.1"), dir.join("0.1.0")).unwrap();
    });
    assert_eq!(folder, "@example/winter/0.1.0");
    assert!(message.contains("`@example/winter/0.1`"), "{message}");
    // Not divided into series folders
    let (folder, message) = excluded(&|dir| {
        let temporary = dir.with_file_name("moved");
        fs::rename(dir.join("0.1"), &temporary).unwrap();
        fs::remove_dir(dir).unwrap();
        fs::rename(temporary, dir).unwrap();
    });
    assert_eq!(folder, winter);
    assert!(message.contains("series folder"), "{message}");
    let (_, message) = excluded(&|dir| {
        let manifest = dir.join("0.1/chara-package.yaml");
        let text = fs::read_to_string(&manifest).unwrap();
        let text = text.replace(
            "dependencies: {",
            "dependencies: {\"@example/winter\": \"0.1.0\", ",
        );
        fs::write(manifest, text).unwrap();
    });
    assert!(message.contains("the package itself"), "{message}");
}

#[test]
fn a_new_series_may_break_anything() {
    let copy = two_generations();
    let compare = |old: &str, new: &str| {
        let [old, new] = [old, new].map(|dir| PackageData::read(&copy.path(dir)).unwrap());
        compat::package(&old, &new, &copy.load())
    };
    let changes = compare("@charasprite/base/0.1", "@charasprite/base/0.2");
    assert_eq!(changes, Vec::<String>::new());
    let changes = compare("@example/winter/0.1", "@example/winter/0.2");
    assert_eq!(changes, Vec::<String>::new());
    assert_eq!(
        compare("@example/winter/0.2", "@example/winter/0.1").len(),
        1
    );
    // Changing the series of a dependency without raising its own makes the rig a different one
    let manifest = "@example/winter/0.2/chara-package.yaml";
    copy.edit(manifest, "version: \"0.2.0\"", "version: \"0.1.1\"");
    let changes = compare("@example/winter/0.1", "@example/winter/0.2");
    assert_eq!(changes.len(), 1, "{changes:#?}");
    assert!(changes[0].contains("@charasprite/base"));
}
