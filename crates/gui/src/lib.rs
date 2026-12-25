//! The dress-up GUI. It is opened by the `gui` command of `chara`.

mod ui;
mod wardrobe;

use std::path::Path;

use bevy::app::AppExit;

use crate::wardrobe::Wardrobe;

/// Opens the project in the folder, and returns when the window is closed.
pub fn run(folder: &Path) -> Result<(), String> {
    match ui::app(Wardrobe::load(folder)?).run() {
        AppExit::Success => Ok(()),
        AppExit::Error(code) => Err(format!("the GUI stopped with code {code}")),
    }
}
