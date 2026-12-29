//! Bindings of `algorithms::rendering::edge_shader` for the real-time 3D edge-filter shader demo.

use algorithms::rendering::edge_shader::{
    EdgeChannel, EdgeObject, EdgeOperator, EdgeShaderParams, ShaderView, render_edge_shader,
};
use wasm_bindgen::prelude::*;

fn parse_object(name: &str) -> EdgeObject {
    match name {
        "cube" => EdgeObject::Cube,
        "bumpy" | "bumpy-sphere" => EdgeObject::BumpySphere,
        "icosphere" => EdgeObject::Icosphere,
        _ => EdgeObject::Torus,
    }
}

fn parse_operator(name: &str) -> EdgeOperator {
    match name {
        "roberts" | "roberts-cross" => EdgeOperator::RobertsCross,
        _ => EdgeOperator::Sobel,
    }
}

fn parse_channel(name: &str) -> EdgeChannel {
    match name {
        "depth" => EdgeChannel::DepthOnly,
        "normal" => EdgeChannel::NormalOnly,
        _ => EdgeChannel::DepthAndNormal,
    }
}

fn parse_view(name: &str) -> ShaderView {
    match name {
        "edges" => ShaderView::EdgesOnly,
        "normals" => ShaderView::Normals,
        "depth" => ShaderView::Depth,
        "albedo" => ShaderView::Albedo,
        _ => ShaderView::Composite,
    }
}

/// Interactive software G-buffer + Sobel/Roberts-Cross edge-filter shader.
#[wasm_bindgen]
pub struct EdgeShaderLab {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

#[wasm_bindgen]
impl EdgeShaderLab {
    /// Creates a new edge-filter shader target of size `width x height`.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let width = (width as usize).clamp(64, 360);
        let height = (height as usize).clamp(64, 270);
        Self {
            width,
            height,
            rgba: vec![0; width * height * 4],
        }
    }

    /// Renders one frame and returns JSON edge statistics.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        object: &str,
        yaw: f64,
        pitch: f64,
        operator: &str,
        channel: &str,
        view: &str,
        depth_sens: f32,
        normal_sens: f32,
        toon_bands: u8,
        ign_dither: bool,
    ) -> String {
        let frame = render_edge_shader(
            self.width,
            self.height,
            EdgeShaderParams {
                object: parse_object(object),
                yaw,
                pitch,
                operator: parse_operator(operator),
                channel: parse_channel(channel),
                view: parse_view(view),
                depth_sens,
                normal_sens,
                toon_bands,
                ign_dither,
            },
        );
        self.rgba = frame.rgba;
        format!(
            "{{\"edge_pixels\":{},\"depth_edges\":{},\"normal_edges\":{},\"triangles\":{}}}",
            frame.edge_pixels, frame.depth_edges, frame.normal_edges, frame.triangles
        )
    }

    /// Final RGBA8 output pixels.
    #[must_use]
    pub fn pixels(&self) -> Vec<u8> {
        self.rgba.clone()
    }
}
