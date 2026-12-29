//! WASM bindings for Directed Acyclic Graph topological sort, cycle detection, and CPM.

use algorithms::graphs::dag::DagGraph;
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Analyzes a named DAG preset with optional cycle injection and returns JSON.
#[wasm_bindgen(js_name = dagAnalyzeJson)]
#[must_use]
pub fn dag_analyze_json(preset: &str, inject_cycle: bool) -> String {
    let dag = DagGraph::preset(preset, inject_cycle);
    let analysis = dag.analyze();
    let mut out = String::with_capacity(2048);
    let _ = write!(
        out,
        "{{\"has_cycle\":{},\"makespan\":{:.2},\"order\":[",
        analysis.has_cycle, analysis.makespan
    );
    for (i, &id) in analysis.order.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{id}");
    }
    out.push_str("],\"cycle_nodes\":[");
    for (i, &id) in analysis.cycle_nodes.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{id}");
    }
    out.push_str("],\"nodes\":[");
    for (i, (n, s)) in dag.nodes.iter().zip(&analysis.schedules).enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"name\":\"{}\",\"dur\":{:.1},\"layer\":{},\"slot\":{:.2},\"es\":{:.1},\"ef\":{:.1},\"slack\":{:.1},\"crit\":{}}}",
            n.name, n.duration, n.layer, n.slot, s.es, s.ef, s.slack, s.critical
        );
    }
    out.push_str("],\"edges\":[");
    for (i, &(u, v)) in dag.edges.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "[{u},{v}]");
    }
    out.push_str("]}");
    out
}
