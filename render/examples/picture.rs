//! Draws a scene of the demos into a file, without a window.
//!
//! `cargo run -p render --example picture -- shapes venice picture.png`. The scenes are `solids`,
//! `shapes`, `curves` and `boxes`. The places are `hills`, `venice` and `studio`.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use render::{block_on, build_demo_scene, Engine, RunDemo};

    let mut arguments = std::env::args().skip(1);
    let scene = match arguments.next().as_deref() {
        Some("shapes") => RunDemo::AllShapes,
        Some("curves") => RunDemo::Curves,
        Some("boxes") => RunDemo::Aabb2d,
        _ => RunDemo::Default,
    };
    let place = arguments.next().unwrap_or_else(|| "hills".to_owned());
    let file = arguments.next().unwrap_or_else(|| "picture.png".to_owned());

    let mut engine = block_on(Engine::headless(1280, 720))?;
    engine.set_place(&place)?;
    let _ = build_demo_scene(&mut engine, scene);
    engine.render_frame()?;
    std::fs::write(file, engine.snap_image()?.to_png())?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {}
