//! Limits for reading assets made by others.

pub use charasprite_format::limits::*;

/// Side of the canvas and of a crop.
pub const CANVAS_SIZE: u32 = 4096;
/// Side of a grid.
pub const GRID_SIZE: usize = 4096;
/// Absolute value of `at` and offsets.
pub const POSITION: i32 = 4096;
/// Side of the output.
pub const OUTPUT_SIZE: u32 = 8192;
/// Depth of the character tree.
pub const DEPTH: usize = 32;
