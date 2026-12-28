use editor::{
    BUILTIN_MODELS, EditorSession, PRESET_NAMES, SAMPLE_OBJ, SAMPLE_STL, SAMPLE_URDF, SAMPLE_USDA,
    STUDIO_SCHEMA_ID, SceneDoc, studio_manifest_json,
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
    for solver in ["soft-step", "xpbd", "avbd"] {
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
