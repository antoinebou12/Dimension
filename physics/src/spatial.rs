//! Broad phase for collision: AABB overlap and candidate pair generation.
//!
//! Uses the collision crate's `Aabb` and `BvhTree`. Overlapping pairs are found
//! so that narrow-phase (contact constraints) can be built.

use collision::{Aabb, BvhTree};
use std::ops::Range;

/// Returns true if two AABBs overlap (convenience around [collision::Aabb]).
#[inline]
#[must_use]
pub fn aabb_overlap(a: &Aabb, b: &Aabb) -> bool {
    a.intersects(b)
}

/// Builds a BVH from (id, AABB) pairs for spatial queries (e.g. ray, frustum).
///
/// Overlapping pairs are obtained via [broad_phase_pairs].
#[must_use]
pub fn build_bvh(items: &[(usize, Aabb)]) -> BvhTree<usize> {
    BvhTree::build(items)
}

/// Finds all pairs (i, j) with i < j whose AABBs overlap, in ascending order.
///
/// Skips pairs where `skip_range` contains i or j (e.g. kinematic indices).
#[must_use]
pub fn broad_phase_pairs(
    items: &[(usize, Aabb)],
    skip_range: Option<Range<usize>>,
) -> Vec<(usize, usize)> {
    let skipped = |id: usize| skip_range.as_ref().is_some_and(|r| r.contains(&id));
    let kept: Vec<(usize, Aabb)> = items
        .iter()
        .filter(|(id, _)| !skipped(*id))
        .cloned()
        .collect();
    let mut pairs: Vec<(usize, usize)> = BvhTree::build(&kept)
        .overlapping_pairs()
        .into_iter()
        .map(|(i, j)| (i.min(j), i.max(j)))
        .collect();
    pairs.sort_unstable();
    pairs
}
