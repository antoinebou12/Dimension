//! Shader validation tests: parse WGSL, validate, and verify entry points. No GPU required.
//!
//! Uses naga (wgpu's shader frontend; developed in [gfx-rs/wgpu]) to validate shaders in CI
//! without a GPU. Version-aligned with wgpu (naga 28 = wgpu 28).

#![cfg(not(target_arch = "wasm32"))]

const UI_WGSL: &str = include_str!("../shaders/ui.wgsl");

fn parse_and_validate(source: &str) -> Result<naga::Module, String> {
    let module = naga::front::wgsl::parse_str(source).map_err(|e| format!("parse: {e}"))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|e| format!("validate: {e}"))?;
    Ok(module)
}

#[test]
fn ui_shader_parses_and_has_entry_points() {
    let module = parse_and_validate(UI_WGSL).expect("ui shader should parse and validate");
    for name in ["vs_main", "fs_main"] {
        assert!(module.entry_points.iter().any(|entry| entry.name == name));
    }
}
