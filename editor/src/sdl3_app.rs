//! Optional desktop SDL3 + wgpu runner sharing the same [`EditorSession`] as the WASM app.

use crate::presets::PRESET_NAMES;
use crate::scene::{NodeKind, hex_to_rgb};
use crate::session::EditorSession;
use mathlib::Quat4f;
use render::input_constants::{ORBIT_SENSITIVITY, PAN_SENSITIVITY, ZOOM_SENSITIVITY};
use render::{Engine, EntityId, Primitive, Primitive3D, Projection, Transform, block_on};
use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::Keycode;
use sdl3::video::WindowBuilder;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Runs the desktop SDL3 editor window.
///
/// Controls:
/// - Left drag: orbit camera (hold Ctrl to pan)
/// - Mouse wheel: zoom
/// - `Space`: play / pause physics
/// - `R`: reset simulation
/// - `S`: cycle solver (`soft-step`, `xpbd`, `avbd`)
/// - `1`-`5`: switch scene preset
/// - `Esc`: quit
///
/// # Errors
/// Returns an error if SDL3, window creation, or wgpu initialization fails.
pub fn run_sdl3_editor(
    initial_file: Option<&Path>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut session = EditorSession::new("friction-ramp");
    if let Some(path) = initial_file {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let text = fs::read_to_string(path)?;
        match ext.as_str() {
            "urdf" => {
                session.import_urdf(&text)?;
            }
            "usda" => {
                session.import_usda(&text)?;
            }
            "obj" => {
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Imported OBJ");
                session.import_obj(&text, name)?;
            }
            _ => {
                session.import_json(&text)?;
            }
        }
    }

    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let window = WindowBuilder::new(&video, "Dimension Editor (SDL3)", 1280, 760)
        .resizable()
        .build()
        .map_err(|e| format!("SDL3 window creation: {e}"))?;

    let mut engine = block_on(Engine::new_sdl3(window)).map_err(|e| format!("Engine init: {e}"))?;
    let camera = engine.camera_mut();
    camera.projection = Projection::Perspective {
        fov_y_rad: std::f32::consts::FRAC_PI_4,
    };
    camera.set_orbit(0.55, 0.38, 8.2, [0.0, 1.0, 0.0]);

    let mut entity_map = rebuild_render_world(&mut engine, &session);
    let mut event_pump = sdl.event_pump()?;
    let mut playing = true;
    let mut orbit_pressing = false;
    let mut last_cursor: Option<(f32, f32)> = None;
    let mut ctrl_held = false;
    let mut running = true;

    while running {
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. } => running = false,
                Event::KeyDown {
                    keycode: Some(code),
                    ..
                } => match code {
                    Keycode::Escape => running = false,
                    Keycode::Space => playing = !playing,
                    Keycode::R => {
                        session.reset();
                        entity_map = rebuild_render_world(&mut engine, &session);
                    }
                    Keycode::S => {
                        let next = match session.doc.sim.solver.as_str() {
                            "soft-step" => "xpbd",
                            "xpbd" => "avbd",
                            _ => "soft-step",
                        };
                        session.doc.sim.solver = next.to_string();
                        if let Ok(json) = serde_json::to_string(&session.doc.sim) {
                            let _ = session.update_sim_json(&json);
                        }
                    }
                    Keycode::_1 => switch_preset(&mut session, &mut engine, &mut entity_map, 0),
                    Keycode::_2 => switch_preset(&mut session, &mut engine, &mut entity_map, 1),
                    Keycode::_3 => switch_preset(&mut session, &mut engine, &mut entity_map, 2),
                    Keycode::_4 => switch_preset(&mut session, &mut engine, &mut entity_map, 3),
                    Keycode::_5 => switch_preset(&mut session, &mut engine, &mut entity_map, 4),
                    Keycode::LCtrl | Keycode::RCtrl => ctrl_held = true,
                    _ => {}
                },
                Event::KeyUp {
                    keycode: Some(Keycode::LCtrl | Keycode::RCtrl),
                    ..
                } => ctrl_held = false,
                Event::MouseButtonDown {
                    mouse_btn: sdl3::mouse::MouseButton::Left,
                    x,
                    y,
                    ..
                } => {
                    orbit_pressing = true;
                    last_cursor = Some((x, y));
                }
                Event::MouseButtonUp {
                    mouse_btn: sdl3::mouse::MouseButton::Left,
                    ..
                } => {
                    orbit_pressing = false;
                    last_cursor = None;
                }
                Event::MouseMotion { x, y, .. } => {
                    if orbit_pressing && let Some((lx, ly)) = last_cursor {
                        if ctrl_held {
                            engine.pan((x - lx) * PAN_SENSITIVITY, (y - ly) * PAN_SENSITIVITY);
                        } else {
                            engine
                                .orbit((x - lx) * ORBIT_SENSITIVITY, (ly - y) * ORBIT_SENSITIVITY);
                        }
                    }
                    last_cursor = Some((x, y));
                }
                Event::MouseWheel { y, .. } => {
                    engine.zoom(-y * ZOOM_SENSITIVITY);
                }
                Event::Window { win_event, .. } => {
                    if let WindowEvent::Resized(w, h) | WindowEvent::PixelSizeChanged(w, h) =
                        win_event
                    {
                        engine.resize(w.max(0) as u32, h.max(0) as u32);
                    }
                }
                _ => {}
            }
        }

        if playing {
            session.step(session.doc.sim.dt);
        }
        sync_transforms(&mut engine, &session, &entity_map);
        let _ = engine.render_frame();
    }

    Ok(())
}

