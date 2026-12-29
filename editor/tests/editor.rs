use editor::{
    BUILTIN_MODELS, EditorSession, PRESET_NAMES, PROCEDURAL_TEXTURES, SAMPLE_OBJ, SAMPLE_STL,
    SAMPLE_URDF, SAMPLE_USDA, STUDIO_SCHEMA_ID, SceneDoc, encode_png_rgba, procedural_albedo_rgba,
    procedural_bump_rgba, render_offline_rgba, studio_manifest_json, voxel_csg_count,
    voxel_csg_mesh,
};

#[test]
fn every_preset_builds_and_steps_without_nan() {
    for name in PRESET_NAMES {
        let mut session = EditorSession::new(name);
        for _ in 0..35 {
            session.step(1.0 / 60.0);
        }
        let state = session.packed_body_state();
        let soft = session.packed_soft_surfaces();
        assert!(
            !state.is_empty() || !soft.is_empty(),
            "preset {name} produced no geometry"
        );
        assert!(
            state.iter().all(|v| v.is_finite()),
            "preset {name} produced non-finite rigid values"
        );
        assert!(
            soft.iter().all(|v| v.is_finite()),
            "preset {name} produced non-finite soft values"
        );
    }
}

#[test]
fn friction_changes_ramp_slide_distance() {
    let mut session = EditorSession::new("friction-ramp");
    for _ in 0..120 {
        session.step(1.0 / 60.0);
    }
    let state = session.packed_body_state();
    let x_for = |label: &str| {
        let id = session
            .doc
            .nodes
            .iter()
            .find(|n| n.name == label)
            .expect(label)
            .id as f32;
        state
            .as_chunks::<19>()
            .0
            .iter()
            .find(|row| (row[0] - id).abs() < 0.1)
            .expect(label)[2]
    };
    let ice_x = x_for("Ice Block");
    let rubber_x = x_for("Rubber Block");
    assert!(
        ice_x > rubber_x + 0.5,
        "expected ice ({ice_x}) to slide further than rubber ({rubber_x})"
    );
}

#[test]
fn solver_switching_remains_finite() {
    for solver in ["soft-step", "pbd", "xpbd", "avbd", "cg", "cr"] {
        let mut session = EditorSession::new("box-stack");
        let mut sim = session.doc.sim.clone();
        sim.solver = solver.to_string();
        session
            .update_sim_json(&serde_json::to_string(&sim).unwrap())
            .unwrap();
        session.reset();
        for _ in 0..30 {
            session.step(1.0 / 60.0);
        }
        assert!(
            session.packed_body_state().iter().all(|v| v.is_finite()),
            "solver {solver} blew up"
        );
    }
}

#[test]
fn import_urdf_builds_nested_kinematic_tree_and_joints() {
    let mut session = EditorSession::new("sandbox");
    let report = session.import_urdf(SAMPLE_URDF).unwrap();
    assert!(report.added_nodes >= 4);
    assert!(report.added_joints >= 3);
    let base = session
        .doc
        .nodes
        .iter()
        .find(|n| n.name == "base")
        .expect("base");
    let upper = session
        .doc
        .nodes
        .iter()
        .find(|n| n.name == "upper_arm")
        .expect("upper_arm");
    let forearm = session
        .doc
        .nodes
        .iter()
        .find(|n| n.name == "forearm")
        .expect("forearm");
    assert_eq!(upper.parent, Some(base.id));
    assert_eq!(forearm.parent, Some(upper.id));
    for _ in 0..20 {
        session.step(1.0 / 60.0);
    }
    assert!(session.packed_body_state().iter().all(|v| v.is_finite()));
}

#[test]
fn import_usda_parses_primitives_colors_and_mesh() {
    let mut session = EditorSession::new("sandbox");
    let report = session.import_usda(SAMPLE_USDA).unwrap();
    assert!(report.added_nodes >= 4);
    let block = session
        .doc
        .nodes
        .iter()
        .find(|n| n.name == "BlockA")
        .expect("BlockA");
    assert!((block.physics.friction - 0.65).abs() < 1e-4);
    assert!((block.physics.mass - 2.0).abs() < 1e-4);
    let pyramid = session
        .doc
        .nodes
        .iter()
        .find(|n| n.name == "Pyramid")
        .expect("Pyramid");
    assert_eq!(session.mesh_indices(pyramid.id).len(), 18);
}

#[test]
fn import_obj_and_sample_stl_tetrahedralize_cleanly() {
    let mut session = EditorSession::new("sandbox");
    let obj_report = session.import_obj(SAMPLE_OBJ, "PrismOBJ").unwrap();
    assert_eq!(obj_report.added_nodes, 1);
    let obj_stats = session
        .tetrahedralize_node(obj_report.root_id, 5, false)
        .unwrap();
    assert!(obj_stats.watertight);
    assert!(obj_stats.tet_count > 0);

    let stl_report = session
        .import_stl(SAMPLE_STL.as_bytes(), "WedgeSTL")
        .unwrap();
    assert_eq!(stl_report.added_nodes, 1);
    let stl_stats = session
        .tetrahedralize_node(stl_report.root_id, 6, true)
        .unwrap();
    assert!(stl_stats.watertight);
    assert!(stl_stats.tet_count > 0);
    assert!(stl_stats.mean_tet_quality > 0.2);
    assert!(!session.packed_tet_edges().is_empty());
}

