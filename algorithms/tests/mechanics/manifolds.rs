use algorithms::mechanics::manifolds::{
    IslandScene, IslandWorld, ManifoldSim, cluster_contacts, clustering_preset, reduce_manifold_4,
    reduction_preset,
};

#[test]
fn contact_clustering_separates_faces_by_normal_cone() {
    let raw = clustering_preset("stepped-ledge");
    let tight = cluster_contacts(&raw, 0.65, 25.0);
    assert_eq!(tight.len(), 2, "top face and riser should form 2 clusters");
    let loose = cluster_contacts(&raw, 2.5, 120.0);
    assert!(loose.len() <= tight.len());
}

#[test]
fn contact_reduction_keeps_four_points_with_high_support() {
    for name in ["box-face", "l-bracket", "gear-ring", "noisy-patch"] {
        let pts = reduction_preset(name);
        let res = reduce_manifold_4(&pts, [0.0, 0.0]);
        assert_eq!(res.selected.len(), 4, "{name}");
        assert!(
            res.retained_pct > 55.0,
            "{name} retained only {}%",
            res.retained_pct
        );
        assert!(res.load_supported, "{name} center should be inside quad");
    }
}

#[test]
fn islands_keep_stacks_independent_and_sleep_calm_ones() {
    let mut world = IslandWorld::new(false);
    assert_eq!(
        world.island_count, 3,
        "three separated stacks on static floor"
    );
    for _ in 0..80 {
        world.step(1.0 / 60.0);
    }
    assert_eq!(world.sleeping_islands, 3, "all calm stacks should sleep");

    world.poke_stack(-3.0, 2.5, 1.0);
    world.step(1.0 / 60.0);
    assert!(
        world.sleeping_islands < 3 && world.sleeping_islands >= 1,
        "only poked stack should wake: sleeping={}",
        world.sleeping_islands
    );

    let mut bridged = IslandWorld::new(true);
    bridged.step(1.0 / 60.0);
    assert_eq!(
        bridged.island_count, 2,
        "bridge merges left two stacks into one island"
    );

    // Extra scenes, drop_box, and solver_saved_pct.
    let mut domino = IslandWorld::with_scene(IslandScene::Domino);
    assert_eq!(domino.island_count, 5);
    for _ in 0..70 {
        domino.step(1.0 / 60.0);
    }
    assert!((domino.solver_saved_pct() - 100.0).abs() < 1e-6);

    let mut towers = IslandWorld::with_scene(IslandScene::Towers);
    assert_eq!(towers.island_count, 4);
    for _ in 0..70 {
        towers.step(1.0 / 60.0);
    }
    towers.drop_box(-3.9, 2.5);
    for _ in 0..10 {
        towers.step(1.0 / 60.0);
    }
    assert!(towers.solver_saved_pct() < 100.0);
    assert!(towers.solver_saved_pct() > 40.0);
}

#[test]
fn manifold_sim_compares_raw_and_four_point_reduced_bodies() {
    for preset in ["crate", "ramp", "stack"] {
        let mut sim = ManifoldSim::new(preset);
        for _ in 0..90 {
            sim.step(1.0 / 60.0);
        }
        assert!(
            sim.raw_body.solver_rows >= 12,
            "{preset} raw rows={}",
            sim.raw_body.solver_rows
        );
        let max_reduced = if preset == "stack" { 8 } else { 4 };
        assert!(
            sim.reduced_body.solver_rows <= max_reduced,
            "{preset} reduced rows={}",
            sim.reduced_body.solver_rows
        );
        if preset == "crate" {
            assert!(
                sim.reduced_body.tilt_deg.abs() < 4.0,
                "crate should settle flat: {}",
                sim.reduced_body.tilt_deg
            );
        }
    }
}
