//! WASM bindings for 2D radix-2 Cooley-Tukey FFT image filtering.

use algorithms::images::fft2d::filter_image_2d;
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Transforms a procedural image via 2D FFT, masks frequencies, and returns JSON arrays.
#[wasm_bindgen(js_name = fftImageJson)]
#[must_use]
pub fn fft_image_json(kind: &str, filter: &str, radius_px: f64, bandwidth_px: f64) -> String {
    let res = filter_image_2d(kind, 64, filter, radius_px, bandwidth_px);
    let mut out = String::with_capacity(64 * 64 * 24);
    let _ = write!(
        out,
        "{{\"size\":{},\"energy_pct\":{:.1},\"psnr_db\":{:.2},\"original\":[",
        res.size, res.energy_pct, res.psnr_db
    );
    let write_bytes = |out: &mut String, data: &[f64]| {
        for (i, &v) in data.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let _ = write!(out, "{b}");
        }
    };
    write_bytes(&mut out, &res.original);
    out.push_str("],\"spectrum\":[");
    write_bytes(&mut out, &res.spectrum);
    out.push_str("],\"mask\":[");
    write_bytes(&mut out, &res.mask);
    out.push_str("],\"reconstructed\":[");
    write_bytes(&mut out, &res.reconstructed);
    out.push_str("]}");
    out
}
