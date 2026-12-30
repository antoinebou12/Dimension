//! Radiance picture files: three bytes for a color and one for their common exponent.
//!
//! G. Ward, *Real Pixels*, 1991, and the reference manual of Radiance.

use super::{Sky, SkyError};

/// More pixels than any real sky has, so that a broken header cannot ask for all memory.
const LARGEST: usize = 1 << 27;

/// The next line of the header, without its end.
fn line<'a>(rest: &mut &'a [u8]) -> Result<&'a str, SkyError> {
    let bytes = *rest;
    let end = bytes
        .iter()
        .position(|b| *b == b'\n')
        .ok_or(SkyError::Cut)?;
    *rest = &bytes[end + 1..];
    let text = std::str::from_utf8(&bytes[..end]).map_err(|_| SkyError::NotRadiance)?;
    Ok(text.trim_end_matches('\r'))
}

fn take<'a>(rest: &mut &'a [u8], count: usize) -> Result<&'a [u8], SkyError> {
    let bytes = *rest;
    let (taken, left) = bytes.split_at_checked(count).ok_or(SkyError::Cut)?;
    *rest = left;
    Ok(taken)
}

/// Direction and length of one axis, for example `-Y 512`.
fn axis<'a>(words: &mut impl Iterator<Item = &'a str>) -> Option<(&'a str, usize)> {
    Some((words.next()?, words.next()?.parse().ok()?))
}

/// One row of colors with exponents.
fn row(rest: &mut &[u8], width: usize, index: usize) -> Result<Vec<[u8; 4]>, SkyError> {
    let split = (8..0x8000).contains(&width);
    if split
        && matches!(**rest, [2, 2, high, low, ..] if usize::from(high) << 8 | usize::from(low) == width)
    {
        take(rest, 4)?;
        // Each of the four channels has its own runs.
        let mut colors = vec![[0; 4]; width];
        for channel in 0..4 {
            let mut x = 0;
            while x < width {
                let count = usize::from(take(rest, 1)?[0]);
                let same = count > 128;
                let count = if same { count - 128 } else { count };
                if count == 0 || x + count > width {
                    return Err(SkyError::BadRow(index));
                }
                let values = take(rest, if same { 1 } else { count })?;
                for (i, color) in colors[x..x + count].iter_mut().enumerate() {
                    color[channel] = values[if same { 0 } else { i }];
                }
                x += count;
            }
        }
        return Ok(colors);
    }
    // Flat, or with the old kind of runs, where 1, 1, 1, n repeats the color before.
    let mut colors: Vec<[u8; 4]> = Vec::with_capacity(width);
    let mut shift = 0;
    while colors.len() < width {
        let color = take(rest, 4)?;
        if let [1, 1, 1, count] = *color {
            let last = *colors.last().ok_or(SkyError::BadRow(index))?;
            let count = usize::from(count) << shift;
            if shift > 16 || colors.len() + count > width {
                return Err(SkyError::BadRow(index));
            }
            colors.extend(std::iter::repeat_n(last, count));
            shift += 8;
        } else {
            colors.push([color[0], color[1], color[2], color[3]]);
            shift = 0;
        }
    }
    Ok(colors)
}

pub(super) fn read(bytes: &[u8]) -> Result<Sky, SkyError> {
    if !(bytes.starts_with(b"#?RADIANCE") || bytes.starts_with(b"#?RGBE")) {
        return Err(SkyError::NotRadiance);
    }
    let mut rest = bytes;
    let mut exposure = 1.0_f32;
    loop {
        let text = line(&mut rest)?;
        if text.is_empty() {
            break;
        }
        if let Some(format) = text.strip_prefix("FORMAT=") {
            if format.trim() != "32-bit_rle_rgbe" {
                return Err(SkyError::Unsupported(format!("the format {format}")));
            }
        } else if let Some(value) = text.strip_prefix("EXPOSURE=") {
            exposure *= value.trim().parse::<f32>().unwrap_or(0.0);
        }
    }
    if !(exposure.is_normal() && exposure > 0.0) {
        return Err(SkyError::Unsupported("a wrong exposure".into()));
    }
    let size = line(&mut rest)?;
    let mut words = size.split_ascii_whitespace();
    let wrong = || SkyError::Unsupported(format!("the size “{size}”"));
    let (vertical, height) = axis(&mut words).ok_or_else(wrong)?;
    let (horizontal, width) = axis(&mut words).ok_or_else(wrong)?;
    if !matches!(vertical, "-Y" | "+Y") || !matches!(horizontal, "-X" | "+X") {
        return Err(wrong());
    }
    let count = width.checked_mul(height).ok_or(SkyError::Size)?;
    if count == 0 || count > LARGEST {
        return Err(SkyError::Size);
    }
    let mut rows = Vec::new();
    for index in 0..height {
        let mut colors = row(&mut rest, width, index)?;
        if horizontal == "-X" {
            colors.reverse();
        }
        rows.push(colors);
    }
    if vertical == "+Y" {
        rows.reverse();
    }
    let light = |[r, g, b, e]: [u8; 4]| {
        let scale = if e == 0 {
            0.0
        } else {
            (f32::from(e) - 136.0).exp2() / exposure
        };
        [r, g, b].map(|v| f32::from(v) * scale)
    };
    Sky::new(
        width,
        height,
        rows.into_iter().flatten().flat_map(light).collect(),
    )
}

/// The largest part gets a value from 128 to 255, and the exponent makes up for it.
fn pack([r, g, b]: [f32; 3]) -> [u8; 4] {
    let peak = r.max(g).max(b);
    if peak < 1e-32 {
        return [0; 4];
    }
    let mut exponent = peak.log2().floor() as i32 + 1;
    // The logarithm can round to the wrong side, and the largest part can round up to 256.
    while (peak * (8.0 - exponent as f32).exp2()).round() > 255.0 {
        exponent += 1;
    }
    if exponent > 127 {
        return [255; 4];
    }
    let scale = (8.0 - exponent as f32).exp2();
    let part = |v: f32| (v * scale).round() as u8;
    [part(r), part(g), part(b), (exponent + 128) as u8]
}

/// Runs of at least four equal bytes become two bytes.
fn runs(values: &[u8], out: &mut Vec<u8>) {
    let same_from = |start: usize| {
        let rest = &values[start..];
        rest.iter().take(127).take_while(|v| **v == rest[0]).count()
    };
    let mut at = 0;
    while at < values.len() {
        let mut run = at;
        let mut length = same_from(run);
        while length < 4 && run + length < values.len() {
            run += length;
            length = same_from(run);
        }
        if length < 4 {
            (run, length) = (values.len(), 0);
        }
        for piece in values[at..run].chunks(128) {
            out.push(piece.len() as u8);
            out.extend_from_slice(piece);
        }
        if length > 0 {
            out.extend([128 + length as u8, values[run]]);
        }
        at = run + length;
    }
}

pub(super) fn write(sky: &Sky) -> Vec<u8> {
    let header = format!(
        "#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {} +X {}\n",
        sky.height, sky.width
    );
    let mut out = header.into_bytes();
    for row in sky.rgb.chunks_exact(3 * sky.width) {
        let colors: Vec<[u8; 4]> = row.as_chunks().0.iter().map(|c| pack(*c)).collect();
        if !(8..0x8000).contains(&sky.width) {
            out.extend(colors.into_iter().flatten());
            continue;
        }
        out.extend([2, 2, (sky.width >> 8) as u8, sky.width as u8]);
        for channel in 0..4 {
            let values: Vec<u8> = colors.iter().map(|c| c[channel]).collect();
            runs(&values, &mut out);
        }
    }
    out
}
