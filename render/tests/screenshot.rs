//! Screenshot integration test: render a frame and capture pixels.

#![cfg(not(target_arch = "wasm32"))]

#[cfg(target_os = "windows")]
use winit::platform::windows::EventLoopBuilderExtWindows;
#[cfg(target_os = "linux")]
use winit::platform::x11::EventLoopBuilderExtX11;

use render::{Engine, Primitive, Primitive3D};
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::Window;
use winit::window::WindowId;

const SIZE: usize = 64;

/// Color of a pixel, with (0, 0) at the lower left.
fn pixel(pixels: &[u8], x: usize, y: usize) -> [i32; 3] {
    std::array::from_fn(|c| i32::from(pixels[3 * (y * SIZE + x) + c]))
}

/// A ball fills the middle of the picture and gets its light from the upper right.
fn check_ball(pixels: &[u8]) -> Result<(), String> {
    if pixels.len() != 3 * SIZE * SIZE {
        return Err(format!(
            "{} bytes instead of {}",
            pixels.len(),
            3 * SIZE * SIZE
        ));
    }
    let corner = pixel(pixels, 1, 1);
    let [low, middle, high] = [25, SIZE / 2, 39].map(|i| pixel(pixels, i, i));
    let brightness = |c: [i32; 3]| c.iter().sum::<i32>();
    if brightness(high) <= brightness(low) + 15 {
        return Err(format!("not lit from the upper right: {low:?}, {high:?}"));
    }
    // More green than anything else, and different from the background.
    if middle[1] <= middle[0] + 30 || middle[1] <= middle[2] + 30 || middle == corner {
        return Err(format!("wrong color: {middle:?} in front of {corner:?}"));
    }
    // 0.2 becomes 0.2^(1/2.2) = 0.48 on the screen. Converted twice, it would be 0.72.
    let ratio = f64::from(middle[0]) / f64::from(middle[1]);
    if !(0.42..0.56).contains(&ratio) {
        return Err(format!("wrong conversion for the screen: {middle:?}"));
    }
    Ok(())
}

struct ScreenshotTestApp {
    result: Option<Result<(), String>>,
}

impl ApplicationHandler for ScreenshotTestApp {
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.result.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("screenshot-test")
            .with_inner_size(winit::dpi::PhysicalSize::new(SIZE as u32, SIZE as u32))
            .with_visible(false);
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.result = Some(Err(format!("create window: {e}")));
                event_loop.exit();
                return;
            }
        };
        let engine = match pollster::block_on(Engine::new(Arc::clone(&window))) {
            Ok(e) => e,
            Err(e) => {
                self.result = Some(Err(format!("engine init: {e}")));
                event_loop.exit();
                return;
            }
        };
        let mut engine = engine;
        let root = engine.world().root_entity();
        let e = engine.world_mut().spawn(root);
        engine
            .world_mut()
            .set_primitive(e, Primitive::ThreeD(Primitive3D::Sphere));
        engine.world_mut().set_color(e, [0.2, 1.0, 0.2, 1.0]);
        if engine.render_frame().is_err() {
            self.result = Some(Err("render_frame failed".into()));
            event_loop.exit();
            return;
        }
        let mut pixels = Vec::new();
        engine.snap(&mut pixels);
        self.result = Some(check_ball(&pixels));
        event_loop.exit();
    }
}

/// Requires a display (DISPLAY or WAYLAND_DISPLAY). Run with `cargo test --test screenshot -- --ignored`.
#[test]
#[ignore = "requires display (DISPLAY or WAYLAND_DISPLAY); run with --ignored when display available"]
fn screenshot_snap_after_render() {
    let event_loop = EventLoop::builder()
        .with_any_thread(true)
        .build()
        .expect("event loop");
    let mut app = ScreenshotTestApp { result: None };
    let _ = event_loop.run_app(&mut app);
    match app.result {
        Some(Ok(())) => {}
        Some(Err(e)) => panic!("screenshot test failed: {e}"),
        None => panic!("screenshot test did not run (resumed not called)"),
    }
}
