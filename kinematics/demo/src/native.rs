//! Native platform: winit, kinematics scene, orbit + IK target from right-drag, and keys.

use crate::scene::{
    apply_kinematics_action, build_kinematics_scene, camera_view_forward, screen_to_plane_at_point,
    set_stage, solver_display_name, step_ik, sync_armature_to_world, update_auto_random_target,
    ArmPreset, ChainIndex, IkSolverType, KinematicsAction, KinematicsScene,
};
use render::backend::Projection;
use render::input_constants::PAN_SENSITIVITY;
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

const ORBIT_SENSITIVITY: f32 = 0.005;
const ZOOM_SENSITIVITY: f32 = 0.001;
const DEPTH_SCROLL_SENSITIVITY: f32 = 0.05;

fn control_held(mods: &Modifiers) -> bool {
    mods.lcontrol_state() == ModifiersKeyState::Pressed
        || mods.rcontrol_state() == ModifiersKeyState::Pressed
}

#[derive(Default)]
struct KinematicsApp {
    window: Option<Arc<Window>>,
    engine: Option<Engine>,
    scene: Option<KinematicsScene>,
    orbit_pressing: bool,
    ik_target_pressing: bool,
    last_cursor: Option<(f64, f64)>,
    modifiers: Modifiers,
    close_requested: bool,
    clock: FrameClock,
}

/// What [`action`] understands.
const KEYS: &str = "1 left arm, 2 right arm, Tab the other one, S next solver, A next joints, \
E next joint that reaches, T move the targets, H target to the hand, C limits of the joints, \
M targets on their own, R start again";

/// What a key does to the arm that is chosen, see [`KEYS`].
fn action(scene: &KinematicsScene, key: &str) -> Option<KinematicsAction> {
    fn after<T: Copy + PartialEq>(all: &[T], now: T) -> T {
        let i = all.iter().position(|&item| item == now);
        all[i.map_or(0, |i| (i + 1) % all.len())]
    }
    let active = scene.active_chain;
    let (chain, other) = match active {
        ChainIndex::A => (&scene.chain_a, ChainIndex::B),
        ChainIndex::B => (&scene.chain_b, ChainIndex::A),
    };
    Some(match key {
        "1" => KinematicsAction::SetActiveChain(ChainIndex::A),
        "2" => KinematicsAction::SetActiveChain(ChainIndex::B),
        "tab" => KinematicsAction::SetActiveChain(other),
        "s" => {
            KinematicsAction::SetSolverType(active, after(&IkSolverType::ALL, chain.ik_solver_type))
        }
        "a" => KinematicsAction::SetArmPreset(active, after(&ArmPreset::ALL, chain.arm_preset)),
        "e" => {
            let last = chain.armature.tree().num_nodes() - 1;
            KinematicsAction::SetEndEffector(active, chain.end_effector_idx % last + 1)
        }
        "t" => KinematicsAction::RandomTargetBoth,
        "h" => KinematicsAction::SetTargetToEndEffector(active),
        "c" => KinematicsAction::ToggleShowJointCones,
        "m" => KinematicsAction::ToggleAutoRandomTarget,
        "r" => KinematicsAction::ResetScene,
        #[cfg(feature = "bvh")]
        "l" => KinematicsAction::LoadBvh(active),
        _ => return None,
    })
}

impl ApplicationHandler for KinematicsApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("kinematics-demo")
            .with_inner_size(winit::dpi::PhysicalSize::new(800, 600));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let mut engine = block_on(Engine::new(Arc::clone(&window))).expect("init engine");

        // Use perspective for 3D view and unproject
        engine.camera_mut().projection = Projection::Perspective {
            fov_y_rad: std::f32::consts::FRAC_PI_4,
        };

        set_stage(&mut engine);
        let _ = engine.set_place(PLACES[0]);
        let scene = build_kinematics_scene(engine.world_mut());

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
                let [left, right] =
                    [&scene.chain_a, &scene.chain_b].map(|c| solver_display_name(c.ik_solver_type));
                let title = format!("Robot arms: {left} and {right}");
                let dt_secs = self.clock.next(window, &title).min(0.1);
                update_auto_random_target(scene, dt_secs);
                sync_armature_to_world(scene, engine.world_mut());
                step_ik(scene, engine.world_mut());
                let _ = engine.render_frame();
                window.request_redraw();
            }
            WindowEvent::Resized(size) => {
                engine.resize(size.width, size.height);
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.orbit_pressing = state == ElementState::Pressed;
                self.last_cursor = None;
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } => {
                self.ik_target_pressing = state == ElementState::Pressed;
                self.last_cursor = None;
            }
            WindowEvent::CursorLeft { .. } => {
                self.orbit_pressing = false;
                self.ik_target_pressing = false;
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
                } else if self.ik_target_pressing {
                    let target = match scene.active_chain {
                        ChainIndex::A => scene.chain_a.ik_target,
                        ChainIndex::B => scene.chain_b.ik_target,
                    };
                    if let Some(pos) =
                        screen_to_plane_at_point(engine.camera(), x as f32, y as f32, target)
                    {
                        scene.chain_a.ik_target = pos;
                        scene.chain_b.ik_target = pos;
                        step_ik(scene, engine.world_mut());
                    }
                    self.last_cursor = Some((x, y));
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers;
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed && !event.repeat => {
                let key = match event.logical_key.as_ref() {
                    Key::Character(key) => key.to_lowercase(),
                    Key::Named(NamedKey::Tab) => "tab".to_string(),
                    _ => return,
                };
                if key == "p" {
                    engine.next_place();
                } else if let Some(action) = action(scene, &key) {
                    apply_kinematics_action(scene, engine, action);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, dy) => dy * 0.5,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 * ZOOM_SENSITIVITY,
                };
                if self.ik_target_pressing {
                    let forward = camera_view_forward(engine.camera());
                    let step = scroll * DEPTH_SCROLL_SENSITIVITY;
                    for chain in [&mut scene.chain_a, &mut scene.chain_b] {
                        chain.ik_target[0] += forward[0] * step;
                        chain.ik_target[1] += forward[1] * step;
                        chain.ik_target[2] += forward[2] * step;
                    }
                    step_ik(scene, engine.world_mut());
                } else {
                    engine.zoom(-scroll);
                }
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
    println!("Keys: {KEYS}, P next place");
    let event_loop = EventLoop::new()?;
    let mut app = KinematicsApp::default();
    event_loop.run_app(&mut app)?;
    Ok(())
}
