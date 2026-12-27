use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const STARTER: &str = "@example/starter/0.1";
const BASE: &str = "@charasprite/base/0.1";

/// The examples, copied so that they can be changed.
struct Packages(tempfile::TempDir);

impl Packages {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/packages");
        copy(&examples, dir.path());
        Self(dir)
    }

    fn path(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn replace(&self, file: &str, from: &str, to: &str) {
        let path = self.path(file);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{file} does not contain {from}");
        fs::write(path, text.replace(from, to)).unwrap();
    }

    /// Runs a command in `packages/`. Returns whether it succeeded, its output and its errors.
    fn run(&self, args: &[&str]) -> (bool, String, String) {
        run(self.0.path(), args)
    }
}

fn run(dir: &Path, args: &[&str]) -> (bool, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_charapack"));
    let output = command.args(args).current_dir(dir).output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    let success = output.status.success();
    (success, text(output.stdout), text(output.stderr))
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

#[test]
fn valid_package_passes() {
    let packages = Packages::new();
    let (ok, output, errors) = packages.run(&["check", STARTER]);
    assert!(ok, "{errors}");
    assert!(
        output.starts_with("@example/starter 0.1.0: valid"),
        "{output}"
    );
    // From inside the package too
    let (ok, _, errors) = run(&packages.path(STARTER), &["check", "."]);
    assert!(ok, "{errors}");
}

#[test]
fn left_out_files_are_shown() {
    let packages = Packages::new();
    fs::write(packages.path(STARTER).join("notes.md"), "").unwrap();
    let (ok, _, errors) = packages.run(&["check", STARTER]);
    assert!(ok, "{errors}");
    assert!(errors.contains("left out: notes.md"), "{errors}");
}

#[test]
fn missing_dependency_is_refused() {
    let packages = Packages::new();
    fs::remove_dir_all(packages.path(BASE)).unwrap();
    let (ok, _, errors) = packages.run(&["check", STARTER]);
    assert!(!ok);
    assert!(
        errors.contains("`@charasprite/base` 0.1.0 is required"),
        "{errors}"
    );
}

#[test]
fn broken_shadow_is_refused_only_in_its_package() {
    let packages = Packages::new();
    let folder = packages.path(STARTER).join("components");
    let shadow = find(&folder, ".shade.txt").expect("starter has a drawn shadow");
    fs::write(shadow, "?").unwrap();
    let (ok, _, errors) = packages.run(&["check", STARTER]);
    assert!(!ok);
    assert!(errors.contains(".shade.txt"), "{errors}");
    let (ok, _, errors) = packages.run(&["check", BASE]);
    assert!(ok, "{errors}");
}

fn find(dir: &Path, suffix: &str) -> Option<PathBuf> {
    fs::read_dir(dir).unwrap().find_map(|entry| {
        let path = entry.unwrap().path();
        if path.is_dir() {
            return find(&path, suffix);
        }
        path.to_string_lossy().ends_with(suffix).then_some(path)
    })
}

#[test]
fn other_folders_are_refused() {
    let packages = Packages::new();
    for folder in [
        "@example/starter",
        "@example/starter/0.1/components",
        "none",
    ] {
        let (ok, _, errors) = packages.run(&["check", folder]);
        assert!(!ok, "{folder} is accepted");
        assert!(errors.contains(folder), "{errors}");
    }
}

#[test]
fn compat_needs_a_version_bump() {
    let (old, new) = (Packages::new(), Packages::new());
    let old = old.path(STARTER);
    let args = ["compat", old.to_str().unwrap(), STARTER];
    let (ok, _, errors) = new.run(&args);
    assert!(!ok);
    assert!(errors.contains("cannot be published"), "{errors}");
    let manifest = format!("{STARTER}/chara-package.yaml");
    new.replace(&manifest, "version: \"0.1.0\"", "version: \"0.1.1\"");
    let (ok, _, errors) = new.run(&args);
    assert!(ok, "{errors}");
}

#[test]
fn compat_reads_the_dependencies_next_to_the_new_version() {
    let (old, new) = (Packages::new(), Packages::new());
    let old = old.path(STARTER);
    let args = ["compat", old.to_str().unwrap(), STARTER];
    let manifest = format!("{STARTER}/chara-package.yaml");
    new.replace(&manifest, "version: \"0.1.0\"", "version: \"0.1.1\"");
    // Renamed in every place, as if `sit` was replaced by another pose
    let pants = format!("{STARTER}/components/pants.chara-component.yaml");
    new.replace(&pants, "sit:", "run:");
    let (ok, _, errors) = new.run(&args);
    assert!(!ok);
    assert!(errors.contains("pose `sit` removed"), "{errors}");
    // The rig is in this package
    fs::remove_dir_all(new.path(BASE)).unwrap();
    let (ok, _, errors) = new.run(&args);
    assert!(!ok);
    assert!(errors.contains("cannot be checked"), "{errors}");
}
