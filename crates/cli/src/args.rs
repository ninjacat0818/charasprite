use std::path::PathBuf;

use charasprite::format::{DataId, Direction, Shadow};
use clap::{Args, Parser, Subcommand};

/// Checks, draws and packs charasprite packages.
///
/// The files of looks and characters must be in the folder of a project, which has charasprite.yaml
/// and packages/.
#[derive(Debug, Parser)]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Check a look, or all looks of a character.
    Check {
        /// <name>.chara-look.yaml or <name>.chara.yaml.
        file: PathBuf,
    },
    /// Draw one frame.
    Render {
        #[command(flatten)]
        drawing: Drawing,
        /// Down, DownLeft, Left and so on [default: the first direction of the view].
        #[arg(long, value_parser = direction)]
        direction: Option<Direction>,
        /// Elapsed time in milliseconds.
        #[arg(long, value_name = "MS", default_value_t = 0)]
        time: u64,
    },
    /// Draw every frame of one pose.
    ///
    /// Rows are directions, and columns are frames.
    Sheet {
        #[command(flatten)]
        drawing: Drawing,
    },
    /// Check that a version bump fits the changes of a package.
    Compat {
        /// Folder of the published version.
        old: PathBuf,
        /// Folder of the new version.
        new: PathBuf,
    },
    /// Make an archive of a package.
    ///
    /// Checks only the syntax and the names of the files.
    Pack {
        /// Folder of the package.
        folder: PathBuf,
        /// Archive to write [default: <namespace>-<name>-<version>.charapkg in the current folder].
        output: Option<PathBuf>,
    },
}

/// What `render` and `sheet` have in common.
#[derive(Debug, Args)]
pub struct Drawing {
    /// <name>.chara-look.yaml, or <name>.chara.yaml to draw the default look of the character.
    pub file: PathBuf,
    /// PNG file to write.
    pub output: PathBuf,
    /// View, such as @charasprite/base/humanoid-quarter-48-48. Can be omitted if there is only one.
    #[arg(long, value_name = "ID")]
    pub view: Option<DataId>,
    /// Pose [default: the default pose of the rig].
    #[arg(long, value_name = "NAME")]
    pub pose: Option<String>,
    /// Crop with the view's crops.
    #[arg(long, value_name = "NAME")]
    pub crop: Option<String>,
    /// Drawn, Off, or x,y,z,depth to compute shadows from a light, such as -1,-1,2,1.
    // The light can start with a minus sign
    #[arg(long, default_value = "Drawn", value_parser = shadow, allow_hyphen_values = true)]
    pub shadow: Shadow,
}

fn direction(value: &str) -> Result<Direction, String> {
    let found = Direction::ALL.into_iter().find(|d| d.to_string() == value);
    found.ok_or_else(|| {
        let names = Direction::ALL.map(|d| d.to_string()).join(", ");
        format!("must be one of {names}")
    })
}

fn shadow(value: &str) -> Result<Shadow, String> {
    match value {
        "Drawn" => return Ok(Shadow::Drawn),
        "Off" => return Ok(Shadow::Off),
        _ => {}
    }
    let parts: Result<Vec<i32>, _> = value.split(',').map(|v| v.trim().parse()).collect();
    match parts.as_deref() {
        Ok([x, y, z, depth]) if *depth >= 0 => Ok(Shadow::Computed {
            light: (*x, *y, *z),
            depth: depth.unsigned_abs(),
        }),
        _ => Err("must be Drawn, Off or x,y,z,depth".into()),
    }
}

#[cfg(test)]
mod tests {
    use clap::{CommandFactory, error::ErrorKind};

    use super::*;

    fn parse(args: &[&str]) -> Result<Command, ErrorKind> {
        let args = ["charasprite-cli"].iter().chain(args);
        Cli::try_parse_from(args)
            .map(|cli| cli.command)
            .map_err(|e| e.kind())
    }

    #[test]
    fn definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn light_can_start_with_a_minus_sign() {
        for args in [
            &["sheet", "a", "b", "--shadow", "-1,-1,2,1"][..],
            &["sheet", "--shadow=-1,-1,2,1", "a", "b"],
        ] {
            let Ok(Command::Sheet { drawing }) = parse(args) else {
                panic!("{args:?} is refused");
            };
            let light = (-1, -1, 2);
            assert_eq!(drawing.shadow, Shadow::Computed { light, depth: 1 });
        }
    }

    #[test]
    fn wrong_values_are_refused() {
        for option in [
            ["--shadow", "1,2,3"],
            ["--shadow", "1,2,3,-1"],
            ["--direction", "down"],
            ["--time", "-1"],
            ["--view", "none"],
        ] {
            let args = [&["render", "a", "b"][..], &option].concat();
            assert!(parse(&args).is_err(), "{option:?} is accepted");
        }
    }

    #[test]
    fn sheet_has_no_direction_or_time() {
        for option in [["--direction", "Down"], ["--time", "1"]] {
            let args = [&["sheet", "a", "b"][..], &option].concat();
            assert_eq!(parse(&args).unwrap_err(), ErrorKind::UnknownArgument);
        }
    }
}
