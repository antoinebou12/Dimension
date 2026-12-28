use algorithms::mechanics::manifolds::{
    IslandWorld, cluster_contacts, clustering_preset, reduce_manifold_4, reduction_preset,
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
}
