use algorithms::graphs::dag::DagGraph;

#[test]
fn dag_computes_topological_order_critical_path_and_detects_cycles() {
    let dag = DagGraph::preset("physics-frame", false);
    let analysis = dag.analyze();
    assert!(!analysis.has_cycle);
    assert_eq!(analysis.order.len(), dag.nodes.len());
    assert!(analysis.makespan > 8.0);
    assert!(analysis.schedules.iter().any(|s| s.critical));
    assert!(
        analysis
            .schedules
            .iter()
            .any(|s| !s.critical && s.slack > 0.0)
    );

    let cyclic = DagGraph::preset("physics-frame", true);
    let cyc = cyclic.analyze();
    assert!(cyc.has_cycle);
    assert!(!cyc.cycle_nodes.is_empty());
}
