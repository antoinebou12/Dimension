use super::decoder::decode;
use algorithms::images::jpeg::*;
use algorithms::images::picture::lighthouse;
use algorithms::more_statistic::Pcg32;
use std::f64::consts::PI;

const BOTH: [ColorDetail; 2] = [ColorDetail::Full, ColorDetail::Quarter];

#[test]
fn the_transform_follows_its_definition_and_comes_back() {
    let mut random = Pcg32::new(1);
    let block: [f32; 64] = std::array::from_fn(|_| random.below(256) as f32 - 128.0);
    let found = dct(&block);
    for (i, value) in found.iter().enumerate() {
        let size = |k: usize| if k == 0 { 0.5_f64.sqrt() } else { 1.0 };
        let wave = |x: usize, k: usize| (((2 * x + 1) * k) as f64 * PI / 16.0).cos();
        let sum: f64 = (0..64)
            .map(|p| f64::from(block[p]) * wave(p % 8, i % 8) * wave(p / 8, i / 8))
            .sum();
        let exact = 0.25 * size(i % 8) * size(i / 8) * sum;
        assert!(
            (f64::from(*value) - exact).abs() < 1e-2,
            "{i}: {value} {exact}"
        );
    }
    let back = inverse_dct(&found);
    assert!(back.iter().zip(&block).all(|(a, b)| (a - b).abs() < 1e-3));
}

#[test]
fn the_zigzag_walks_along_the_diagonals() {
    for pair in ZIGZAG.windows(2) {
        let [(x0, y0), (x1, y1)] = [pair[0], pair[1]].map(|i| (i % 8, i / 8));
        // Along a diagonal, or one step to the next one.
        assert!(x1 + y1 == x0 + y0 || x1 + y1 == x0 + y0 + 1);
        assert!(x0.abs_diff(x1) <= 1 && y0.abs_diff(y1) <= 1);
    }
    let mut sorted = ZIGZAG;
    sorted.sort_unstable();
    assert_eq!(sorted, std::array::from_fn(|i| i));
}

#[test]
fn colors_come_back() {
    assert_eq!(to_ycbcr([255; 3]).map(f32::round), [255.0, 128.0, 128.0]);
    assert_eq!(to_ycbcr([255, 0, 0]).map(f32::round), [76.0, 85.0, 256.0]);
    let mut random = Pcg32::new(2);
    for _ in 0..1000 {
        let color = [(); 3].map(|()| random.below(256) as u8);
        assert_eq!(to_rgb(to_ycbcr(color)), color);
    }
}

/// Codes from the tables K.3 to K.6 of the standard.
#[test]
fn the_codes_are_the_ones_of_the_standard() {
    let code = |table: &CodeLengths, symbol: u8| {
        let (code, length) = table.codes()[usize::from(symbol)];
        format!("{code:0width$b}", width = usize::from(length))
    };
    assert_eq!(code(&AVERAGE_CODES[0], 0), "00");
    assert_eq!(code(&AVERAGE_CODES[0], 5), "110");
    assert_eq!(code(&AVERAGE_CODES[0], 11), "111111110");
    assert_eq!(code(&AVERAGE_CODES[1], 11), "11111111110");
    assert_eq!(code(&DETAIL_CODES[0], 0x00), "1010");
    assert_eq!(code(&DETAIL_CODES[0], 0x01), "00");
    assert_eq!(code(&DETAIL_CODES[0], 0x11), "1100");
    assert_eq!(code(&DETAIL_CODES[0], 0xf0), "11111111001");
    assert_eq!(code(&DETAIL_CODES[0], 0xfa), "1111111111111110");
    assert_eq!(code(&DETAIL_CODES[1], 0x00), "00");
    assert_eq!(code(&DETAIL_CODES[1], 0xf0), "1111111010");
    assert_eq!(code(&DETAIL_CODES[1], 0xfa), "1111111111111110");
}

