//! Limits on the files of a package, which may be made by others.

/// Number of files in a package.
pub const FILES: usize = 10_000;
/// Depth of the folders of drawings.
pub const FOLDERS: usize = 8;
/// Bytes in a file.
pub const FILE_BYTES: u64 = 4 * 1024 * 1024;
/// Number of frames in a pose.
pub const FRAMES: u32 = 1024;
