//! Native platform: winit, geometry scene, orbit + zoom.

use crate::scene::{build_geometry_scene, set_stage};
use render::backend::Projection;
use render::places::PLACES;
use render::{block_on, Engine, FrameClock};
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::ElementState;
use winit::event::MouseButton;
use winit::event::MouseScrollDelta;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::event_loop::EventLoop;
use winit::window::Window;

const ORBIT_SENSITIVITY: f32 = 0.005;
const ZOOM_SENSITIVITY: f32 = 0.001;

#[derive(Default)]
struct GeometryApp {
    window: Option<Arc<Window>>,
    engine: Option<Engine>,
    orbit_pressing: bool,
    last_cursor: Option<(f64, f64)>,
    close_requested: bool,
    clock: FrameClock,
}

impl ApplicationHandler for GeometryApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("geometry-demo")
            .with_inner_size(winit::dpi::PhysicalSize::new(800, 600));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let mut engine = block_on(Engine::new(Arc::clone(&window))).expect("init engine");
        engine.camera_mut().projection = Projection::Perspective {
            fov_y_rad: std::f32::consts::FRAC_PI_4,
        };
        set_stage(&mut engine);
        let _ = engine.set_place(PLACES[0]);
        build_geometry_scene(engine.world_mut());
        self.window = Some(window);
        self.engine = Some(engine);
        self.window.as_ref().unwrap().request_redraw();
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let (window, engine) = match (self.window.as_ref(), self.engine.as_mut()) {
            (Some(w), Some(e)) => (w, e),
            _ => return,
        };
        match event {
            WindowEvent::CloseRequested => self.close_requested = true,
            WindowEvent::RedrawRequested => {
                self.clock.next(window, "Three shapes");
                let _ = engine.render_frame();
                window.request_redraw();
            }
            WindowEvent::Resized(size) => {
                engine.resize(size.width, size.height);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if pressed && event.logical_key.to_text() == Some("p") {
                    engine.next_place();
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.orbit_pressing = state == ElementState::Pressed;
                self.last_cursor = None;
            }
            WindowEvent::CursorLeft { .. } => {
                self.orbit_pressing = false;
                self.last_cursor = None;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x, position.y);
                if self.orbit_pressing {
                    if let Some((lx, ly)) = self.last_cursor {
                        let dyaw = (x - lx) as f32 * ORBIT_SENSITIVITY;
                        let dpitch = (ly - y) as f32 * ORBIT_SENSITIVITY;
                        engine.orbit(dyaw, dpitch);
                    }
                    self.last_cursor = Some((x, y));
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, dy) => dy * 0.5,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 * ZOOM_SENSITIVITY,
                };
                engine.zoom(-scroll);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(ref window) = self.window {
            window.request_redraw();
        }
        if self.close_requested {
            event_loop.exit();
        }
    }
}

/// Run on native (winit).
pub fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    println!("Keys: P next place");
    let event_loop = EventLoop::new()?;
    let mut app = GeometryApp::default();
    event_loop.run_app(&mut app)?;
    Ok(())
}
