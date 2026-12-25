use std::fmt;

use sha2::{Digest, Sha256};

macro_rules! hash {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name([u8; 32]);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({self})", stringify!($name))
            }
        }
    };
}

hash!(
    /// SHA-256 of an archive, to check a download before it is unpacked.
    Checksum
);
hash!(
    /// SHA-256 of the list of the files in a package, which identifies the package however it is
    /// compressed.
    ContentHash
);

impl Checksum {
    pub fn of(archive: &[u8]) -> Self {
        Checksum(Sha256::digest(archive).into())
    }
}

impl ContentHash {
    /// The files must be sorted by path.
    pub(crate) fn of<'a>(files: impl Iterator<Item = (&'a str, &'a str)>) -> Self {
        let mut list = Sha256::new();
        for (path, text) in files {
            // Written in the same way as a checksum
            let file = Checksum::of(text.as_bytes());
            list.update(format!("{file}  {path}\n"));
        }
        ContentHash(list.finalize().into())
    }
}
