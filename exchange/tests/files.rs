//! Pictures, archives, USD, OBJ, STL and CSV, read again by something else than the writer.

mod common;

use common::{RATE, STEPS, cube, stage};
use exchange::stage::{Node, Stage};
use exchange::{
    decode_png, encode_png, usd_pictures, write_csv, write_obj_zip, write_stl, write_usda,
    write_usdz,
};
use parse::archive::{list_zip, read_zip_file};
use std::collections::HashSet;

/// Gradients, noise and flat areas.
fn picture(width: u32, height: u32, clear: bool) -> Vec<u8> {
    let mut random = 7_u32;
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    pixels
        .flat_map(|(x, y)| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = if y % 32 < 8 { (random >> 24) as u8 } else { 0 };
            let alpha = if clear { (x / 2) as u8 } else { 255 };
            [
                x as u8,
                (x + y) as u8 ^ noise,
                if y > 60 { 200 } else { noise },
                alpha,
            ]
        })
        .collect()
}

#[test]
fn pictures_survive_png() {
    for (width, height, clear) in [(300, 211, false), (257, 100, true), (1, 1, false)] {
        let rgba = picture(width, height, clear);
        let png = encode_png(width, height, &rgba);
        let other = parse::image::parse_png(&png).unwrap();
        assert_eq!(
            (other.width, other.height),
            (width as usize, height as usize)
        );
        assert!(other.data == rgba && decode_png(&png).unwrap() == (width, height, rgba));
        // Damage gives an error, but no panic.
        for at in (0..png.len()).step_by(1 + png.len() / 200) {
            let mut damaged = png.clone();
            damaged[at] ^= 0x15;
            assert!(decode_png(&damaged).is_err() && decode_png(&png[..at]).is_err());
        }
    }
    let flat = vec![255; 4 * 512 * 512];
    let size = encode_png(512, 512, &flat).len();
    assert!(size < 4000, "{size} bytes for nothing");
}

/// Checks brackets, names and paths of a text in USD. Returns the paths of all prims.
fn read_usda(text: &str) -> HashSet<String> {
    let mut paths = HashSet::new();
    let mut path: Vec<String> = Vec::new();
    let mut open = Vec::new();
    let mut next = None;
    let (_, body) = text.split_once("\n)\n").unwrap();
    for line in body.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("def ") {
            let name = rest.split('"').nth(1).unwrap().to_owned();
            assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
            assert!(!name.starts_with(|c: char| c.is_ascii_digit()));
            next = Some(name);
        }
        let mut quoted = false;
        let mut before = ' ';
        for c in line.chars() {
            match c {
                '"' if before != '\\' => quoted = !quoted,
                '{' if !quoted => {
                    let prim = line == "{";
                    open.push(if prim { 'P' } else { '{' });
                    if prim {
                        path.push(next.take().unwrap());
                        assert!(
                            paths.insert(format!("/{}", path.join("/"))),
                            "{path:?} twice"
                        );
                    }
                }
                '(' | '[' if !quoted => open.push(c),
                '}' if !quoted => match open.pop() {
                    Some('P') => _ = path.pop(),
                    other => assert_eq!(other, Some('{'), "{line}"),
                },
                ')' if !quoted => assert_eq!(open.pop(), Some('('), "{line}"),
                ']' if !quoted => assert_eq!(open.pop(), Some('['), "{line}"),
                _ => {}
            }
            before = c;
        }
        assert!(!quoted, "{line}");
    }
    assert!(open.is_empty() && path.is_empty());
    for target in text
        .split('<')
        .skip(1)
        .map(|rest| rest.split('>').next().unwrap())
    {
        let prim = target.split('.').next().unwrap();
        assert!(paths.contains(prim), "nothing at {target}");
    }
    paths
}

