use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use charasprite_package::{Checksum, Error, PackageFiles};
use flate2::{Compression, write::GzEncoder};
use tempfile::TempDir;

const MANIFEST: &str =
    "format: 1\nid: \"@alice/clothes\"\nversion: \"1.2.0\"\nlicense: CC0-1.0\ncredits: []\n";

fn example(package: &str) -> PathBuf {
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/packages");
    packages.join(package)
}

fn folder(files: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

fn read(files: &[(&str, &str)]) -> Result<(PackageFiles, Vec<String>), Error> {
    PackageFiles::from_folder(folder(files).path())
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
    gzip.write_all(bytes).unwrap();
    gzip.finish().unwrap()
}

/// Writes the paths as they are, even those that the library refuses to write.
fn tar(entries: &[(&str, &[u8], tar::EntryType)]) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for (path, content, kind) in entries {
        let mut header = tar::Header::new_ustar();
        header.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
        header.set_entry_type(*kind);
        header.set_mode(0o644);
        header.set_size(content.len() as u64);
        header.set_cksum();
        tar.append(&header, *content).unwrap();
    }
    tar.into_inner().unwrap()
}

/// The message for an archive with the manifest and one more file.
fn refused(path: &str, content: &[u8]) -> String {
    let file = tar::EntryType::Regular;
    let entries = [
        ("chara-package.yaml", MANIFEST.as_bytes(), file),
        (path, content, file),
    ];
    let result = PackageFiles::from_archive(&gzip(&tar(&entries)));
    result.expect_err(path).to_string()
}

#[test]
fn examples_survive_a_round_trip() {
    for package in [
        "@charasprite/base/0.1",
        "@example/starter/0.1",
        "@example/winter/0.1",
    ] {
        let (files, left_out) = PackageFiles::from_folder(&example(package)).unwrap();
        assert!(left_out.is_empty(), "{left_out:?}");
        let archive = files.to_archive().unwrap();
        let unpacked = PackageFiles::from_archive(&archive).unwrap();
        assert_eq!(unpacked, files);

        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().join("new");
        unpacked.write_to(&dir).unwrap();
        let (written, _) = PackageFiles::from_folder(&dir).unwrap();
        assert_eq!(written.content_hash(), files.content_hash());
        assert_eq!(written.to_archive().unwrap(), archive);
        assert!(unpacked.write_to(&dir).is_err(), "the folder exists");
    }
}

