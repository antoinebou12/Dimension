//! Files from the internet may be cut off or changed. A parser may refuse them, but never crash.

use parse::archive::{list_tar, list_zip, read_tar_file, read_zip_file};

/// Reads all beginnings of a file, and copies of it with random changes.
fn damage(name: &str, file: &[u8], read: fn(&[u8])) {
    for end in (0..=file.len()).step_by(1 + file.len() / 300) {
        read(&file[..end]);
    }
    let mut state = 1_u32;
    let mut random = |below: usize| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as usize % below
    };
    for round in 0..1000 {
        let mut copy = file.to_vec();
        for _ in 0..=round % 4 {
            copy[random(file.len())] = random(256) as u8;
        }
        let result = std::panic::catch_unwind(|| read(&copy));
        assert!(result.is_ok(), "{name}, round {round}");
    }
}

macro_rules! damage {
    ($name:literal, $read:expr) => {
        damage($name, include_bytes!(concat!("fixtures/", $name)), $read)
    };
}

#[test]
fn damaged_images_never_crash() {
    damage!("slope.png", |file| drop(parse::image::parse_png(file)));
    damage!("slope_interlaced.png", |file| drop(
        parse::image::parse_png(file)
    ));
    damage!("fields.jpg", |file| drop(parse::image::parse_jpeg(file)));
    damage!("fields_progressive.jpg", |file| drop(
        parse::image::parse_jpeg(file)
    ));
}

#[test]
fn damaged_archives_never_crash() {
    damage!("files.zip", |file| {
        for entry in list_zip(file).unwrap_or_default() {
            drop(read_zip_file(file, &entry.name));
        }
    });
    damage!("files_gnu.tar", |file| {
        for entry in list_tar(file).unwrap_or_default() {
            drop(read_tar_file(file, &entry.name));
        }
    });
}

#[test]
fn damaged_texts_and_meshes_never_crash() {
    damage!("box.ply", |file| drop(parse::ply::parse(file)));
    damage!("sample.xml", |file| drop(parse::xml::parse(file)));
    damage!("sample.json", |file| drop(parse::json::parse(file)));
    damage!("square.glb", |file| drop(parse::vrm::parse(file)));
}

#[test]
fn damaged_shapes_and_motions_never_crash() {
    damage!("box.obj", |file| drop(parse::obj::parse(file, None)));
    damage!("sample.mtl", |file| drop(parse::mtl::parse(file)));
    damage!("box.stl", |file| drop(parse::stl::parse(file)));
    damage!("sample.bvh", |file| drop(parse::bvh::parse(file)));
    damage!("sample.toon", |file| drop(parse::toon::parse(file)));
}
