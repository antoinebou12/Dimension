//! Bindings of `algorithms::images` for its pages.

use algorithms::images::edges::{Edge, Gradient, link_edges, thin_lines};
use algorithms::images::jpeg::{
    self, AVERAGE_CODES, ColorDetail, DETAIL_CODES, Symbol, ZIGZAG, quantization_tables,
};
use algorithms::images::{filters, picture};
use algorithms::more_statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// Number of rows, if the image is not empty and all rows are complete.
fn check(values: usize, width: u32, channels: usize) -> Result<(usize, usize), String> {
    let row = width as usize * channels;
    if row == 0 || values == 0 || !values.is_multiple_of(row) {
        return Err(format!("{values} values are not complete rows of {width}"));
    }
    Ok((width as usize, values / row))
}

/// A lighthouse at sunset, as red, green and blue bytes.
#[wasm_bindgen(js_name = testPicture)]
pub fn test_picture(width: u32, height: u32) -> Result<Vec<u8>, String> {
    if !(1..=2048).contains(&width) || !(1..=2048).contains(&height) {
        return Err(format!("no picture with {width} × {height} pixels"));
    }
    Ok(picture::lighthouse(width as usize, height as usize))
}

/// The same picture in gray, from 0 to 255. A part of the pixels becomes black or white.
#[wasm_bindgen(js_name = testPictureGray)]
pub fn test_picture_gray(width: u32, height: u32, noise: f64) -> Result<Vec<f32>, String> {
    let mut gray = picture::brightness(&test_picture(width, height)?);
    filters::add_salt_and_pepper(&mut gray, noise, &mut Pcg32::new(1));
    Ok(gray)
}

/// The bytes of a JPEG file. `quarter` keeps one color for 2 × 2 pixels.
#[wasm_bindgen(js_name = jpegEncode)]
pub fn jpeg_encode(rgb: &[u8], width: u32, quality: u8, quarter: bool) -> Result<Vec<u8>, String> {
    let (width, height) = check(rgb.len(), width, 3)?;
    let detail = if quarter {
        ColorDetail::Quarter
    } else {
        ColorDetail::Full
    };
    jpeg::encode(rgb, width, height, quality, detail).map_err(|e| e.to_string())
}

/// How similar two images are, in decibels.
#[wasm_bindgen(js_name = jpegSimilarity)]
pub fn jpeg_similarity(a: &[u8], b: &[u8]) -> Result<f64, String> {
    if a.len() == b.len() {
        Ok(jpeg::similarity(a, b))
    } else {
        Err("the images have different sizes".to_owned())
    }
}

/// One block of a channel (0 for brightness, 1 for blue, 2 for red), with 0 in the middle.
fn block_of(rgb: &[u8], width: usize, column: usize, row: usize, channel: usize) -> [f32; 64] {
    std::array::from_fn(|i| {
        let at = 3 * ((8 * row + i / 8) * width + 8 * column + i % 8);
        jpeg::to_ycbcr([rgb[at], rgb[at + 1], rgb[at + 2]])[channel] - 128.0
    })
}

/// All stages of one block, each with 64 numbers: the channel minus 128, the coefficients, the
/// steps, the rounded levels, the levels times the steps, and the channel that comes back.
///
/// After them comes the first level of the block before, which the file needs as well.
#[wasm_bindgen(js_name = jpegBlock)]
pub fn jpeg_block(
    rgb: &[u8],
    width: u32,
    column: u32,
    row: u32,
    channel: u32,
    quality: u8,
) -> Result<Vec<f32>, String> {
    let (width, height) = check(rgb.len(), width, 3)?;
    let (column, row, channel) = (column as usize, row as usize, channel as usize);
    let columns = width / 8;
    if column >= columns || row >= height / 8 || channel > 2 {
        return Err(format!("no complete block ({column}, {row}) in {channel}"));
    }
    let steps = quantization_tables(quality)[channel.min(1)];
    let block = block_of(rgb, width, column, row, channel);
    let coefficients = jpeg::dct(&block);
    let levels = jpeg::quantize(&coefficients, &steps);
    let restored: [f32; 64] = std::array::from_fn(|i| f32::from(levels[i]) * f32::from(steps[i]));
    let before = match row * columns + column {
        0 => 0,
        i => {
            let block = block_of(rgb, width, (i - 1) % columns, (i - 1) / columns, channel);
            jpeg::quantize(&jpeg::dct(&block), &steps)[0]
        }
    };
    let mut out = Vec::with_capacity(6 * 64 + 1);
    out.extend(block);
    out.extend(coefficients);
    out.extend(steps.map(f32::from));
    out.extend(levels.map(f32::from));
    out.extend(restored);
    out.extend(jpeg::inverse_dct(&restored));
    out.push(f32::from(before));
    Ok(out)
}

