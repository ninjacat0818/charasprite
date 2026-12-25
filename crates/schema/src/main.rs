//! Writes the JSON Schemas of the file format to `schemas/`, for completion and checks in editors.

use std::{fs, io, path::Path};

use charasprite_format::{
    CharacterDef, Component, ExtraArt, Look, Package, ProjectDef, Rig, Shape, View,
};
use schemars::{JsonSchema, generate::SchemaSettings};

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../schemas");

fn main() -> io::Result<()> {
    let folder = Path::new(FOLDER);
    fs::create_dir_all(folder)?;
    for (name, text) in schemas() {
        fs::write(folder.join(name), text)?;
    }
    Ok(())
}

/// The file names and their contents.
fn schemas() -> [(&'static str, String); 9] {
    [
        (
            "chara-package.json",
            schema::<Package>("charasprite package"),
        ),
        ("chara-rig.json", schema::<Rig>("charasprite rig")),
        ("chara-view.json", schema::<View>("charasprite view")),
        ("chara-shape.json", schema::<Shape>("charasprite shape")),
        (
            "chara-component.json",
            schema::<Component>("charasprite component"),
        ),
        (
            "chara-art.json",
            schema::<ExtraArt>("charasprite extra art"),
        ),
        (
            "chara.json",
            schema::<CharacterDef>("charasprite character"),
        ),
        ("chara-look.json", schema::<Look>("charasprite look")),
        (
            "charasprite.json",
            schema::<ProjectDef>("charasprite project"),
        ),
    ]
}

fn schema<T: JsonSchema>(title: &str) -> String {
    // Editors support draft 7 best
    let generator = SchemaSettings::draft07().into_generator();
    let mut schema = generator.into_root_schema_for::<T>();
    schema.insert("title".to_owned(), title.into());
    let text = serde_json::to_string_pretty(&schema).expect("a schema is plain JSON");
    text + "\n"
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use charasprite_format::from_str;
    use jsonschema::Validator;
    use serde_json::Value;

    use super::*;

    fn validator(name: &str) -> Validator {
        let schemas = schemas();
        let (_, text) = schemas.iter().find(|(n, _)| *n == name).unwrap();
        jsonschema::validator_for(&serde_json::from_str(text).unwrap()).unwrap()
    }

    fn errors(validator: &Validator, yaml: &str) -> Vec<String> {
        let value: Value = serde_saphyr::from_str(yaml).unwrap();
        let errors = validator.iter_errors(&value);
        errors
            .map(|e| format!("{}: {e}", e.instance_path()))
            .collect()
    }

    fn yaml_files(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                yaml_files(&path, found);
            } else if path.extension().is_some_and(|e| e == "yaml") {
                found.push(path);
            }
        }
    }

    #[test]
    fn files_are_up_to_date() {
        for (name, text) in schemas() {
            let found = fs::read_to_string(Path::new(FOLDER).join(name)).unwrap_or_default();
            assert!(
                found.replace("\r\n", "\n") == text,
                "schemas/{name} is out of date. Run `cargo run -p charasprite-schema`"
            );
        }
    }

    #[test]
    fn examples_follow_the_schemas() {
        let mut files = Vec::new();
        let examples = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
        yaml_files(Path::new(examples), &mut files);
        assert!(!files.is_empty());
        for path in files {
            let file = path.file_name().unwrap().to_str().unwrap();
            // `chara-component` in `coat.chara-component.yaml`
            let stem = file.strip_suffix(".yaml").unwrap();
            let data = match stem.rsplit('.').next().unwrap() {
                data if data.starts_with("chara") => data,
                _ => panic!("{}: unknown file name", path.display()),
            };
            let text = fs::read_to_string(&path).unwrap();
            let found = errors(&validator(&format!("{data}.json")), &text);
            assert!(found.is_empty(), "{}: {found:#?}", path.display());
        }
    }

    /// The schema and the reader accept and reject the same components.
    #[test]
    fn schemas_agree_with_the_reader() {
        let validator = validator("chara-component.json");
        let component = |rest: &str| format!("id: a\nrig: \"@a/b/c\"\nkind: k\n{rest}\n");
        for good in [
            "",
            "license: null",
            "areas: {1: {name: x, color: \"#0a0B0c\"}, z: {name: w, shared: s}}",
            "views: {\"@a/b/v\": {parts: []}}",
            "views: {\"@a/b/v\": [{shapes: [\"@a/b/s\"], parts: []}]}",
            "views: {\"@a/b/v\": {parts: [{layer: l, art: {p: {Down: Hidden, Up: {name: x/y}}}}]}}",
            "views: {\"@a/b/v\": {parts: [], covers: [{target: t, mask: {Always: Full}}]}}",
        ] {
            let text = component(good);
            from_str::<Component>(&text).unwrap_or_else(|e| panic!("{good}: {e}"));
            assert_eq!(errors(&validator, &text), Vec::<String>::new(), "{good}");
        }
        for bad in [
            "kinds: x",
            "shapes: [slim]",
            "areas: {A: {name: x, shared: s}}",
            "areas: {1: {name: x, color: red}}",
            "views: {side: {parts: []}}",
            "views: {\"@a/b/v\": {Common: {parts: []}}}",
            "views: {\"@a/b/v\": [{shapes: []}]}",
            "views: {\"@a/b/v\": {parts: [{layer: l, art: {p: {Down: Shown}}}]}}",
            "views: {\"@a/b/v\": {parts: [{layer: l, art: {p: {down: Hidden}}}]}}",
            "views: {\"@a/b/v\": {parts: [{layer: l, art: {p: {Down: {name: /x}}}}]}}",
            "views: {\"@a/b/v\": {parts: [], covers: [{target: t, mask: Full}]}}",
        ] {
            let text = component(bad);
            assert!(from_str::<Component>(&text).is_err(), "{bad}");
            assert!(!errors(&validator, &text).is_empty(), "{bad}");
        }
    }

    /// Rules that the reader leaves to the validation of the package.
    #[test]
    fn schemas_check_more_than_the_reader() {
        let component = |rest: &str| format!("id: a\nrig: \"@a/b/c\"\nkind: k\n{rest}\n");
        for bad in [
            "areas: {1: {name: x}}",
            "areas: {1: {name: x, color: \"#000000\", shared: s}}",
            "views: {\"@a/b/v\": []}",
            "views: {\"@a/b/v\": [{parts: []}]}",
            "views: {\"@a/b/v\": {shapes: [\"@a/b/s\"], parts: []}}",
        ] {
            let found = errors(&validator("chara-component.json"), &component(bad));
            assert!(!found.is_empty(), "{bad}");
        }
        let package = "format: 2\nid: \"@a/b\"\nversion: \"1.0.0\"\nlicense: MIT\ncredits: []\n";
        assert_eq!(errors(&validator("chara-package.json"), package).len(), 1);
    }
}
