use std::{
    error::Error,
    path::{Path, PathBuf},
    process::ExitCode,
};

use charasprite::{Library, PackageData, compat, format::PackageId};
use charasprite_package::PackageFiles;
use clap::{Parser, Subcommand};

/// Checks charasprite packages before they are published.
#[derive(Debug, Parser)]
#[command(name = "charapack", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Check a package together with its dependencies.
    ///
    /// The dependencies must be in the same packages/ folder. Does not use the network.
    Check {
        /// Folder of the package, such as packages/@alice/clothes/1.
        folder: PathBuf,
    },
    /// Check that a version bump fits the changes of a package.
    Compat {
        /// Folder of the published version.
        old: PathBuf,
        /// Folder of the new version, such as packages/@alice/clothes/1.
        ///
        /// Its dependencies are read from the same packages/ folder. They are needed only if
        /// art was removed for some poses.
        new: PathBuf,
    },
}

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Check { folder } => check(&folder),
        Command::Compat { old, new } => compare(&old, &new),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn check(folder: &Path) -> Result<()> {
    let (packages, name) = locate(folder)?;
    let library = Library::load(packages)?;
    if let Some(problems) = library.excluded().get(&name) {
        return Err(lines(problems).into());
    }
    let id = library.packages().keys().find(|id| id.folder() == name);
    let id = id.ok_or_else(|| misplaced(folder))?;
    let mut shadows = library.check_shadows();
    shadows.retain(|problem| problem.package == name);
    if !shadows.is_empty() {
        return Err(lines(&shadows).into());
    }
    for warning in library.warnings().iter().filter(|w| w.package == name) {
        eprintln!("warning: {warning}");
    }
    report(folder, id)
}

/// Makes the archive to find what only publishing would refuse, and says what is in it.
fn report(folder: &Path, id: &PackageId) -> Result<()> {
    let (files, left_out) = PackageFiles::from_folder(folder)?;
    let bytes = files.to_archive()?.len();
    for path in left_out {
        eprintln!("left out: {path}");
    }
    let (id, version) = (id.without_series(), files.manifest().version);
    let count = files.iter().count();
    println!("{id} {version}: valid, {count} files, {bytes} bytes as an archive");
    Ok(())
}

/// Splits the folder of a package into `packages/` and the rest, such as `@alice/clothes/1`.
fn locate(folder: &Path) -> Result<(PathBuf, String)> {
    // The folder can be given as `.`, which does not have the names
    let full = folder
        .canonicalize()
        .map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut names: Vec<_> = full.iter().rev().take(3).collect();
    names.reverse();
    let names: Vec<_> = names.iter().map(|name| name.to_string_lossy()).collect();
    let packages = full.ancestors().nth(3).ok_or_else(|| misplaced(folder))?;
    Ok((packages.to_owned(), names.join("/")))
}

fn misplaced(folder: &Path) -> String {
    format!(
        "{}: must be the folder of a package, such as `packages/@alice/clothes/1`",
        folder.display()
    )
}

fn compare(old: &Path, new: &Path) -> Result<()> {
    let read = |path: &Path| PackageData::read(path).map_err(|problems| lines(&problems));
    let (old, data) = (read(old)?, read(new)?);
    // Outside `packages/`, there are no dependencies to read
    let library = match locate(new) {
        Ok((packages, name)) if name.starts_with('@') => Library::load(packages)?,
        _ => Library::default(),
    };
    let breaking = compat::package(&old, &data, &library);
    if breaking.is_empty() {
        println!("the version bump fits the changes");
        return Ok(());
    }
    let breaking = lines(&breaking);
    Err(format!("cannot be published with this version bump\n{breaking}").into())
}

fn lines<T: ToString>(items: &[T]) -> String {
    let items: Vec<_> = items.iter().map(T::to_string).collect();
    items.join("\n")
}

#[test]
fn definition_is_valid() {
    use clap::CommandFactory;
    Cli::command().debug_assert();
}
