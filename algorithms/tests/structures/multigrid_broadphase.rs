use algorithms::structures::multigrid_broadphase::MultigridArena;

#[test]
fn multigrid_and_bvh_match_brute_force_exactly() {
    for name in ["mixed-sizes", "uniform", "clusters"] {
        let mut arena = MultigridArena::preset(name);
        for _ in 0..10 {
            let report = arena.evaluate();
            assert!(report.exact_match, "{name} mismatch!");
            assert!(report.brute_checks > 0);
            arena.step(0.05);
        }
    }
}
