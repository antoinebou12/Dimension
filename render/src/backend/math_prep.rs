//! World matrices from the chain of parents.

use mathlib::graph::Tree;
use mathlib::math3d::Matrix4f;

use crate::scene::NodeData;

/// Build world matrix for a node (parent_world * local_model).
#[must_use]
pub fn world_matrix(tree: &Tree<NodeData>, node_id: usize, parent_world: &Matrix4f) -> Matrix4f {
    let node = &tree.nodes[node_id];
    let local = node.data.transform.to_model_matrix();
    parent_world * &local
}
