//! Native platform: winit, physics scene, orbit + pan + zoom, and keys.

use crate::scene::{set_stage, Action, PhysicsScene};
use physics::{SoftSolverKind, SolverKind};
use render::backend::Projection;
use render::input_constants::{ORBIT_SENSITIVITY, PAN_SENSITIVITY, ZOOM_SENSITIVITY};
use render::places::PLACES;
use render::{block_on, Engine, FrameClock};
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::ElementState;
use winit::event::Modifiers;
use winit::event::MouseButton;
use winit::event::MouseScrollDelta;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::event_loop::EventLoop;
use winit::keyboard::{Key, ModifiersKeyState, NamedKey};
use winit::window::Window;

fn control_held(mods: &Modifiers) -> bool {
    mods.lcontrol_state() == ModifiersKeyState::Pressed
        || mods.rcontrol_state() == ModifiersKeyState::Pressed
}

#[derive(Default)]
struct PhysicsApp {
    window: Option<Arc<Window>>,
    engine: Option<Engine>,
    scene: Option<PhysicsScene>,
    orbit_pressing: bool,
    last_cursor: Option<(f64, f64)>,
    modifiers: Modifiers,
    close_requested: bool,
    clock: FrameClock,
}

impl ApplicationHandler for PhysicsApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("physics-demo — rigid bodies, jelly and water")
            .with_inner_size(winit::dpi::PhysicalSize::new(800, 600));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let mut engine = block_on(Engine::new(Arc::clone(&window))).expect("init engine");
        engine.camera_mut().projection = Projection::Perspective {
            fov_y_rad: std::f32::consts::FRAC_PI_4,
        };

        set_stage(&mut engine);
        let _ = engine.set_place(PLACES[0]);
        let scene = PhysicsScene::new(engine.world_mut());

        self.window = Some(window);
        self.engine = Some(engine);
        self.scene = Some(scene);
        self.window.as_ref().unwrap().request_redraw();
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let (window, engine, scene) = match (
            self.window.as_ref(),
            self.engine.as_mut(),
            self.scene.as_mut(),
        ) {
            (Some(w), Some(e), Some(s)) => (w, e, s),
            _ => return,
        };

        match event {
            WindowEvent::CloseRequested => self.close_requested = true,
            WindowEvent::RedrawRequested => {
                let seconds = self.clock.next(window, "Physics");
                scene.advance(seconds, engine.world_mut());
                let _ = engine.render_frame();
                window.request_redraw();
            }
            WindowEvent::Resized(size) => {
                engine.resize(size.width, size.height);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    let action = match &event.logical_key {
                        Key::Named(NamedKey::Escape) => {
                            self.close_requested = true;
                            None
                        }
                        Key::Character(c) => match c.to_lowercase().as_str() {
                            "s" => Some(Action::Sphere),
                            "p" => {
                                engine.next_place();
                                None
                            }
                            "b" => Some(Action::Box),
                            "c" => Some(Action::Capsule),
                            "j" => Some(Action::Jelly),
                            "w" => Some(Action::Water),
                            "r" => Some(Action::Reset),
                            "1" => Some(Action::Solver(SolverKind::SoftStep)),
                            "2" => Some(Action::Solver(SolverKind::Xpbd)),
                            "3" => Some(Action::Solver(SolverKind::Avbd)),
                            "4" => Some(Action::SoftSolver(SoftSolverKind::Vbd)),
                            "5" => Some(Action::SoftSolver(SoftSolverKind::Xpbd)),
                            "6" => Some(Action::SoftSolver(SoftSolverKind::Neural)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(action) = action {
                        let _ = scene.apply(action, engine.world_mut());
                    }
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
                }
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
    println!(
        "Keys: S ball, B box, C capsule, J jelly, W water, R start again, P next place, Esc quit. \
         Rigid bodies: 1 soft step, 2 XPBD, 3 AVBD. Soft bodies: 4 VBD, 5 XPBD, 6 NeDO."
    );
    let event_loop = EventLoop::new()?;
    let mut app = PhysicsApp::default();
    event_loop.run_app(&mut app)?;
    Ok(())
}
