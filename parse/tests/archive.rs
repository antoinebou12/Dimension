//! Archive parser tests.

#[test]
fn list_zip_empty() {
    // Minimal empty ZIP
    let zip_data: &[u8] = &[
        0x50, 0x4b, 0x05, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let entries = parse::archive::list_zip(zip_data).unwrap();
    assert!(entries.is_empty());
}

use parse::archive::{list_tar, list_zip, read_tar_file, read_zip_file};
use parse::error::ParseError;

const ZIP: &[u8] = include_bytes!("fixtures/files.zip");

fn story() -> Vec<u8> {
    "The box is empty. ".repeat(40).into_bytes()
}

#[test]
fn zip_files_are_listed_and_unpacked() {
    let entries = list_zip(ZIP).unwrap();
    let entries: Vec<_> = entries
        .iter()
        .map(|e| (e.name.as_str(), e.size, e.is_dir))
        .collect();
    assert_eq!(
        entries,
        [
            ("models/", None, true),
            ("models/a.txt", Some(5), false),
            ("models/story.txt", Some(720), false),
        ]
    );
    assert_eq!(read_zip_file(ZIP, "models/a.txt").unwrap(), b"plain");
    assert_eq!(read_zip_file(ZIP, "models/story.txt").unwrap(), story());
    assert!(read_zip_file(ZIP, "models/b.txt").is_err());
}

#[test]
fn encrypted_and_changed_zip_files_are_errors() {
    let list = ZIP.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    let second = list + 46 + "models/".len();
    let mut encrypted = ZIP.to_vec();
    encrypted[second + 8] |= 1;
    let error = read_zip_file(&encrypted, "models/a.txt").unwrap_err();
    assert!(matches!(error, ParseError::Unsupported(_)), "{error}");

    let mut changed = ZIP.to_vec();
    let place = ZIP.windows(5).position(|w| w == b"plain").unwrap();
    changed[place] = b'P';
    assert!(read_zip_file(&changed, "models/a.txt").is_err());
}

#[test]
fn tar_files_can_have_long_names() {
    let name = format!("{}story.txt", "models/".repeat(25));
    let gnu = include_bytes!("fixtures/files_gnu.tar");
    let pax = include_bytes!("fixtures/files_pax.tar");
    for file in [&gnu[..], pax] {
        let entries = list_tar(file).unwrap();
        let entries: Vec<_> = entries.iter().map(|e| (e.name.as_str(), e.size)).collect();
        assert_eq!(entries, [("a.txt", 5), (name.as_str(), 720)]);
        assert_eq!(read_tar_file(file, "a.txt").unwrap(), b"plain");
        assert_eq!(read_tar_file(file, &name).unwrap(), story());
    }
}
