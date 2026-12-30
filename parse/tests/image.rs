//! Image parser tests. Uses minimal valid PNG/JPEG.

#[test]
fn parse_png_1x1() {
    // Minimal 1x1 red PNG
    let png: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63, 0xf8,
        0xff, 0xff, 0x3f, 0x00, 0x05, 0xfe, 0x02, 0xfe, 0xdc, 0xcc, 0x59, 0xe7, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let img = parse::image::parse_png(png).unwrap();
    assert_eq!(img.width, 1);
    assert_eq!(img.height, 1);
}

const FIELDS: &[u8] = include_bytes!("fixtures/fields.jpg");
const FIELDS_PROGRESSIVE: &[u8] = include_bytes!("fixtures/fields_progressive.jpg");

#[test]
fn png_filters_and_interlacing_give_the_exact_pixels() {
    let plain = include_bytes!("fixtures/slope.png");
    let interlaced = include_bytes!("fixtures/slope_interlaced.png");
    for file in [&plain[..], interlaced] {
        let image = parse::image::parse_png(file).unwrap();
        assert_eq!((image.width, image.height), (13, 11));
        for (i, pixel) in image.data.as_chunks().0.iter().enumerate() {
            let (x, y) = (i as u8 % 13, i as u8 / 13);
            assert_eq!(pixel, &[x * 19, y * 23, x * y, 255 - x], "at {x}, {y}");
        }
    }
}

#[test]
fn a_changed_png_is_an_error() {
    let mut file = include_bytes!("fixtures/slope.png").to_vec();
    let middle = file.len() / 2;
    file[middle] ^= 1;
    assert!(parse::image::parse_png(&file).is_err());
}

#[test]
fn jpeg_shows_the_colors_of_the_picture() {
    let image = parse::image::parse_jpeg(FIELDS).unwrap();
    assert_eq!((image.width, image.height), (40, 48));
    for (x, y, color) in [
        (6, 6, [255, 0, 0]),
        (34, 6, [0, 255, 0]),
        (6, 24, [0, 0, 255]),
        (34, 24, [255, 255, 255]),
        (20, 42, [120, 120, 120]),
    ] {
        let pixel = &image.data[4 * (y * 40 + x)..][..4];
        for (value, expected) in pixel.iter().zip(color) {
            assert!(value.abs_diff(expected) < 6, "{pixel:?} at {x}, {y}");
        }
        assert_eq!(pixel[3], 255);
    }
}

#[test]
fn a_progressive_jpeg_is_the_same_picture() {
    let plain = parse::image::parse_jpeg(FIELDS).unwrap();
    let progressive = parse::image::parse_jpeg(FIELDS_PROGRESSIVE).unwrap();
    assert!(plain.data == progressive.data);
}