fn switch_preset(
    session: &mut EditorSession,
    engine: &mut Engine,
    map: &mut HashMap<u32, EntityId>,
    index: usize,
) {
    if let Some(name) = PRESET_NAMES.get(index) {
        session.load_preset(name);
        *map = rebuild_render_world(engine, session);
    }
}

fn rebuild_render_world(engine: &mut Engine, session: &EditorSession) -> HashMap<u32, EntityId> {
    let root = engine.world().root_entity();
    let mut map = HashMap::new();
    for &(node_id, _) in session.bindings() {
        let Some(node) = session.doc.node(node_id) else {
            continue;
        };
        let (primitive, scale) = match &node.kind {
            NodeKind::Ground { .. } => (Primitive3D::Cube, [12.0, 0.04, 12.0]),
            NodeKind::Box { half } => (
                Primitive3D::Cube,
                [half[0] * 2.0, half[1] * 2.0, half[2] * 2.0],
            ),
            NodeKind::Sphere { radius } => (Primitive3D::Sphere, [*radius; 3]),
            NodeKind::Capsule {
                radius,
                half_height,
            } => (
                Primitive3D::Capsule,
                [*radius, (*radius + *half_height), *radius],
            ),
            NodeKind::Cylinder { radius, length } => {
                (Primitive3D::Cylinder, [*radius, *length, *radius])
            }
            NodeKind::Mesh { .. } | NodeKind::VoxelCsg { .. } => {
                (Primitive3D::Tetrahedron, [0.7, 0.7, 0.7])
            }
            NodeKind::Spring { bob_radius, .. } => (Primitive3D::Sphere, [*bob_radius; 3]),
            NodeKind::Rod { radius, .. } => {
                (Primitive3D::Capsule, [*radius, *radius * 3.0, *radius])
            }
            NodeKind::StickFigure { .. } => (Primitive3D::Capsule, [0.14, 0.45, 0.14]),
            NodeKind::Group
            | NodeKind::Water { .. }
            | NodeKind::Thin { .. }
            | NodeKind::Light { .. }
            | NodeKind::Camera { .. } => continue,
        };
        let ent = engine.world_mut().spawn(root);
        engine
            .world_mut()
            .set_primitive(ent, Primitive::ThreeD(primitive));
        let rgb = hex_to_rgb(&node.color);
        engine
            .world_mut()
            .set_color(ent, [rgb[0], rgb[1], rgb[2], 1.0]);
        let mut tr = Transform::with_position(node.position[0], node.position[1], node.position[2]);
        tr.scale = scale;
        engine.world_mut().set_transform(ent, tr);
        map.insert(node_id, ent);
    }
    map
}

fn sync_transforms(engine: &mut Engine, session: &EditorSession, map: &HashMap<u32, EntityId>) {
    for &(node_id, body_idx) in session.bindings() {
        let (Some(&ent), Some(body)) = (
            map.get(&node_id),
            session.world.state.rigid_bodies.get(body_idx),
        ) else {
            continue;
        };
        let Some(existing) = engine.world().get(ent).map(|d| d.transform.scale) else {
            continue;
        };
        let q = Quat4f {
            w: body.q[0],
            x: body.q[1],
            y: body.q[2],
            z: body.q[3],
        };
        let mut tr = Transform::from_position_quat(body.x, q);
        tr.scale = existing;
        engine.world_mut().set_transform(ent, tr);
    }
}