#[test]
fn run_lengths_keep_every_number() {
    let mut random = Pcg32::new(3);
    for round in 0..200 {
        let mut levels = [0_i16; 64];
        for _ in 0..random.below(12) {
            let value = random.below(1 << random.clone().below(11)) as i16;
            let sign = if random.below(2) == 0 { 1 } else { -1 };
            levels[random.below(64) as usize] = sign * value;
        }
        // Without a zero at the end, there is no end symbol.
        levels[63] = i16::from(round == 0);
        let mut ordered = vec![levels[0]];
        run_lengths(&levels, |symbol| {
            if symbol == Symbol::END {
                ordered.resize(64, 0);
                return;
            }
            ordered.resize(ordered.len() + usize::from(symbol.zeros), 0);
            ordered.push(symbol.value);
            // The number has to come back from its size and its bits.
            let (bits, size) = (i32::from(symbol.bits()), symbol.size());
            let negative = size > 0 && bits < 1 << (size - 1);
            let value = bits - if negative { (1 << size) - 1 } else { 0 };
            assert_eq!(value, i32::from(symbol.value));
        });
        assert_eq!(ordered, ZIGZAG.map(|i| levels[i]));
    }
}

#[test]
fn files_of_every_size_can_be_read() {
    let mut random = Pcg32::new(4);
    for (width, height) in [(1, 1), (7, 9), (16, 16), (33, 20), (100, 3)] {
        let image = lighthouse(width, height);
        for detail in BOTH {
            let picture = decode(&encode(&image, width, height, 95, detail).unwrap());
            assert_eq!((picture.width, picture.height), (width, height));
            assert_eq!(picture.rgb.len(), image.len());
        }
        // Random pixels are the hardest image, with the longest codes.
        let noise: Vec<u8> = image.iter().map(|_| random.next_u32() as u8).collect();
        for image in [image, noise] {
            let file = encode(&image, width, height, 100, ColorDetail::Full).unwrap();
            let same = similarity(&image, &decode(&file).rgb);
            assert!(same > 44.0, "{width} × {height}: {same}");
        }
    }
}

#[test]
fn more_quality_costs_more_bytes_and_looks_better() {
    let (width, height) = (96, 72);
    let image = lighthouse(width, height);
    for detail in BOTH {
        let results = [1, 5, 10, 25, 50, 75, 90, 98].map(|quality| {
            let file = encode(&image, width, height, quality, detail).unwrap();
            (file.len(), similarity(&image, &decode(&file).rgb))
        });
        let better = |pair: &[(usize, f64)]| pair[0].0 < pair[1].0 && pair[0].1 < pair[1].1;
        assert!(results.windows(2).all(better), "{results:?}");
        assert!(
            results[4].0 < image.len() / 6 && results[4].1 > 25.0,
            "{results:?}"
        );
    }
    let [full, quarter] = BOTH.map(|d| encode(&image, width, height, 50, d).unwrap().len());
    assert!(quarter < full);
}

#[test]
fn an_even_image_keeps_its_color() {
    let image = [180, 120, 40].repeat(40 * 24);
    for detail in BOTH {
        let picture = decode(&encode(&image, 40, 24, 90, detail).unwrap());
        let mut pairs = picture.rgb.iter().zip(&image);
        assert!(pairs.all(|(a, b)| a.abs_diff(*b) <= 2));
    }
}

#[test]
fn wrong_input_is_an_error() {
    let encode = |bytes, w, h, q| encode(&vec![0; bytes], w, h, q, ColorDetail::Full);
    for (width, height) in [(0, 4), (65_536, 1), (5, 0)] {
        let error = EncodeError::Size { width, height };
        assert_eq!(encode(0, width, height, 50), Err(error));
    }
    let (expected, found) = (12, 11);
    let error = EncodeError::Length { expected, found };
    assert_eq!(encode(11, 2, 2, 50), Err(error));
    assert_eq!(encode(12, 2, 2, 0), Err(EncodeError::Quality(0)));
    assert_eq!(encode(12, 2, 2, 101), Err(EncodeError::Quality(101)));
    assert!(encode(3 * 65_535, 65_535, 1, 1).is_ok());
}

#[test]
fn small_channels_are_averages_and_equal_images_are_the_same() {
    let plane = [1.0, 3.0, 10.0, 5.0, 7.0, 20.0];
    assert_eq!(shrink(&plane, 3, 2), [4.0, 15.0]);
    assert_eq!(shrink(&plane, 3, 1), plane);
    assert_eq!(similarity(&[1, 2], &[1, 2]), f64::INFINITY);
    assert_eq!(similarity(&[0, 0], &[255, 255]), 0.0);
}