#[test]
fn builtin_models_smooth_scale_and_tetrahedralize() {
    for model_name in BUILTIN_MODELS {
        let mut session = EditorSession::new("sandbox");
        let id = session.add_builtin_model(model_name).unwrap();
        let initial = session.node_mesh_stats(id).unwrap();
        assert!(initial.watertight, "{model_name} should be watertight");
        let scaled = session.scale_node_mesh(id, 1.15, true).unwrap();
        assert!(scaled.volume > initial.volume);
        let tet = session.tetrahedralize_node(id, 4, true).unwrap();
        assert!(tet.tet_count > 0, "{model_name} produced zero tets");
        let smoothed = session.smooth_node(id, 1, 0.35).unwrap();
        assert_eq!(smoothed.triangle_count, initial.triangle_count);
    }
}

#[test]
fn json_round_trip_and_schema_manifest_describe_studio() {
    let manifest_text = studio_manifest_json();
    let manifest: serde_json::Value = serde_json::from_str(&manifest_text).unwrap();
    assert_eq!(manifest["schema"], STUDIO_SCHEMA_ID);
    assert!(manifest["commands"].as_array().unwrap().len() >= 10);
    assert!(manifest["node_kinds"]["mesh"].is_object());

    let mut session = EditorSession::new("soft-tet-drop");
    assert!(session.stats().tet_count > 0);
    session.doc.sim.solver = "avbd".to_string();
    session.doc.render.algorithm = "tet-wireframe".to_string();
    let pretty = session.export_pretty_json().unwrap();
    let decoded = SceneDoc::from_json(&pretty).unwrap();
    assert_eq!(decoded.schema, STUDIO_SCHEMA_ID);
    assert_eq!(decoded.sim.solver, "avbd");
    assert_eq!(decoded.render.algorithm, "tet-wireframe");
    assert!(!decoded.description.is_empty());
}

#[test]
fn crud_add_duplicate_and_delete_cascade() {
    let mut session = EditorSession::new("robot-arm");
    let before = session.doc.nodes.len();
    let box_id = session.add_primitive("box");
    assert_eq!(session.doc.nodes.len(), before + 1);
    let copy_id = session.duplicate_node(box_id).unwrap();
    assert_eq!(session.doc.nodes.len(), before + 2);
    assert!(session.delete_node(copy_id));
    let robot_root = session
        .doc
        .nodes
        .iter()
        .find(|n| n.name.starts_with("Robot:"))
        .unwrap()
        .id;
    assert!(session.delete_node(robot_root));
    assert!(session.doc.joints.is_empty());
}

#[test]
fn water_springs_rods_thin_and_cut_tool_work() {
    let mut session = EditorSession::new("water-and-thin");
    assert!(session.packed_water_particles().len() >= 4 * 50);
    assert!(!session.packed_soft_surfaces().is_empty());
    let cut = session.cut_plane([1.3, 1.75, 0.0], [0.0, 1.0, 0.0]);
    assert!(
        cut.cut_soft_pieces >= 1,
        "expected soft sheet to split: {cut:?}"
    );

    let mut s2d = EditorSession::new("springs-and-rods");
    assert_eq!(s2d.doc.mode, "2d");
    assert!(!s2d.packed_springs().is_empty());
    let snap = s2d.cut_plane([0.0, 2.5, 0.0], [0.0, 1.0, 0.0]);
    assert!(
        snap.snapped_springs >= 1 && snap.snapped_joints >= 1,
        "expected spring & rod to snap: {snap:?}"
    );
}

#[test]
fn stiff_urdf_robot_stays_upright_and_tracks_waypoints() {
    let mut session = EditorSession::new("robot-arm");
    session.set_robot_waypoints(vec![[0.9, 1.0, 0.0], [0.5, 1.45, 0.25], [0.3, 1.15, -0.2]]);
    let gripper_id = session
        .doc
        .nodes
        .iter()
        .find(|n| n.name == "gripper")
        .unwrap()
        .id;
    let upper_id = session
        .doc
        .nodes
        .iter()
        .find(|n| n.name == "upper_arm")
        .unwrap()
        .id;
    let mut positions = Vec::new();
    for step in 0..120 {
        session.step(1.0 / 60.0);
        if step == 20 || step == 80 {
            let state = session.packed_body_state();
            let row_for = |id: u32| {
                state
                    .as_chunks::<19>()
                    .0
                    .iter()
                    .find(|r| (r[0] - id as f32).abs() < 0.1)
                    .copied()
                    .unwrap()
            };
            let upper = row_for(upper_id);
            let grip = row_for(gripper_id);
            assert!(upper[3] > 0.35, "upper arm collapsed: y={}", upper[3]);
            assert!(grip[3] > 0.5, "gripper collapsed: y={}", grip[3]);
            positions.push([grip[2], grip[3], grip[4]]);
        }
    }
    let moved = ((positions[0][0] - positions[1][0]).powi(2)
        + (positions[0][1] - positions[1][1]).powi(2)
        + (positions[0][2] - positions[1][2]).powi(2))
    .sqrt();
    assert!(moved > 0.08, "expected gripper to move along path: {moved}");
}

