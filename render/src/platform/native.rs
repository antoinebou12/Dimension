//! Native platform: winit.

use crate::demo::{auto_select_first_entity, build_demo_scene, press_key, KEYS};
use crate::engine::Engine;
use crate::error::RenderError;
use crate::pick_entity;
use crate::places::PLACES;
use crate::platform::input_constants::{ORBIT_SENSITIVITY, PAN_SENSITIVITY, ZOOM_SENSITIVITY};
use crate::platform::{FrameClock, RunDemo};
use mathlib::executor::block_on;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::ElementState;
use winit::event::Modifiers;
use winit::event::MouseButton;
use winit::event::MouseScrollDelta;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::event_loop::EventLoop;
use winit::keyboard::{Key, ModifiersKeyState};
use winit::window::Window;

fn control_held(mods: &Modifiers) -> bool {
    mods.lcontrol_state() == ModifiersKeyState::Pressed
        || mods.rcontrol_state() == ModifiersKeyState::Pressed
}

fn shift_held(mods: &Modifiers) -> bool {
    mods.lshift_state() == ModifiersKeyState::Pressed
        || mods.rshift_state() == ModifiersKeyState::Pressed
}

/// Movement threshold in pixels below which press->release is treated as a click (pick without Shift).
const PICK_CLICK_THRESHOLD_PX: f64 = 4.0;

#[derive(Default)]
struct RenderApp {
    window: Option<Arc<Window>>,
    engine: Option<Engine>,
    orbit_pressing: bool,
    /// Previous cursor position for orbit delta.
    last_cursor: Option<(f64, f64)>,
    /// Current cursor position (for picking on click).
    cursor_position: Option<(f64, f64)>,
    /// Cursor position at mouse down (for click-vs-drag: pick on click without Shift).
    mouse_down_pos: Option<(f64, f64)>,
    /// Current keyboard modifiers (for Ctrl = camera-only mode).
    modifiers: Modifiers,
    close_requested: bool,
    clock: FrameClock,
    /// Initial scene preset (used in resumed).
    demo: RunDemo,
}

impl ApplicationHandler for RenderApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("render")
            .with_inner_size(winit::dpi::PhysicalSize::new(800, 600));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let mut engine = block_on(Engine::new(Arc::clone(&window))).expect("init engine");
        let _ = engine.set_place(PLACES[0]);
        let _ = build_demo_scene(&mut engine, self.demo);
        auto_select_first_entity(&mut engine);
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
                self.clock.next(window, "render");
                engine.set_gizmo_hidden(control_held(&self.modifiers));
                if let Err(e) = engine.render_frame() {
                    if matches!(e, RenderError::SurfaceLost) {
                        let size = window.inner_size();
                        engine.resize(size.width, size.height);
                    }
                }
                window.request_redraw();
            }
            WindowEvent::Resized(size) => {
                engine.resize(size.width, size.height);
                window.request_redraw();
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                if state == ElementState::Pressed {
                    self.mouse_down_pos = self.cursor_position;
                } else {
                    let is_click = self.mouse_down_pos.zip(self.cursor_position).is_some_and(
                        |((dx, dy), (x, y))| {
                            let dist_sq = (x - dx).powi(2) + (y - dy).powi(2);
                            dist_sq <= PICK_CLICK_THRESHOLD_PX * PICK_CLICK_THRESHOLD_PX
                        },
                    );
                    let should_pick =
                        !control_held(&self.modifiers) && (shift_held(&self.modifiers) || is_click);
                    if should_pick {
                        if let Some((x, y)) = self.cursor_position {
                            if let Some(id) =
                                pick_entity(engine.world(), engine.camera(), x as f32, y as f32)
                            {
                                engine.set_selected_entity(Some(id));
                            }
                        }
                    }
                    self.mouse_down_pos = None;
                }
                self.orbit_pressing = state == ElementState::Pressed;
                if state == ElementState::Pressed {
                    self.last_cursor = None;
                }
                window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let (ElementState::Pressed, Key::Character(key)) =
                    (event.state, event.logical_key.as_ref())
                {
                    press_key(engine, &key.to_lowercase());
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.orbit_pressing = false;
                self.last_cursor = None;
                window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x, position.y);
                self.cursor_position = Some((x, y));
                if self.orbit_pressing && !shift_held(&self.modifiers) {
                    if let Some((lx, ly)) = self.last_cursor {
                        if control_held(&self.modifiers) {
                            let dx = (x - lx) as f32 * PAN_SENSITIVITY;
                            let dy = (y - ly) as f32 * PAN_SENSITIVITY;
                            engine.pan(dx, dy);
                        } else {
                            let dyaw = (x - lx) as f32 * ORBIT_SENSITIVITY;
                            let dpitch = (ly - y) as f32 * ORBIT_SENSITIVITY;
                            engine.orbit(dyaw, dpitch);
                        }
                    }
                    self.last_cursor = Some((x, y));
                } else if self.orbit_pressing {
                    self.last_cursor = Some((x, y));
                }
                window.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers;
                window.request_redraw();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, dy) => dy * 0.5,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 * ZOOM_SENSITIVITY,
                };
                engine.zoom(-scroll);
                window.request_redraw();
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

/// Run on native (winit). Called via [`crate::run_demo`] when using default scene.
#[allow(dead_code)]
pub fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    run_with_demo(RunDemo::Default)
}

/// Run with initial scene preset (curves vs default).
pub fn run_with_demo(demo: RunDemo) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    println!("Keys: {KEYS}");
    let event_loop = EventLoop::new()?;
    let mut app = RenderApp {
        demo,
        ..Default::default()
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}
