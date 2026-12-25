//! Drawings in the folders next to components and other files with art. Shadows are read only when they are needed.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use charasprite_format::{Grid, GridName};

use crate::limits;

/// The drawings that belong to one file, by the folder they are in. The index in the list is the
/// number of the drawing.
pub type Drawings = BTreeMap<GridName, Vec<Drawing>>;

/// `pixels` and the shadows with the same number.
#[derive(Debug, Clone)]
pub struct Drawing {
    pub pixels: Grid,
    pub(crate) shade: Option<ShadowFile>,
    pub(crate) cast: Option<ShadowFile>,
}

/// A grid that is read and checked on first use.
#[derive(Debug, Clone)]
pub(crate) struct ShadowFile {
    path: PathBuf,
    grid: OnceLock<Result<Grid, String>>,
}

impl ShadowFile {
    pub fn new(path: PathBuf) -> Self {
        ShadowFile {
            path,
            grid: OnceLock::new(),
        }
    }

    fn get(&self, check: impl Fn(&Grid) -> Result<(), String>) -> Result<&Grid, String> {
        let grid = self.grid.get_or_init(|| {
            let grid = read_grid(&self.path)?;
            if let Some((_, cell)) = grid.cells().find(|(_, c)| !c.is_ascii_digit()) {
                let cell = char::from(cell);
                return Err(format!("`{cell}` is not a depth from 1 to 9"));
            }
            check(&grid)?;
            Ok(grid)
        });
        grid.as_ref().map_err(String::clone)
    }
}

impl Drawing {
    pub(crate) fn has_shadow(&self) -> bool {
        self.shade.is_some() || self.cast.is_some()
    }

    /// Depth of the shadow on the component itself.
    pub fn shade(&self) -> Result<Option<&Grid>, String> {
        let Some(file) = &self.shade else {
            return Ok(None);
        };
        let grid = file.get(|shade| {
            if shade.size() != self.pixels.size() {
                return Err("the size differs from the pixels".to_owned());
            }
            let empty = |(point, _): &(_, _)| self.pixels.get(*point).is_none();
            match shade.cells().find(empty) {
                Some(((x, y), _)) => Err(format!(
                    "there is a shadow without a pixel at column {}, row {}",
                    x + 1,
                    y + 1
                )),
                None => Ok(()),
            }
        });
        grid.map(Some)
    }

    /// Depth of the shadow that falls on what is behind.
    pub fn cast(&self) -> Result<Option<&Grid>, String> {
        let file = self.cast.as_ref();
        file.map(|file| file.get(|_| Ok(()))).transpose()
    }
}

/// Reads a file within the limits.
pub(crate) fn read_text(path: &Path) -> Result<String, String> {
    let text = fs::metadata(path).and_then(|meta| {
        if meta.len() > limits::FILE_BYTES {
            return Err(std::io::Error::other("the file is too large"));
        }
        fs::read_to_string(path)
    });
    text.map_err(|e| e.to_string())
}

pub(crate) fn read_grid(path: &Path) -> Result<Grid, String> {
    let grid: Grid = read_text(path)?.parse().map_err(|e| format!("{e}"))?;
    let (width, height) = grid.size();
    if width > limits::GRID_SIZE || height > limits::GRID_SIZE {
        return Err(format!("the grid is too large ({width}x{height})"));
    }
    Ok(grid)
}
