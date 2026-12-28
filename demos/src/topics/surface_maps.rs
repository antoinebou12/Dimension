//! Bindings of `algorithms::rendering::surface_maps` for the PBR maps and POM page.

use algorithms::rendering::surface_maps::{
    MaterialMaps, RenderMode, SurfacePreset, generate_maps, render_pom_view, trace_pom_ray,
};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

fn parse_preset(name: &str) -> Result<SurfacePreset, String> {
    match name {
        "cobblestone" => Ok(SurfacePreset::Cobblestone),
        "cracked-rock" => Ok(SurfacePreset::CrackedRock),
        "weathered-brick" => Ok(SurfacePreset::WeatheredBrick),
        "rugged-bark" => Ok(SurfacePreset::RuggedBark),
        _ => Err(format!("unknown surface preset: {name}")),
    }
}

fn parse_mode(name: &str) -> Result<RenderMode, String> {
    match name {
        "diffuse" => Ok(RenderMode::DiffuseOnly),
        "normal" => Ok(RenderMode::NormalMap),
        "pbr-fusion" => Ok(RenderMode::PbrFusion),
        "simple-parallax" => Ok(RenderMode::SimpleParallax),
        "pom" => Ok(RenderMode::Pom),
        "pom-shadow" => Ok(RenderMode::PomSelfShadow),
        _ => Err(format!("unknown render mode: {name}")),
    }
}

/// Generated set of tileable PBR maps (albedo, normal, roughness, height, AO, fusion ORM).
#[wasm_bindgen]
pub struct SurfaceMapSet {
    maps: MaterialMaps,
}

#[wasm_bindgen]
impl SurfaceMapSet {
    /// Generates a new tileable map set for `preset` at `size x size` texels.
    ///
    /// # Errors
    ///
    /// Returns an error if the preset name is unknown.
    #[wasm_bindgen(constructor)]
    pub fn new(preset: &str, size: u32, ruggedness: f32) -> Result<Self, String> {
        let maps = generate_maps(parse_preset(preset)?, size as usize, ruggedness);
        Ok(Self { maps })
    }

    /// Texture width and height in texels.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn size(&self) -> usize {
        self.maps.size
    }

    /// Flat RGBA view of the requested channel: `diffuse`, `normal`, `roughness`, `height`, `ao`, `fusion`.
    ///
    /// # Errors
    ///
    /// Returns an error if the channel name is unknown.
    #[wasm_bindgen(js_name = channelRgba)]
    pub fn channel_rgba(&self, channel: &str) -> Result<Vec<u8>, String> {
        let n = self.maps.size * self.maps.size;
        let mut rgba = Vec::with_capacity(n * 4);
        match channel {
            "diffuse" => {
                for px in self.maps.diffuse_rgb.as_chunks::<3>().0 {
                    rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
            "normal" => {
                for px in self.maps.normal_rgb.as_chunks::<3>().0 {
                    rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
            "fusion" => {
                for px in self.maps.fusion_orm_rgb.as_chunks::<3>().0 {
                    rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
            "roughness" => {
                for &v in &self.maps.roughness {
                    let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    rgba.extend_from_slice(&[b, b, b, 255]);
                }
            }
            "height" => {
                for &v in &self.maps.height {
                    let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    rgba.extend_from_slice(&[b, b, b, 255]);
                }
            }
            "ao" => {
                for &v in &self.maps.ao {
                    let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    rgba.extend_from_slice(&[b, b, b, 255]);
                }
            }
            _ => return Err(format!("unknown channel: {channel}")),
        }
        Ok(rgba)
    }

    /// Renders a flat 2-triangle slab with the requested parallax/shading mode.
    ///
    /// # Errors
    ///
    /// Returns an error if the render mode name is unknown.
    #[wasm_bindgen(js_name = renderView)]
    #[allow(clippy::too_many_arguments)]
    pub fn render_view(
        &self,
        width: u32,
        height: u32,
        yaw_deg: f64,
        pitch_deg: f64,
        light_az_deg: f64,
        light_el_deg: f64,
        depth_scale: f64,
        steps: u32,
        mode: &str,
    ) -> Result<Vec<u8>, String> {
        let w = width.clamp(32, 480) as usize;
        let h = height.clamp(32, 360) as usize;
        Ok(render_pom_view(
            &self.maps,
            w,
            h,
            yaw_deg,
            pitch_deg,
            light_az_deg,
            light_el_deg,
            depth_scale.clamp(0.0, 0.22),
            steps as usize,
            parse_mode(mode)?,
        ))
    }

    /// Traces a 1D POM raymarch across a middle scanline of this surface's height map (JSON).
    #[wasm_bindgen(js_name = traceScanlineJson)]
    #[must_use]
    pub fn trace_scanline_json(
        &self,
        row_frac: f64,
        u_start: f64,
        view_angle_deg: f64,
        depth_scale: f64,
        steps: u32,
    ) -> String {
        let size = self.maps.size;
        let row_idx = ((row_frac.clamp(0.0, 0.999) * size as f64) as usize).min(size - 1);
        let row = &self.maps.height[row_idx * size..(row_idx + 1) * size];
        let trace = trace_pom_ray(row, u_start, view_angle_deg, depth_scale, steps as usize);

        let mut out = String::with_capacity(1024);
        let _ = write!(
            out,
            "{{\"u_start\":{:.4},\"u_hit\":{:.4},\"h_hit\":{:.4},\"u_simple\":{:.4},\"err\":{:.4},\"profile\":[",
            u_start, trace.u_hit, trace.h_hit, trace.u_simple, trace.height_error
        );
        for (i, &h) in row.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{h:.3}");
        }
        out.push_str("],\"steps\":[");
        for (i, s) in trace.steps.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "[{:.4},{:.4},{:.4}]",
                s.u, s.ray_depth, s.surface_depth
            );
        }
        out.push_str("]}");
        out
    }
}
