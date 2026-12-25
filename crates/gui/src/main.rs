mod ui;
mod wardrobe;

use std::{env, path::PathBuf, process::ExitCode};

use bevy::app::AppExit;

use crate::wardrobe::Wardrobe;

/// The argument is the folder of a project. Defaults to `examples`.
fn main() -> ExitCode {
    let dir = env::args_os().nth(1).map(PathBuf::from);
    let dir = dir.unwrap_or_else(|| PathBuf::from("examples"));
    match Wardrobe::load(&dir) {
        Ok(wardrobe) => match ui::app(wardrobe).run() {
            AppExit::Success => ExitCode::SUCCESS,
            AppExit::Error(code) => ExitCode::from(code.get()),
        },
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
