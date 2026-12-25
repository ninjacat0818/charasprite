//! Names of the files in a package.

/// The manifest of a package.
pub const PACKAGE_FILE: &str = "chara-package.yaml";

/// The folders of a package that hold data.
pub const DATA_FOLDERS: [&str; 5] = ["rigs", "views", "shapes", "components", "arts"];

/// The name of a file in a folder of the package, such as `coat.chara-component.yaml` in `components`.
/// The kind of data is in the name so that editors can choose a schema by it.
pub fn file_name(folder: &str, name: &str) -> String {
    let data = folder.strip_suffix('s').unwrap_or(folder);
    format!("{name}.chara-{data}.yaml")
}

/// Whether Windows reserves the name of a file or folder for a device, such as `con` or `nul.txt`.
pub fn is_reserved_name(name: &str) -> bool {
    let name = name.split('.').next().unwrap_or_default();
    let name = name.to_ascii_uppercase();
    let port = name.strip_prefix("COM").or(name.strip_prefix("LPT"));
    matches!(&name[..], "CON" | "PRN" | "AUX" | "NUL")
        || port.is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
}
