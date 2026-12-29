//! Self-describing JSON schema and command manifest for software and future AI agents.

use crate::model_ops::BUILTIN_MODELS;
use crate::textures::PROCEDURAL_TEXTURES;
use serde_json::{Value, json};

/// Schema identifier written into exported `.dimension.json` scene files.
pub const STUDIO_SCHEMA_ID: &str = "dimension.studio.scene/v2";

/// Returns a descriptive JSON manifest covering coordinate conventions, solvers, render modes,
/// node types, presets, built-in models, and programmatic Studio commands.
#[must_use]
pub fn studio_manifest_json() -> String {
    let manifest: Value = json!({
        "schema": STUDIO_SCHEMA_ID,
        "app": "Dimension Studio",
        "purpose": "Standalone 2D/3D scene, physics, model editing, and tetrahedralization editor.",
        "coordinate_system": {
            "handedness": "right-handed",
            "up": "+Y",
            "ground_default_y": 0.0,
            "units": {
                "length": "m",
                "mass": "kg",
                "time": "s",
                "angle": "deg",
                "stiffness_spring": "N/m",
                "young_modulus": "Pa",
                "density": "kg/m^3"
            }
        },
        "algorithms": {
            "rigid_solvers": [
                { "id": "soft-step", "description": "Soft-step impulse solver balancing speed and contact stability." },
                { "id": "pbd", "description": "Position-Based Dynamics without post-stabilization." },
                { "id": "xpbd", "description": "Extended Position-Based Dynamics; stable under large stiffness and joints." },
                { "id": "avbd", "description": "Augmented Vertex Block Descent; excels at tall stacks and high mass ratios." },
                { "id": "cg", "description": "Conjugate Gradient bilateral Schur-complement solver." },
                { "id": "cr", "description": "Conjugate Residual style symmetric bilateral solver." }
            ],
            "render_backends": ["auto", "webgpu", "webgl2"],
            "procedural_textures": PROCEDURAL_TEXTURES,
            "soft_solvers": [
                { "id": "vbd", "description": "Vertex Block Descent for tetrahedral soft bodies and thin sheets." },
                { "id": "xpbd", "description": "XPBD tetrahedral Neo-Hookean constraints." },
                { "id": "neural", "description": "Neural optimizer backend for deformable stepping." }
            ],
            "render_modes": [
                { "id": "shaded", "description": "Hardware depth-tested Phong + hemisphere + rim lighting." },
                { "id": "flat", "description": "Faceted flat-shaded triangles with crisp normals." },
                { "id": "wireframe", "description": "Transparent mesh edges overlaid cleanly without z-fighting." },
                { "id": "normals", "description": "RGB visualization of world-space surface normals." },
                { "id": "contacts", "description": "Sleep/active state tinting with velocity vectors." },
                { "id": "tet-wireframe", "description": "Translucent surface with bright tetrahedral interior wireframe." }
            ]
        },
        "builtin_models": BUILTIN_MODELS,
        "presets": [
            { "id": "friction-ramp", "title": "Friction Ramp", "mode": "3d", "description": "Three blocks with low, medium, and high friction sliding down an angled slab beside a rolling sphere." },
            { "id": "soft-tet-drop", "title": "Soft Tet Drop (FEM)", "mode": "3d", "description": "Pre-tetrahedralized torus and L-bracket simulated as Neo-Hookean soft bodies." },
            { "id": "water-and-thin", "title": "Water & Thin Sheet", "mode": "3d", "description": "PBF fluid particle block beside a cuttable thin deformable jelly sheet." },
            { "id": "springs-and-rods", "title": "2D Springs & Rods", "mode": "2d", "description": "Cuttable Hookean spring, articulated capsule rod chain, and 2D thin sheet." },
            { "id": "2d-playground", "title": "2D Drag & Friction Lab", "mode": "2d", "description": "True 2D XY physics scene with live Drag constraint and asymmetric friction." },
            { "id": "box-stack", "title": "Box Stack", "mode": "3d", "description": "5-layer pyramid knocked by a heavy striker sphere using AVBD." },
            { "id": "robot-arm", "title": "URDF Robot Arm", "mode": "3d", "description": "Stiff PD-controlled 4-link URDF hierarchy following a 3D waypoint path." },
            { "id": "stick-figure", "title": "Muscle Stick Figure", "mode": "3d", "description": "Articulated stick figure driven by arm and leg muscle activation." },
            { "id": "voxel-booleans", "title": "Voxel CSG Booleans", "mode": "3d", "description": "Fast voxel boolean solids with smoothing and one-click Soft Tet conversion." },
            { "id": "usd-stage", "title": "USD Stage", "mode": "3d", "description": "ASCII USDA stage with nested transforms, physics materials, and a custom mesh." },
            { "id": "sandbox", "title": "Empty Sandbox", "mode": "3d", "description": "Minimal ground plane and starter cube for authoring from scratch." }
        ],
        "node_kinds": {
            "group": { "description": "Transform-only parent container in the scene tree.", "fields": {} },
            "ground": { "description": "Infinite horizontal plane at y.", "fields": { "y": "f32 (m)" } },
            "box": { "description": "Oriented cuboid.", "fields": { "half": "[f32; 3] half-extents (m)" } },
            "sphere": { "description": "Rigid sphere.", "fields": { "radius": "f32 (m)" } },
            "capsule": { "description": "Upright capsule along Y.", "fields": { "radius": "f32 (m)", "half_height": "f32 (m)" } },
            "cylinder": { "description": "Upright cylinder along Y.", "fields": { "radius": "f32 (m)", "length": "f32 (m)" } },
            "mesh": {
                "description": "Editable triangle mesh with optional interior tetrahedralization and FEM soft-body mode.",
                "fields": {
                    "vertices": "[[f32; 3]]",
                    "indices": "[[u32; 3]]",
                    "tet_vertices": "[[f32; 3]]",
                    "tets": "[[u32; 4]]",
                    "simulate_soft": "bool",
                    "young": "f32 (Pa, 1000..500000)",
                    "poisson": "f32 (0.0..0.48)"
                }
            },
            "water": { "description": "Fluid particle block.", "fields": { "count": "[u32; 3]", "spacing": "f32 (m)", "density": "f32 (kg/m^3)" } },
            "spring": { "description": "Anchor and sphere bob linked by a cuttable Hookean spring.", "fields": { "rest_length": "f32 (m)", "stiffness": "f32 (N/m)", "damping": "f32", "bob_radius": "f32 (m)" } },
            "rod": { "description": "Cuttable articulated chain of capsules.", "fields": { "segments": "u32 (2..12)", "length": "f32 (m)", "radius": "f32 (m)" } },
            "thin": { "description": "Cuttable thin deformable tetrahedral sheet.", "fields": { "cols": "u32", "rows": "u32", "spacing": "f32 (m)", "young": "f32 (Pa)" } },
            "light": { "description": "Placeable scene light used in WebGL2/WebGPU and offline Mist rendering.", "fields": { "kind": "point | directional | spot", "intensity": "f32", "range": "f32 (m)" } },
            "camera": { "description": "Placeable camera with frustum gizmo.", "fields": { "fov_deg": "f32", "target": "[f32; 3]", "active": "bool" } },
            "stickfigure": { "description": "Articulated stick figure driven by arm/leg muscles.", "fields": { "muscle_arm": "f32 (-1..1)", "muscle_leg": "f32 (-1..1)", "stiffness": "f32" } },
            "voxelcsg": { "description": "16x16x16 voxel CSG boolean solid convertible to tetrahedralized soft body.", "fields": { "op": "union | subtract | intersect", "shape_a": "sphere | box | cylinder | torus", "shape_b": "sphere | box | cylinder | torus", "smooth_passes": "u32 (0..4)", "voxel_size": "f32" } }
        },
        "commands": [
            { "type": "load_preset", "args": { "name": "string" } },
            { "type": "set_mode", "args": { "mode": "2d | 3d" } },
            { "type": "add_node", "args": { "kind": "box | sphere | capsule | cylinder | ramp | water | spring | rod | thin | light | camera | stick-figure | voxel-csg" } },
            { "type": "add_model", "args": { "name": "torus | l-bracket | icosphere | cylinder | cube" } },
            { "type": "tetrahedralize", "args": { "id": "u32", "resolution": "u32 (3..14)", "simulate_soft": "bool" } },
            { "type": "convert_voxel_to_soft", "args": { "id": "u32", "resolution": "u32 (3..10)" } },
            { "type": "set_robot_path", "args": { "waypoints": "[[x, y, z]]" } },
            { "type": "begin_drag_2d", "args": { "x": "f32", "y": "f32" } },
            { "type": "smooth_mesh", "args": { "id": "u32", "iterations": "u32 (1..20)", "lambda": "f32 (0.05..0.9)" } },
            { "type": "scale_mesh", "args": { "id": "u32", "factor": "f32 (0.1..10.0)", "center": "bool" } },
            { "type": "set_position", "args": { "id": "u32", "position": "[x, y, z]" } },
            { "type": "set_rotation", "args": { "id": "u32", "rotation_deg": "[rx, ry, rz]" } },
            { "type": "set_solver", "args": { "solver": "soft-step | pbd | xpbd | avbd | cg | cr" } },
            { "type": "set_render", "args": { "algorithm": "shaded | flat | wireframe | normals | contacts | tet-wireframe" } },
            { "type": "render_offline", "args": { "width": "u32", "height": "u32", "samples": "u32" } },
            { "type": "play" },
            { "type": "pause" },
            { "type": "step" },
            { "type": "reset" }
        ]
    });
    serde_json::to_string_pretty(&manifest).unwrap_or_else(|_| "{}".to_string())
}
