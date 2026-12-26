use std::io::{self, Read};

use charasprite_format::limits;
use flate2::{Compression, GzBuilder, bufread::GzDecoder};

use crate::{
    Error, PackageFiles,
    files::{Files, text},
};

/// Extension of the file name of an archive.
pub const EXTENSION: &str = "charapack";
/// Bytes in an archive.
pub const ARCHIVE_BYTES: usize = 16 * 1024 * 1024;
/// Bytes in an archive after decompression, headers included.
pub const UNPACKED_BYTES: usize = 128 * 1024 * 1024;

impl PackageFiles {
    /// Makes the archive. The same files give the same bytes.
    pub fn to_archive(&self) -> Result<Vec<u8>, Error> {
        let tar = self.to_tar().map_err(invalid)?;
        if tar.len() > UNPACKED_BYTES {
            return Err(too_large("the files", UNPACKED_BYTES));
        }
        let archive = compress(&tar).map_err(invalid)?;
        if archive.len() > ARCHIVE_BYTES {
            return Err(too_large("the archive", ARCHIVE_BYTES));
        }
        Ok(archive)
    }

    fn to_tar(&self) -> io::Result<Vec<u8>> {
        let mut tar = tar::Builder::new(Vec::new());
        for (path, text) in self.iter() {
            // The time and the owner are 0
            let mut header = tar::Header::new_ustar();
            header.set_entry_type(tar::EntryType::Regular);
            header.set_mode(0o644);
            header.set_uid(0);
            header.set_gid(0);
            header.set_mtime(0);
            header.set_size(text.len() as u64);
            tar.append_data(&mut header, path, text.as_bytes())?;
        }
        tar.into_inner()
    }

    /// Reads an archive, which may be made by anyone.
    pub fn from_archive(archive: &[u8]) -> Result<Self, Error> {
        if archive.len() > ARCHIVE_BYTES {
            return Err(too_large("the archive", ARCHIVE_BYTES));
        }
        let bytes = decompress(archive, UNPACKED_BYTES)?;
        let mut tar = tar::Archive::new(&bytes[..]);
        let mut files = Files::default();
        for entry in tar.entries().map_err(invalid)? {
            let mut entry = entry.map_err(invalid)?;
            // Never treated as a path of the file system before it is checked
            let path = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
            if entry.header().entry_type() != tar::EntryType::Regular {
                let message = "not a regular file".to_owned();
                return Err(Error::File { path, message });
            }
            let size = entry.size();
            if size > limits::FILE_BYTES {
                return Err(Error::TooLarge(path));
            }
            let mut content = Vec::new();
            entry.read_to_end(&mut content).map_err(invalid)?;
            if content.len() as u64 != size {
                return Err(Error::Archive(format!("{path} is cut off")));
            }
            let content = text(&path, content)?;
            files.add(path, content)?;
        }
        // Other tools could read more files from here
        if tar.into_inner().iter().any(|byte| *byte != 0) {
            return Err(Error::Archive("there is data after the files".to_owned()));
        }
        files.finish()
    }
}

fn compress(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let builder = GzBuilder::new().mtime(0);
    // 255 is "unknown", so that it does not depend on the system
    let mut gzip = builder
        .operating_system(255)
        .read(bytes, Compression::best());
    let mut archive = Vec::new();
    gzip.read_to_end(&mut archive)?;
    Ok(archive)
}

/// Stops as soon as the result is larger than the limit.
fn decompress(archive: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    let mut gzip = GzDecoder::new(archive);
    let mut bytes = Vec::new();
    let mut limited = gzip.by_ref().take(limit as u64 + 1);
    limited.read_to_end(&mut bytes).map_err(invalid)?;
    if bytes.len() > limit {
        return Err(too_large("the files", limit));
    }
    if !gzip.into_inner().is_empty() {
        return Err(Error::Archive("there is data after the end".to_owned()));
    }
    Ok(bytes)
}

fn invalid(error: io::Error) -> Error {
    Error::Archive(error.to_string())
}

fn too_large(what: &str, limit: usize) -> Error {
    Error::TooLarge(format!("{what} can be up to {} MiB", limit / 1024 / 1024))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decompression_stops_at_the_limit() {
        let archive = compress(&[0; 1000]).unwrap();
        assert_eq!(decompress(&archive, 1000).unwrap().len(), 1000);
        assert!(matches!(decompress(&archive, 999), Err(Error::TooLarge(_))));
    }

    #[test]
    fn data_after_the_compressed_part_is_refused() {
        let mut archive = compress(b"abc").unwrap();
        archive.extend(compress(b"def").unwrap());
        assert!(matches!(decompress(&archive, 1000), Err(Error::Archive(_))));
    }
}