/// The symbols of a block with their Huffman codes. `levels` are the 64 rounded numbers, and
/// `before` is the first one of the block before.
///
/// Six numbers each: zeros before, value, code, bits of the code, plain bits, and their number.
#[wasm_bindgen(js_name = jpegSymbols)]
pub fn jpeg_symbols(levels: &[i16], before: i16, color: bool) -> Result<Vec<i32>, String> {
    let levels: &[i16; 64] = levels
        .try_into()
        .map_err(|_| "a block has 64 numbers".to_owned())?;
    let too_large = |v: &i16, limit| v.unsigned_abs() > limit;
    if too_large(&levels[0], 1024)
        || too_large(&before, 1024)
        || levels[1..].iter().any(|v| too_large(v, 1023))
    {
        return Err("the first number is at most 1024, and the others are at most 1023".to_owned());
    }
    let tables = usize::from(color);
    let mut out = Vec::new();
    let mut add = |symbol: Symbol, codes: &[(u16, u8); 256]| {
        let (code, length) = codes[usize::from(symbol.byte())];
        out.extend([i32::from(symbol.zeros), i32::from(symbol.value)]);
        out.extend([i32::from(code), i32::from(length)]);
        out.extend([i32::from(symbol.bits()), symbol.size() as i32]);
    };
    let change = Symbol {
        zeros: 0,
        value: levels[0] - before,
    };
    add(change, &AVERAGE_CODES[tables].codes());
    let codes = DETAIL_CODES[tables].codes();
    jpeg::run_lengths(levels, |symbol| add(symbol, &codes));
    Ok(out)
}

/// The place in the block of each step of the zigzag.
#[wasm_bindgen(js_name = jpegZigzag)]
pub fn jpeg_zigzag() -> Vec<u32> {
    ZIGZAG.iter().map(|&i| i as u32).collect()
}

/// Adds up the first patterns in zigzag order. `coefficients` are 64 numbers.
#[wasm_bindgen(js_name = jpegAddPatterns)]
pub fn jpeg_add_patterns(coefficients: &[f32], count: u32) -> Result<Vec<f32>, String> {
    if coefficients.len() != 64 {
        return Err("a block has 64 numbers".to_owned());
    }
    let mut some = [0.0; 64];
    for &i in ZIGZAG.iter().take(count as usize) {
        some[i] = coefficients[i];
    }
    Ok(jpeg::inverse_dct(&some).to_vec())
}

/// Makes the brightness and the colors smaller by whole factors, and then large again.
#[wasm_bindgen(js_name = shrinkChannels)]
pub fn shrink_channels(
    rgb: &[u8],
    width: u32,
    brightness: u32,
    colors: u32,
) -> Result<Vec<u8>, String> {
    let (width, _) = check(rgb.len(), width, 3)?;
    if brightness == 0 || colors == 0 {
        return Err("a channel cannot shrink by the factor 0".to_owned());
    }
    let pixels: Vec<_> = rgb
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&p| jpeg::to_ycbcr(p))
        .collect();
    let factors = [brightness, colors, colors].map(|f| f as usize);
    let small = [0, 1, 2].map(|channel| {
        let plane: Vec<_> = pixels.iter().map(|p| p[channel]).collect();
        jpeg::shrink(&plane, width, factors[channel])
    });
    let large = |i: usize| {
        let (x, y) = (i % width, i / width);
        let value =
            |c: usize| small[c][y / factors[c] * width.div_ceil(factors[c]) + x / factors[c]];
        jpeg::to_rgb([value(0), value(1), value(2)])
    };
    Ok((0..pixels.len()).flat_map(large).collect())
}

/// The square of weights of a filter: `box`, `gauss`, `sobel-x` or `sobel-y`.
#[wasm_bindgen(js_name = kernelWeights)]
pub fn kernel_weights(name: &str, radius: u32) -> Result<Vec<f32>, String> {
    if !(1..=8).contains(&radius) {
        return Err(format!("the radius must be from 1 to 8, got {radius}"));
    }
    Ok(match name {
        "box" => filters::square_kernel(&filters::box_line(radius as usize)),
        // The bell ends after 3 sigma.
        "gauss" => filters::square_kernel(&filters::gaussian_line(radius as f32 / 3.0)),
        "sobel-x" => filters::SOBEL[0].to_vec(),
        "sobel-y" => filters::SOBEL[1].to_vec(),
        _ => return Err(format!("unknown filter {name}")),
    })
}

/// Filters a gray image with one of the kernels of `kernelWeights`, or with `median`.
#[wasm_bindgen(js_name = filterGray)]
pub fn filter_gray(image: &[f32], width: u32, name: &str, radius: u32) -> Result<Vec<f32>, String> {
    let (width, _) = check(image.len(), width, 1)?;
    if name == "median" && radius <= 8 {
        return Ok(filters::median(image, width, radius as usize));
    }
    Ok(filters::filter(
        image,
        width,
        &kernel_weights(name, radius)?,
    ))
}

/// All steps of the edge detector of Canny, each as large as the image: the blurred image, the
/// change to the right, the change down, the strength, the strength on thin lines, and the decision
/// (0 for nothing, 1 for weak, 2 for weak but linked, 3 for strong).
#[wasm_bindgen(js_name = cannySteps)]
pub fn canny_steps(
    image: &[f32],
    width: u32,
    sigma: f32,
    low: f32,
    high: f32,
) -> Result<Vec<f32>, String> {
    let (width, _) = check(image.len(), width, 1)?;
    if !(0.0..=20.0).contains(&sigma) {
        return Err(format!("the blur must be from 0 to 20 pixels, got {sigma}"));
    }
    let smooth = filters::filter_twice(image, width, &filters::gaussian_line(sigma));
    let gradient = Gradient::new(&smooth, width);
    let strength = gradient.strength();
    let thin = thin_lines(&gradient, &strength, width);
    let edges = link_edges(&thin, width, low, high);
    let mut out = smooth;
    out.extend(gradient.right);
    out.extend(gradient.down);
    out.extend(strength);
    out.extend(thin);
    out.extend(edges.iter().map(|edge| match edge {
        Edge::None => 0.0,
        Edge::Weak => 1.0,
        Edge::Linked => 2.0,
        Edge::Strong => 3.0,
    }));
    Ok(out)
}