#[test]
fn usd_has_a_sound_tree_and_all_its_pictures() {
    let stage = stage();
    let text = write_usda(&stage).unwrap();
    let paths = read_usda(&text);
    for path in [
        "Floor__large/Mesh",
        "Box_1/Box_1/Mesh",
        "_2_B_lle",
        "Sun/Light",
        "Sky",
        "Camera",
    ] {
        assert!(
            paths.contains(&format!("/World/{path}")),
            "{path} of {paths:?}"
        );
    }
    assert!(text.contains(&format!("endTimeCode = {}", STEPS - 1)));
    assert!(text.contains(&format!("timeCodesPerSecond = {RATE}")));
    // The box starts with a square root of time, so it needs many keys. The ball needs two.
    let samples = |of: &str| {
        let (_, rest) = text.split_once(&format!("\"{of}\" (")).unwrap();
        let (_, rest) = rest.split_once("translate.timeSamples = {").unwrap();
        rest.split_once('}').unwrap().0.matches(": (").count()
    };
    assert!(samples("Box_1") > 40 && samples("_2_B_lle") == 2);

    let package = write_usdz(&stage).unwrap();
    let files = list_zip(&package).unwrap();
    assert_eq!(files[0].name, "scene.usda");
    for picture in text.split('@').skip(1).step_by(2) {
        let bytes = read_zip_file(&package, picture).unwrap();
        // USDZ needs the plain bytes of every file at a multiple of 64.
        let place = package
            .windows(bytes.len())
            .position(|window| window == bytes)
            .unwrap();
        assert_eq!(place % 64, 0, "{picture}");
    }
    assert_eq!(
        read_zip_file(&package, "scene.usda").unwrap(),
        text.as_bytes()
    );

    // A sky without its picture is still a light.
    let mut plain = stage;
    plain.environment.as_mut().unwrap().rgb.clear();
    let text = write_usda(&plain).unwrap();
    assert!(read_usda(&text).contains("/World/Sky") && !text.contains("sky.exr"));
    let pictures = usd_pictures(&plain).unwrap();
    assert!(pictures.iter().all(|(name, _)| !name.contains("sky")));
}

/// Six times the volume inside of triangles, which is negative if they are inside out.
fn volume(corners: &[[f32; 3]]) -> f32 {
    let volume = |[a, b, c]: &[[f32; 3]; 3]| {
        a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    corners.as_chunks::<3>().0.iter().map(volume).sum::<f32>() / 6.0
}

/// A box in a turned box, with a mirror in between, and a hidden one.
fn boxes() -> Stage {
    let node = |scale: [f32; 3], parent: Option<usize>, visible| Node {
        name: "A box".into(),
        translation: [1.0, 2.0, 3.0],
        rotation: [0.5, 0.5, 0.5, 0.5],
        scale,
        parent,
        visible,
        mesh: Some(0),
        ..Node::default()
    };
    Stage {
        nodes: vec![
            node([1.0, 2.0, 3.0], None, true),
            node([-0.5, 0.5, 0.5], Some(0), true),
            node([1.0; 3], None, false),
        ],
        meshes: vec![cube(0.5)],
        ..Stage::default()
    }
}

#[test]
fn obj_and_stl_keep_the_volume() {
    let expected = 6.0 + 0.125 * 6.0;
    let stl = write_stl(&boxes()).unwrap();
    assert_eq!(stl.len(), 84 + 50 * 24);
    let corners: Vec<[f32; 3]> = stl[84..]
        .as_chunks::<50>()
        .0
        .iter()
        .flat_map(|t| {
            let number = |i: usize| f32::from_le_bytes(t[4 * i..4 * i + 4].try_into().unwrap());
            [1, 2, 3].map(|c| [0, 1, 2].map(|k| number(3 * c + k)))
        })
        .collect();
    assert!((volume(&corners) - expected).abs() < 1e-4);

    let archive = write_obj_zip(&boxes()).unwrap();
    let obj = parse::obj::parse(&read_zip_file(&archive, "scene.obj").unwrap(), None).unwrap();
    assert_eq!(obj.meshes.len(), 2);
    let vertices = obj.meshes.iter().flat_map(|mesh| &mesh.vertices);
    let corners: Vec<[f32; 3]> = vertices
        .map(|v| [0, 1, 2].map(|k| v.position.coords[k]))
        .collect();
    assert!((volume(&corners) - expected).abs() < 1e-4);

    let archive = write_obj_zip(&stage()).unwrap();
    let mtl = String::from_utf8(read_zip_file(&archive, "scene.mtl").unwrap()).unwrap();
    let pictures: Vec<_> = mtl
        .split_whitespace()
        .filter(|word| word.ends_with(".png"))
        .collect();
    assert_eq!(pictures.len(), 4);
    for picture in pictures {
        decode_png(&read_zip_file(&archive, picture).unwrap()).unwrap();
    }
}

#[test]
fn csv_has_places_and_velocities() {
    let text = write_csv(&stage()).unwrap();
    // The box with its child, the ball and the cloth.
    assert_eq!(text.lines().count(), 1 + 4 * STEPS);
    let row = text
        .lines()
        .filter(|line| line.contains(",1,Box 1,"))
        .nth(60)
        .unwrap();
    let numbers: Vec<f32> = row.split(',').filter_map(|x| x.parse().ok()).collect();
    let [time, .., speed, _] = numbers[..] else {
        panic!("{row}")
    };
    assert_eq!(time, 2.0);
    assert!((speed + 9.81).abs() < 0.01, "{row}");
}