#[test]
fn drag_2d_constraint_grabs_and_pulls_dynamic_body() {
    let mut session = EditorSession::new("2d-playground");
    let slider = session
        .doc
        .nodes
        .iter()
        .find(|n| n.name == "Ratchet Slider")
        .unwrap();
    let slider_id = slider.id;
    let start_x = slider.position[0];
    let start_y = slider.position[1];
    let grabbed = session.begin_drag_2d(start_x, start_y);
    assert_eq!(grabbed, slider_id);
    session.move_drag_2d(start_x, start_y + 1.8);
    assert_eq!(session.packed_drag_segment().len(), 6);
    for _ in 0..35 {
        session.step(1.0 / 60.0);
    }
    let state = session.packed_body_state();
    let row = state
        .as_chunks::<19>()
        .0
        .iter()
        .find(|r| (r[0] - grabbed as f32).abs() < 0.1)
        .unwrap();
    assert!(
        row[3] > start_y + 0.5,
        "expected drag constraint to lift body: y={}",
        row[3]
    );
    session.end_drag_2d();
    assert!(session.packed_drag_segment().is_empty());
}

#[test]
fn asymmetric_friction_depends_on_slide_direction() {
    let run_dir = |vx: f32| {
        let mut session = EditorSession::new("sandbox");
        let id = session.add_primitive("box");
        let mut node = session.doc.node(id).unwrap().clone();
        node.position = [0.0, 0.45, 0.0];
        node.physics.velocity = [vx, 0.0, 0.0];
        node.physics.asymmetric_friction = true;
        node.physics.mu_forward = 0.05;
        node.physics.mu_backward = 1.25;
        session
            .update_node_json(id, &serde_json::to_string(&node).unwrap())
            .unwrap();
        for _ in 0..90 {
            session.step(1.0 / 60.0);
        }
        let state = session.packed_body_state();
        let row = state
            .as_chunks::<19>()
            .0
            .iter()
            .find(|r| (r[0] - id as f32).abs() < 0.1)
            .unwrap();
        row[2].abs()
    };
    let forward_dist = run_dir(4.0);
    let backward_dist = run_dir(-4.0);
    assert!(
        forward_dist > backward_dist + 0.4,
        "expected forward ({forward_dist}) > backward ({backward_dist})"
    );
}

#[test]
fn stick_figure_muscles_and_voxel_csg_soft_conversion_work() {
    let mut sf = EditorSession::new("stick-figure");
    for _ in 0..30 {
        sf.step(1.0 / 60.0);
    }
    assert!(sf.packed_body_state().iter().all(|v| v.is_finite()));
    assert!(sf.bindings().len() >= 7);

    let count_sub = voxel_csg_count("subtract", "box", "sphere", 0);
    let (verts, tris) = voxel_csg_mesh("subtract", "box", "sphere", 0, 0.09);
    assert!(count_sub > 100);
    assert!(!verts.is_empty() && !tris.is_empty());

    let mut vx = EditorSession::new("voxel-booleans");
    let csg_id = vx
        .doc
        .nodes
        .iter()
        .find(|n| n.name.starts_with("Carved Cube"))
        .unwrap()
        .id;
    assert!(!vx.mesh_vertices(csg_id).is_empty());
    let stats = vx.convert_voxel_to_soft_tet(csg_id, 4).unwrap();
    assert!(stats.tet_count > 0);
    assert!(!vx.packed_soft_surfaces().is_empty());
}

#[test]
fn procedural_textures_overlays_and_offline_mist_render() {
    for kind in PROCEDURAL_TEXTURES {
        let albedo = procedural_albedo_rgba(kind, 32);
        let bump = procedural_bump_rgba(kind, 32);
        assert_eq!(albedo.len(), 32 * 32 * 4);
        assert_eq!(bump.len(), 32 * 32 * 4);
    }

    let mut stack = EditorSession::new("box-stack");
    for _ in 0..25 {
        stack.step(1.0 / 60.0);
    }
    let overlay: serde_json::Value = serde_json::from_str(&stack.debug_overlays_json()).unwrap();
    assert!(!overlay["islands"].as_array().unwrap().is_empty());
    assert!(overlay["raw_contacts"].as_u64().unwrap() > 0);
    assert!(!overlay["clusters"].as_array().unwrap().is_empty());

    let rgba = render_offline_rgba(&stack, 96, 64, 1, [4.8, 2.8, 6.2], [0.0, 1.2, 0.0], 45.0);
    assert_eq!(rgba.len(), 96 * 64 * 4);
    let distinct: std::collections::HashSet<(u8, u8, u8)> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .step_by(7)
        .map(|p| (p[0], p[1], p[2]))
        .collect();
    assert!(distinct.len() > 12, "offline render looked too uniform");

    let png = encode_png_rgba(96, 64, &rgba);
    assert!(png.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
    assert!(png.len() > 200);
}
