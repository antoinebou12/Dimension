//! Morton codes: the order of cells along a curve.

use algorithms::structures::morton;
use wasm_bindgen::prelude::*;

/// Position of a cell along a curve through a square of 2ᵇⁱᵗˢ × 2ᵇⁱᵗˢ cells.
fn position(curve: &str, x: u32, y: u32, bits: u32) -> Result<u32, String> {
    Ok(match curve {
        "rows" => (y << bits) | x,
        "morton" => morton::encode_2d(x, y) as u32,
        "hilbert" => morton::hilbert_encode(x, y, bits) as u32,
        _ => return Err(format!("unknown curve {curve}")),
    })
}

fn check(bits: u32) -> Result<u32, String> {
    if (1..=8).contains(&bits) {
        Ok(1 << bits)
    } else {
        Err(format!("bits must be from 1 to 8, got {bits}"))
    }
}

/// The cells of a square in the order of a curve: `rows`, `morton` or `hilbert`. Two numbers each.
#[wasm_bindgen(js_name = curveCells)]
pub fn curve_cells(curve: &str, bits: u32) -> Result<Vec<u32>, String> {
    let side = check(bits)?;
    let mut cells = vec![0; 2 * (side * side) as usize];
    for y in 0..side {
        for x in 0..side {
            let at = 2 * position(curve, x, y, bits)? as usize;
            cells[at..at + 2].copy_from_slice(&[x, y]);
        }
    }
    Ok(cells)
}

/// Stretches of a curve that cover a rectangle, as first and last position. Both corners belong to
/// the rectangle.
#[wasm_bindgen(js_name = curveRanges)]
pub fn curve_ranges(
    curve: &str,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    bits: u32,
) -> Result<Vec<u32>, String> {
    let side = check(bits)?;
    if x0 > x1 || y0 > y1 || x1 >= side || y1 >= side {
        return Err(format!("no rectangle from ({x0}, {y0}) to ({x1}, {y1})"));
    }
    if curve == "morton" {
        let ranges = morton::covering_ranges((x0, y0), (x1, y1));
        let ends = |r: &std::ops::RangeInclusive<u64>| [*r.start() as u32, *r.end() as u32];
        return Ok(ranges.iter().flat_map(ends).collect());
    }
    let mut positions = Vec::with_capacity(((x1 - x0 + 1) * (y1 - y0 + 1)) as usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            positions.push(position(curve, x, y, bits)?);
        }
    }
    positions.sort_unstable();
    let stretches = positions.chunk_by(|a, b| a + 1 == *b);
    Ok(stretches.flat_map(|s| [s[0], s[s.len() - 1]]).collect())
}