#[test]
fn hashes_are_as_specified() {
    let (files, _) = read(&[("chara-package.yaml", MANIFEST), ("LICENSE", "abc\n")]).unwrap();
    // sha256sum LICENSE chara-package.yaml | sha256sum
    let list = format!(
        "{}  LICENSE\n{}  chara-package.yaml\n",
        Checksum::of(b"abc\n"),
        Checksum::of(MANIFEST.as_bytes())
    );
    let expected = Checksum::of(list.as_bytes()).to_string();
    assert_eq!(files.content_hash().to_string(), expected);
    assert_eq!(
        Checksum::of(b"abc").to_string(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(files.archive_name(), "alice-clothes-1.2.0.charapack");
}

#[test]
fn line_endings_do_not_change_the_package() {
    let (lf, _) = read(&[("chara-package.yaml", MANIFEST)]).unwrap();
    let (crlf, _) = read(&[("chara-package.yaml", &MANIFEST.replace('\n', "\r\n"))]).unwrap();
    assert_eq!(lf.content_hash(), crlf.content_hash());
    assert_eq!(lf.to_archive().unwrap(), crlf.to_archive().unwrap());

    let error = read(&[("chara-package.yaml", MANIFEST), ("LICENSE", "a\rb")]).unwrap_err();
    assert!(error.to_string().contains("LF"), "{error}");
}

#[test]
fn other_files_are_left_out() {
    let (files, left_out) = read(&[
        ("chara-package.yaml", MANIFEST),
        ("README.md", "text"),
        ("notes.txt", "text"),
        (".git/config", "text"),
        ("components/coat.png", "text"),
        ("components/coat/coat.aseprite", "text"),
        ("components/coat/stand/down/0.pixels.txt", "1"),
        ("components/coat/stand/down/01.pixels.txt", "1"),
    ])
    .unwrap();
    let paths: Vec<_> = files.iter().map(|(path, _)| path).collect();
    assert_eq!(
        paths,
        [
            "README.md",
            "chara-package.yaml",
            "components/coat/stand/down/0.pixels.txt"
        ]
    );
    assert_eq!(
        left_out,
        [
            ".git/",
            "components/coat.png",
            "components/coat/coat.aseprite",
            "components/coat/stand/down/01.pixels.txt",
            "notes.txt"
        ]
    );
}

#[test]
fn folders_need_a_readable_manifest() {
    let error = read(&[("README.md", "text")]).unwrap_err();
    assert!(matches!(error, Error::Missing(_)), "{error}");
    let error = read(&[("chara-package.yaml", "format: 1")]).unwrap_err();
    assert!(matches!(error, Error::File { .. }), "{error}");
    let newer = MANIFEST.replace("format: 1", "format: 2");
    let error = read(&[("chara-package.yaml", &newer)]).unwrap_err();
    assert!(matches!(error, Error::Format(2)), "{error}");
}

#[test]
fn archives_with_other_paths_are_refused() {
    for path in [
        "../evil.txt",
        "/chara-package.yaml",
        "./README.md",
        "components/../README.md",
        "components\\coat.chara-component.yaml",
        "C:/README.md",
        "readme.md",
        "notes.txt",
        "components/Coat.chara-component.yaml",
        "components/coat.chara-rig.yaml",
        "components/coat/0.pixels.txt",
        "components/coat/a/b/c/d/e/f/g/h/i/0.pixels.txt",
    ] {
        let message = refused(path, b"text");
        assert!(message.contains("can contain"), "{path}: {message}");
    }
    let reserved = refused("components/con/stand/0.pixels.txt", b"1");
    assert!(reserved.contains("Windows"), "{reserved}");
    let reserved = refused("rigs/nul.chara-rig.yaml", b"1");
    assert!(reserved.contains("Windows"), "{reserved}");
}

#[test]
fn archives_with_other_contents_are_refused() {
    let twice = refused("chara-package.yaml", MANIFEST.as_bytes());
    assert!(twice.contains("twice"), "{twice}");
    let crlf = refused("README.md", b"a\r\n");
    assert!(crlf.contains("LF"), "{crlf}");
    let binary = refused("README.md", &[0xff]);
    assert!(binary.contains("UTF-8"), "{binary}");
    let large = refused("README.md", &vec![b'a'; 4 * 1024 * 1024 + 1]);
    assert!(large.contains("too large"), "{large}");
}

#[test]
fn links_in_archives_are_refused() {
    for kind in [
        tar::EntryType::Symlink,
        tar::EntryType::Link,
        tar::EntryType::Directory,
        tar::EntryType::Fifo,
    ] {
        let error = PackageFiles::from_archive(&gzip(&tar(&[("README.md", b"", kind)])));
        let error = error.unwrap_err().to_string();
        assert!(error.contains("regular"), "{error}");
    }
}

#[test]
fn damaged_archives_are_refused() {
    let file = tar::EntryType::Regular;
    let good = tar(&[("chara-package.yaml", MANIFEST.as_bytes(), file)]);
    assert!(PackageFiles::from_archive(&gzip(&good)).is_ok());

    let mut hidden = good.clone();
    hidden.extend(tar(&[("README.md", b"text", file)]));
    let cut = &good[..512 + MANIFEST.len() - 1];
    for bytes in [&hidden[..], cut] {
        let error = PackageFiles::from_archive(&gzip(bytes)).unwrap_err();
        assert!(matches!(error, Error::Archive(_)), "{error}");
    }
    let archive = gzip(&good);
    for bytes in [&archive[..archive.len() - 1], b"text", b""] {
        assert!(PackageFiles::from_archive(bytes).is_err());
    }
}

#[cfg(unix)]
#[test]
fn links_in_folders_are_refused() {
    let dir = folder(&[("chara-package.yaml", MANIFEST), ("notes.txt", "text")]);
    std::os::unix::fs::symlink("notes.txt", dir.path().join("README.md")).unwrap();
    let error = PackageFiles::from_folder(dir.path()).unwrap_err();
    assert!(error.to_string().contains("link"), "{error}");
}
