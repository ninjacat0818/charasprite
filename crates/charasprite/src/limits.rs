//! Limits for reading assets made by others.

/// Side of the canvas and of a crop.
pub const CANVAS_SIZE: u32 = 4096;
/// Side of a grid.
pub const GRID_SIZE: usize = 4096;
/// Absolute value of `at` and offsets.
pub const POSITION: i32 = 4096;
/// Side of the output.
pub const OUTPUT_SIZE: u32 = 8192;
/// Number of files in a package.
pub const FILES: usize = 10_000;
/// Depth of the folders of drawings.
pub const FOLDERS: usize = 8;
/// Bytes in a YAML file.
pub const FILE_BYTES: u64 = 4 * 1024 * 1024;
/// Depth of the character tree.
pub const DEPTH: usize = 32;
/// Number of frames in a pose.
pub const FRAMES: u32 = 1024;
