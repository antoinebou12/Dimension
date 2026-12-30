//! Native platform: winit.

use crate::aabb2d::update_aabb2d_demo;
use render::input_constants::{ORBIT_SENSITIVITY, ZOOM_SENSITIVITY};
use render::places::PLACES;
use render::{
    auto_select_first_entity, block_on, build_demo_scene, pick_entity, pick_gizmo_handle,
    press_key, Aabb2dIds, Engine, FrameClock, RenderError, RunDemo, GIZMO_DEFAULT_SIZE, KEYS,
};
use std::sync::Arc;
use std::time::Instant;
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
    last_cursor: Option<(f64, f64)>,
    cursor_position: Option<(f64, f64)>,
    /// Cursor position at mouse down (for click-vs-drag: pick on click without Shift).
    mouse_down_pos: Option<(f64, f64)>,
    modifiers: Modifiers,
    close_requested: bool,
    clock: FrameClock,
    demo: RunDemo,
    /// When demo is Aabb2d, entity IDs and start time for per-frame update.
    aabb2d_ids: Option<Aabb2dIds>,
    aabb2d_start: Option<Instant>,
}

impl ApplicationHandler for RenderApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("render-demo")
            .with_inner_size(winit::dpi::PhysicalSize::new(800, 600));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let mut engine = block_on(Engine::new(Arc::clone(&window))).expect("init engine");
        let _ = engine.set_place(PLACES[0]);
        let aabb2d_ids = build_demo_scene(&mut engine, self.demo);
        let aabb2d_start = if aabb2d_ids.is_some() {
            Some(Instant::now())
        } else {
            None
        };
        auto_select_first_entity(&mut engine);
        self.window = Some(window);
        self.engine = Some(engine);
        self.aabb2d_ids = aabb2d_ids;
        self.aabb2d_start = aabb2d_start;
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
                self.clock.next(window, "Scene editor");
                if let (Some(ref ids), Some(start)) = (&self.aabb2d_ids, self.aabb2d_start) {
                    let elapsed = start.elapsed().as_secs_f32();
                    update_aabb2d_demo(engine, ids, elapsed);
                }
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
                    let mut orbit = true;
                    if !engine.gizmo_hidden() {
                        if let Some((x, y)) = self.cursor_position {
                            if let Some(selected) = engine.selected_entity() {
                                if let Some(world_mat) =
                                    engine.world().entity_world_matrix(selected)
                                {
                                    if let Some(axis) = pick_gizmo_handle(
                                        engine.camera(),
                                        &world_mat,
                                        engine.gizmo_mode(),
                                        GIZMO_DEFAULT_SIZE,
                                        x as f32,
                                        y as f32,
                                    ) {
                                        if engine
                                            .gizmo_drag_start(selected, axis, x as f32, y as f32)
                                        {
                                            orbit = false;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    self.orbit_pressing = orbit;
                } else {
                    engine.gizmo_drag_end();
                    let is_click = self.mouse_down_pos.zip(self.cursor_position).is_some_and(
                        |((dx, dy), (x, y))| {
                            let dist_sq = (x - dx).powi(2) + (y - dy).powi(2);
                            dist_sq <= PICK_CLICK_THRESHOLD_PX * PICK_CLICK_THRESHOLD_PX
                        },
                    );
                    let should_pick = is_click || shift_held(&self.modifiers);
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
                if state != ElementState::Pressed {
                    self.orbit_pressing = false;
                }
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
                engine.gizmo_drag_end();
                window.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers;
                window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x, position.y);
                self.cursor_position = Some((x, y));
                if engine.is_gizmo_dragging() {
                    engine.gizmo_drag_move(x as f32, y as f32);
                } else if self.orbit_pressing {
                    if let Some((lx, ly)) = self.last_cursor {
                        let dyaw = (x - lx) as f32 * ORBIT_SENSITIVITY;
                        let dpitch = (ly - y) as f32 * ORBIT_SENSITIVITY;
                        engine.orbit(dyaw, dpitch);
                    }
                    self.last_cursor = Some((x, y));
                }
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

pub fn run(demo: RunDemo) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    println!("Keys: {KEYS}");
    let event_loop = EventLoop::new()?;
    let mut app = RenderApp {
        demo,
        ..Default::default()
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}
