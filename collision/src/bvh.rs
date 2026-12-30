//! Bounding Volume Hierarchy (BVH) for spatial queries.
//!
//! Build from `(T, Aabb)` pairs, then query with a frustum, a ray, or another AABB, or
//! enumerate every overlapping pair. The tree supports median split (default), binned SAH,
//! and Morton (LBVH) builds, and can be [refitted](BvhTree::refit) when items move.
//!
//! # Layout
//!
//! Nodes live in one flat array in depth-first order, so the left child of node `i` is always
//! `i + 1`. Each node also stores `skip`: the index just past its subtree. A traversal is then
//! a single loop with no stack. On a hit go to `i + 1`, on a miss jump to `skip`.

use crate::{Aabb, Frustum};

const LEAF_THRESHOLD: usize = 4;
const NUM_SAH_BINS: usize = 12;
/// Bits per axis for Morton codes (3 × 10 bits = 30-bit codes, fits in `u32`).
const MORTON_BITS: u32 = 10;
const MORTON_MAX: u32 = (1 << MORTON_BITS) - 1;
/// Subtrees smaller than this are built on the current thread.
#[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
const PARALLEL_THRESHOLD: usize = 2048;

/// Build strategy for the BVH.
///
/// - **Median**: Fast; split at the median along the longest axis. Good default.
/// - **Sah**: Binned Surface Area Heuristic; better tree quality, slower build.
/// - **Morton**: LBVH; one global sort by Morton (Z-order) code, then split on code prefixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BvhBuildStrategy {
    /// Median split along the longest axis (default).
    #[default]
    Median,
    /// Binned SAH: minimizes expected traversal cost (surface area × count).
    Sah,
    /// Morton (LBVH): sort by Z-order code once, split where the code prefix changes.
    Morton,
}

/// Spreads the lower 10 bits of `v` so that two zero bits separate each of them.
#[inline]
fn spread_bits(v: u32) -> u32 {
    let mut x = v & MORTON_MAX;
    x = (x | (x << 16)) & 0x0300_00FF;
    x = (x | (x << 8)) & 0x0300_F00F;
    x = (x | (x << 4)) & 0x030C_30C3;
    x = (x | (x << 2)) & 0x0924_9249;
    x
}

/// 30-bit 3D Morton (Z-order) code of a point inside `bounds`.
///
/// Nearby points usually get nearby codes, which is what makes a sorted list of codes a
/// usable BVH. Points outside `bounds` are clamped to it.
///
/// # Examples
///
/// ```
/// use collision::{morton_code, Aabb};
/// let unit = Aabb::new([0.0; 3], [1.0; 3]);
/// assert_eq!(morton_code([0.0, 0.0, 0.0], &unit), 0);
/// assert_eq!(morton_code([1.0, 1.0, 1.0], &unit), (1 << 30) - 1);
/// ```
#[must_use]
pub fn morton_code(p: [f32; 3], bounds: &Aabb) -> u32 {
    let mut code = 0;
    for axis in 0..3 {
        let extent = bounds.max[axis] - bounds.min[axis];
        let u = if extent > 0.0 {
            ((p[axis] - bounds.min[axis]) / extent).clamp(0.0, 1.0)
        } else {
            0.0
        };
        code |= spread_bits((u * MORTON_MAX as f32) as u32) << axis;
    }
    code
}

/// One node of a [`BvhTree`], in depth-first order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BvhNode {
    /// Bounding box of everything below this node.
    pub bounds: Aabb,
    /// Index of the first node after this subtree.
    pub skip: u32,
    /// Index of the first item below this node (see [`BvhTree::items`]).
    pub first: u32,
    /// Number of items stored in this leaf; `0` for inner nodes.
    pub count: u32,
}

impl BvhNode {
    /// Returns `true` if this node stores items directly.
    #[must_use]
    pub const fn is_leaf(&self) -> bool {
        self.count > 0
    }
}

/// BVH for frustum, ray, box, and pair queries.
///
/// `T` is usually an index or id. It must be `Send + Sync` for the parallel build.
#[derive(Clone, Debug)]
pub struct BvhTree<T> {
    nodes: Vec<BvhNode>,
    items: Vec<(T, Aabb)>,
}

/// What a query does at a node of a [`BvhTree`], see [`BvhTree::trace`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BvhVisit {
    /// It misses the box, so everything below the node is skipped.
    Skipped,
    /// It hits the box of an inner node, so the children are next.
    Entered,
    /// It hits the box of a leaf, so the items in it are tested.
    Leaf,
}

impl<T> Default for BvhTree<T> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            items: Vec::new(),
        }
    }
}

impl<T: Copy + Clone + Send + Sync> BvhTree<T> {
    /// Builds a BVH from item–AABB pairs using median split along the longest axis.
    #[must_use]
    pub fn build(items: &[(T, Aabb)]) -> Self {
        Self::build_with_strategy(items, BvhBuildStrategy::Median)
    }

    /// Builds a BVH from item–AABB pairs using the given strategy.
    ///
    /// # Examples
    ///
    /// ```
    /// # use collision::{Aabb, BvhBuildStrategy, BvhTree};
    /// let items = vec![(0u32, Aabb::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))];
    /// let tree = BvhTree::build_with_strategy(&items, BvhBuildStrategy::Sah);
    /// ```
    #[must_use]
    pub fn build_with_strategy(items: &[(T, Aabb)], strategy: BvhBuildStrategy) -> Self {
        let mut items = items.to_vec();
        let mut nodes = Vec::new();
        if items.is_empty() {
            return Self { nodes, items };
        }
        nodes.reserve(items.len());
        match strategy {
            BvhBuildStrategy::Median => build_range(&mut items, 0, split_median, &mut nodes),
            BvhBuildStrategy::Sah => build_range(&mut items, 0, split_sah, &mut nodes),
            BvhBuildStrategy::Morton => {
                let bounds = centroid_bounds(&items);
                let mut keyed: Vec<(u32, (T, Aabb))> = items
                    .iter()
                    .map(|it| (morton_code(it.1.center(), &bounds), *it))
                    .collect();
                keyed.sort_unstable_by_key(|(code, _)| *code);
                let codes: Vec<u32> = keyed.iter().map(|(code, _)| *code).collect();
                items = keyed.into_iter().map(|(_, it)| it).collect();
                build_morton(&items, &codes, 0, &mut nodes);
            }
        }
        Self { nodes, items }
    }

    /// Nodes in depth-first order; the root is node 0. Empty for an empty tree.
    #[must_use]
    pub fn nodes(&self) -> &[BvhNode] {
        &self.nodes
    }

    /// Items in tree order. A leaf owns `items()[first..first + count]`.
    #[must_use]
    pub fn items(&self) -> &[(T, Aabb)] {
        &self.items
    }

    /// Bounding box of the whole tree, or `None` when it is empty.
    #[must_use]
    pub fn bounds(&self) -> Option<Aabb> {
        self.nodes.first().map(|n| n.bounds)
    }

    /// Children `(left, right)` of an inner node, or `None` for a leaf.
    #[must_use]
    pub fn children(&self, node: usize) -> Option<(usize, usize)> {
        if self.nodes[node].is_leaf() {
            return None;
        }
        let left = node + 1;
        Some((left, self.nodes[left].skip as usize))
    }

    /// Expected cost of a random ray query under the surface area heuristic (lower is better).
    ///
    /// Each node costs its area relative to the root, times the number of box tests done there.
    #[must_use]
    pub fn sah_cost(&self) -> f32 {
        let Some(root) = self.nodes.first() else {
            return 0.0;
        };
        let inv_root = 1.0 / surface_area(&root.bounds).max(f32::MIN_POSITIVE);
        self.nodes
            .iter()
            .map(|n| surface_area(&n.bounds) * inv_root * (1 + n.count) as f32)
            .sum()
    }

    /// Updates every item box with `aabb_of` and recomputes the node bounds bottom-up.
    ///
    /// Much cheaper than a rebuild. The tree shape stays the same, so quality slowly degrades
    /// when items travel far; compare [`sah_cost`](Self::sah_cost) with its value after the last
    /// build to decide when to rebuild.
    ///
    /// # Examples
    ///
    /// ```
    /// use collision::{Aabb, BvhTree};
    /// let mut tree = BvhTree::build(&[(0usize, Aabb::new([0.0; 3], [1.0; 3]))]);
    /// tree.refit(|_id| Aabb::new([5.0; 3], [6.0; 3]));
    /// assert_eq!(tree.bounds().unwrap().min, [5.0; 3]);
    /// ```
    pub fn refit(&mut self, mut aabb_of: impl FnMut(&T) -> Aabb) {
        for (id, aabb) in &mut self.items {
            *aabb = aabb_of(id);
        }
        // Children always come after their parent, so a reverse sweep is bottom-up.
        for i in (0..self.nodes.len()).rev() {
            let n = self.nodes[i];
            self.nodes[i].bounds = if n.is_leaf() {
                union_items(&self.items[n.first as usize..(n.first + n.count) as usize])
            } else {
                let left = self.nodes[i + 1];
                left.bounds.union(&self.nodes[left.skip as usize].bounds)
            };
        }
    }

    /// All nodes that a query tests, in order, and what happens there. `hit` tells whether the query
    /// hits a box.
    ///
    /// This is for pictures and statistics. The queries themselves go the same way, but without the
    /// list.
    ///
    /// # Examples
    ///
    /// ```
    /// use collision::{Aabb, BvhTree, BvhVisit};
    /// let row: Vec<_> = (0..64_u8).map(|i| 2.0 * f32::from(i)).collect();
    /// let row = row.iter().map(|&x| (x, Aabb::new([x, 0.0, 0.0], [x + 1.0; 3])));
    /// let tree = BvhTree::build(&row.collect::<Vec<_>>());
    /// let query = Aabb::new([0.2; 3], [0.8; 3]);
    /// let trace = tree.trace(|bounds| bounds.intersects(&query));
    /// assert_eq!(trace[0], (0, BvhVisit::Entered));
    /// // More than half of the tree is never looked at.
    /// assert!(2 * trace.len() < tree.nodes().len());
    /// ```
    pub fn trace(&self, mut hit: impl FnMut(&Aabb) -> bool) -> Vec<(usize, BvhVisit)> {
        let mut visits = Vec::new();
        let mut i = 0;
        while let Some(node) = self.nodes.get(i) {
            let visit = match (hit(&node.bounds), node.is_leaf()) {
                (false, _) => BvhVisit::Skipped,
                (true, false) => BvhVisit::Entered,
                (true, true) => BvhVisit::Leaf,
            };
            visits.push((i, visit));
            i = if visit == BvhVisit::Skipped {
                node.skip as usize
            } else {
                i + 1
            };
        }
        visits
    }

    /// Calls `visit` for every item whose AABB overlaps `query`.
    pub fn for_each_overlap(&self, query: &Aabb, mut visit: impl FnMut(T)) {
        let mut i = 0;
        while i < self.nodes.len() {
            let n = &self.nodes[i];
            if !n.bounds.intersects(query) {
                i = n.skip as usize;
                continue;
            }
            for (id, aabb) in self.leaf_items(n) {
                if aabb.intersects(query) {
                    visit(*id);
                }
            }
            i += 1;
        }
    }

    /// Returns items whose AABB overlaps `query`.
    ///
    /// # Examples
    ///
    /// ```
    /// use collision::{Aabb, BvhTree};
    /// let tree = BvhTree::build(&[
    ///     (0usize, Aabb::new([0.0; 3], [1.0; 3])),
    ///     (1usize, Aabb::new([5.0; 3], [6.0; 3])),
    /// ]);
    /// assert_eq!(tree.intersect_aabb(&Aabb::new([0.5; 3], [2.0; 3])), vec![0]);
    /// ```
    #[must_use]
    pub fn intersect_aabb(&self, query: &Aabb) -> Vec<T> {
        let mut out = Vec::new();
        self.for_each_overlap(query, |id| out.push(id));
        out
    }

    /// Calls `visit` once for every unordered pair of items whose AABBs overlap.
    ///
    /// Items are stored in depth-first order, so each item only has to look at what comes
    /// *after* it in the tree. That finds every pair exactly once without a visited set.
    pub fn for_each_pair(&self, mut visit: impl FnMut(T, T)) {
        for (leaf_idx, leaf) in self.nodes.iter().enumerate() {
            let end = (leaf.first + leaf.count) as usize;
            for k in leaf.first as usize..end {
                let (id, aabb) = &self.items[k];
                for (other, other_aabb) in &self.items[k + 1..end] {
                    if aabb.intersects(other_aabb) {
                        visit(*id, *other);
                    }
                }
                let mut i = leaf_idx + 1;
                while i < self.nodes.len() {
                    let n = &self.nodes[i];
                    if !n.bounds.intersects(aabb) {
                        i = n.skip as usize;
                        continue;
                    }
                    for (other, other_aabb) in self.leaf_items(n) {
                        if aabb.intersects(other_aabb) {
                            visit(*id, *other);
                        }
                    }
                    i += 1;
                }
            }
        }
    }

    /// Returns every unordered pair of items whose AABBs overlap.
    #[must_use]
    pub fn overlapping_pairs(&self) -> Vec<(T, T)> {
        let mut out = Vec::new();
        self.for_each_pair(|a, b| out.push((a, b)));
        out
    }

    /// Finds the closest hit along a ray, using `hit` for the exact item test.
    ///
    /// `hit(item)` returns the distance along the ray, or `None` for a miss. Subtrees that start
    /// beyond the best hit so far are skipped.
    ///
    /// # Examples
    ///
    /// ```
    /// use collision::{ray_aabb, Aabb, BvhTree};
    /// let boxes = [Aabb::new([0.0; 3], [1.0; 3]), Aabb::new([0.0, 0.0, 3.0], [1.0, 1.0, 4.0])];
    /// let tree = BvhTree::build(&[(0usize, boxes[0]), (1usize, boxes[1])]);
    /// let (o, d) = ([0.5, 0.5, 9.0], [0.0, 0.0, -1.0]);
    /// let (id, t) = tree.closest_hit(&o, &d, f32::INFINITY, |i| ray_aabb(&o, &d, &boxes[i])).unwrap();
    /// assert_eq!((id, t), (1, 5.0));
    /// ```
    pub fn closest_hit(
        &self,
        origin: &[f32; 3],
        dir: &[f32; 3],
        t_max: f32,
        mut hit: impl FnMut(T) -> Option<f32>,
    ) -> Option<(T, f32)> {
        let ray = SlabRay::new(origin, dir);
        let mut best_t = t_max;
        let mut best = None;
        let mut i = 0;
        while i < self.nodes.len() {
            let n = &self.nodes[i];
            if ray.entry(&n.bounds).is_none_or(|t| t > best_t) {
                i = n.skip as usize;
                continue;
            }
            for (id, aabb) in self.leaf_items(n) {
                if ray.entry(aabb).is_none_or(|t| t > best_t) {
                    continue;
                }
                if let Some(t) = hit(*id).filter(|t| *t <= best_t) {
                    best_t = t;
                    best = Some((*id, t));
                }
            }
            i += 1;
        }
        best
    }

    /// Returns items whose AABB intersects the frustum.
    #[must_use]
    pub fn intersect_frustum(&self, frustum: &Frustum) -> Vec<T> {
        self.intersect_frustum_iter(frustum).collect()
    }

    /// Returns an iterator over items whose AABB intersects the frustum (depth-first order).
    ///
    /// # Examples
    ///
    /// ```
    /// # use collision::{Aabb, BvhTree, Frustum};
    /// # use mathlib::cg::matrix4f_identity;
    /// let items = vec![(0u32, Aabb::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))];
    /// let tree = BvhTree::build(&items);
    /// let view_proj = matrix4f_identity();
    /// let frustum = Frustum::from_view_proj(&view_proj);
    /// let visible: Vec<u32> = tree.intersect_frustum_iter(&frustum).collect();
    /// ```
    #[must_use]
    pub fn intersect_frustum_iter<'a>(&'a self, frustum: &'a Frustum) -> BvhFrustumIter<'a, T> {
        BvhFrustumIter {
            frustum,
            cursor: Cursor::new(self),
        }
    }

    /// Returns items whose AABB is hit by the ray (origin + t*dir, t >= 0).
    #[must_use]
    pub fn intersect_ray(&self, origin: &[f32; 3], dir: &[f32; 3]) -> Vec<T> {
        self.intersect_ray_iter(origin, dir).collect()
    }

    /// Returns an iterator over items whose AABB is hit by the ray (depth-first order).
    ///
    /// # Examples
    ///
    /// ```
    /// # use collision::{Aabb, BvhTree};
    /// let items = vec![(0u32, Aabb::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))];
    /// let tree = BvhTree::build(&items);
    /// let origin = [0.5, 0.5, 2.0];
    /// let dir = [0.0, 0.0, -1.0];
    /// let first = tree.intersect_ray_iter(&origin, &dir).next();
    /// ```
    #[must_use]
    pub fn intersect_ray_iter<'a>(
        &'a self,
        origin: &[f32; 3],
        dir: &[f32; 3],
    ) -> BvhRayIter<'a, T> {
        BvhRayIter {
            ray: SlabRay::new(origin, dir),
            cursor: Cursor::new(self),
        }
    }

    #[inline]
    fn leaf_items(&self, n: &BvhNode) -> &[(T, Aabb)] {
        &self.items[n.first as usize..(n.first + n.count) as usize]
    }
}

/// Position of a depth-first traversal: the next node and the rest of the current leaf.
struct Cursor<'a, T> {
    nodes: &'a [BvhNode],
    items: &'a [(T, Aabb)],
    node: usize,
    leaf: std::slice::Iter<'a, (T, Aabb)>,
}

impl<'a, T: Copy> Cursor<'a, T> {
    fn new(tree: &'a BvhTree<T>) -> Self {
        Self {
            nodes: &tree.nodes,
            items: &tree.items,
            node: 0,
            leaf: [].iter(),
        }
    }

    /// Advances to the next item whose box and ancestors all pass `test`.
    fn next(&mut self, test: impl Fn(&Aabb) -> bool) -> Option<T> {
        loop {
            for (id, aabb) in self.leaf.by_ref() {
                if test(aabb) {
                    return Some(*id);
                }
            }
            let n = self.nodes.get(self.node)?;
            if test(&n.bounds) {
                self.leaf = self.items[n.first as usize..(n.first + n.count) as usize].iter();
                self.node += 1;
            } else {
                self.node = n.skip as usize;
            }
        }
    }
}

/// Iterator over items whose AABB is hit by a ray (depth-first order).
pub struct BvhRayIter<'a, T> {
    ray: SlabRay,
    cursor: Cursor<'a, T>,
}

impl<T: Copy> Iterator for BvhRayIter<'_, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        let ray = &self.ray;
        self.cursor.next(|aabb| ray.entry(aabb).is_some())
    }
}

/// Iterator over items whose AABB intersects a frustum (depth-first order).
pub struct BvhFrustumIter<'a, T> {
    frustum: &'a Frustum,
    cursor: Cursor<'a, T>,
}

impl<T: Copy> Iterator for BvhFrustumIter<'_, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        let frustum = self.frustum;
        self.cursor.next(|aabb| frustum.intersects_aabb(aabb))
    }
}

/// Ray with a precomputed reciprocal direction, so each box test needs no division.
struct SlabRay {
    origin: [f32; 3],
    inv_dir: [f32; 3],
    parallel: [bool; 3],
}

impl SlabRay {
    fn new(origin: &[f32; 3], dir: &[f32; 3]) -> Self {
        Self {
            origin: *origin,
            inv_dir: dir.map(|d| 1.0 / d),
            parallel: dir.map(|d| d.abs() < 1e-8),
        }
    }

    /// Distance at which the ray enters the box (0 when it starts inside), or `None` on a miss.
    #[inline]
    fn entry(&self, aabb: &Aabb) -> Option<f32> {
        let mut enter = 0.0_f32;
        let mut exit = f32::INFINITY;
        for axis in 0..3 {
            let o = self.origin[axis];
            if self.parallel[axis] {
                if o < aabb.min[axis] || o > aabb.max[axis] {
                    return None;
                }
                continue;
            }
            let t0 = (aabb.min[axis] - o) * self.inv_dir[axis];
            let t1 = (aabb.max[axis] - o) * self.inv_dir[axis];
            enter = enter.max(t0.min(t1));
            exit = exit.min(t0.max(t1));
        }
        (enter <= exit).then_some(enter)
    }
}

/// Chooses where to split `items`, reordering them in place. Returns a value in `1..len`.
type SplitFn<T> = fn(&mut [(T, Aabb)]) -> usize;

/// Appends the subtree for `items` to `out`. `first` is the global index of `items[0]`.
fn build_range<T: Copy + Send + Sync>(
    items: &mut [(T, Aabb)],
    first: u32,
    split: SplitFn<T>,
    out: &mut Vec<BvhNode>,
) {
    if items.len() <= LEAF_THRESHOLD {
        push_leaf(items, first, out);
        return;
    }
    let mid = split(items);
    let (left, right) = items.split_at_mut(mid);
    let right_first = first + mid as u32;
    let node = push_inner(first, out);

    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    if left.len() + right.len() >= PARALLEL_THRESHOLD {
        let build = |items: &mut [(T, Aabb)], first| {
            let mut nodes = Vec::with_capacity(items.len());
            build_range(items, first, split, &mut nodes);
            nodes
        };
        let (l, r) =
            mathlib::cpu::threads::join(|| build(left, first), || build(right, right_first));
        for part in [l, r] {
            let offset = out.len() as u32;
            out.extend(part.into_iter().map(|mut n| {
                n.skip += offset;
                n
            }));
        }
        finish_inner(node, out);
        return;
    }

    build_range(left, first, split, out);
    build_range(right, right_first, split, out);
    finish_inner(node, out);
}

fn build_morton<T>(items: &[(T, Aabb)], codes: &[u32], first: u32, out: &mut Vec<BvhNode>) {
    if items.len() <= LEAF_THRESHOLD {
        push_leaf(items, first, out);
        return;
    }
    let mid = split_morton(codes);
    let node = push_inner(first, out);
    build_morton(&items[..mid], &codes[..mid], first, out);
    build_morton(&items[mid..], &codes[mid..], first + mid as u32, out);
    finish_inner(node, out);
}

fn push_leaf<T>(items: &[(T, Aabb)], first: u32, out: &mut Vec<BvhNode>) {
    out.push(BvhNode {
        bounds: union_items(items),
        skip: out.len() as u32 + 1,
        first,
        count: items.len() as u32,
    });
}

/// Reserves an inner node; [`finish_inner`] fills it once both children exist.
fn push_inner(first: u32, out: &mut Vec<BvhNode>) -> usize {
    out.push(BvhNode {
        bounds: EMPTY,
        skip: 0,
        first,
        count: 0,
    });
    out.len() - 1
}

fn finish_inner(node: usize, out: &mut [BvhNode]) {
    let left = out[node + 1];
    out[node].bounds = left.bounds.union(&out[left.skip as usize].bounds);
    out[node].skip = out.len() as u32;
}

fn split_median<T>(items: &mut [(T, Aabb)]) -> usize {
    let axis = longest_axis(&centroid_bounds(items));
    let mid = items.len() / 2;
    items.select_nth_unstable_by(mid, |(_, a), (_, b)| {
        centroid2(a, axis).total_cmp(&centroid2(b, axis))
    });
    mid
}

fn split_sah<T>(items: &mut [(T, Aabb)]) -> usize {
    let cb = centroid_bounds(items);
    let bin_of = |aabb: &Aabb, axis: usize| {
        let range = cb.max[axis] - cb.min[axis];
        let u = (0.5 * centroid2(aabb, axis) - cb.min[axis]) / range;
        ((u * NUM_SAH_BINS as f32) as usize).min(NUM_SAH_BINS - 1)
    };
    // (cost, axis, first bin of the right side)
    let mut best: Option<(f32, usize, usize)> = None;
    for axis in 0..3 {
        if cb.max[axis] <= cb.min[axis] {
            continue;
        }
        let mut bins = [(EMPTY, 0usize); NUM_SAH_BINS];
        for (_, aabb) in items.iter() {
            let bin = &mut bins[bin_of(aabb, axis)];
            bin.0 = bin.0.union(aabb);
            bin.1 += 1;
        }
        // Sweep from the right once, then from the left, so each split costs O(1).
        let mut right = [(EMPTY, 0usize); NUM_SAH_BINS];
        let mut acc = (EMPTY, 0usize);
        for i in (1..NUM_SAH_BINS).rev() {
            acc = (acc.0.union(&bins[i].0), acc.1 + bins[i].1);
            right[i] = acc;
        }
        let mut left = (EMPTY, 0usize);
        for i in 1..NUM_SAH_BINS {
            left = (left.0.union(&bins[i - 1].0), left.1 + bins[i - 1].1);
            if left.1 == 0 || right[i].1 == 0 {
                continue;
            }
            let cost = surface_area(&left.0) * left.1 as f32
                + surface_area(&right[i].0) * right[i].1 as f32;
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, axis, i));
            }
        }
    }
    let Some((_, axis, bin)) = best else {
        return split_median(items); // all centroids coincide
    };
    let mut mid = 0;
    for i in 0..items.len() {
        if bin_of(&items[i].1, axis) < bin {
            items.swap(i, mid);
            mid += 1;
        }
    }
    mid
}

/// Splits sorted codes where their highest differing bit changes, or in half if all are equal.
fn split_morton(codes: &[u32]) -> usize {
    let (lo, hi) = (codes[0], codes[codes.len() - 1]);
    if lo == hi {
        return codes.len() / 2;
    }
    let bit = 31 - (lo ^ hi).leading_zeros();
    codes.partition_point(|c| (c >> bit) & 1 == 0)
}

const EMPTY: Aabb = Aabb::new([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);

/// Twice the centroid; the factor does not matter for comparisons.
#[inline]
fn centroid2(a: &Aabb, axis: usize) -> f32 {
    a.min[axis] + a.max[axis]
}

fn centroid_bounds<T>(items: &[(T, Aabb)]) -> Aabb {
    let mut out = EMPTY;
    for (_, a) in items {
        for axis in 0..3 {
            let c = 0.5 * centroid2(a, axis);
            out.min[axis] = out.min[axis].min(c);
            out.max[axis] = out.max[axis].max(c);
        }
    }
    out
}

fn union_items<T>(items: &[(T, Aabb)]) -> Aabb {
    items.iter().fold(EMPTY, |acc, (_, a)| acc.union(a))
}

fn longest_axis(bounds: &Aabb) -> usize {
    let d: [f32; 3] = std::array::from_fn(|i| bounds.max[i] - bounds.min[i]);
    if d[0] >= d[1] && d[0] >= d[2] {
        0
    } else if d[1] >= d[2] {
        1
    } else {
        2
    }
}

/// Surface area of a box. Flat boxes still have two faces, so only empty boxes return zero.
fn surface_area(a: &Aabb) -> f32 {
    let d: [f32; 3] = std::array::from_fn(|i| a.max[i] - a.min[i]);
    if d.iter().any(|&x| x < 0.0) {
        return 0.0;
    }
    2.0 * (d[0] * d[1] + d[0] * d[2] + d[1] * d[2])
}

#[cfg(test)]
mod tests {
    use super::{morton_code, spread_bits, surface_area, BvhBuildStrategy, BvhTree, BvhVisit};
    use crate::{Aabb, Frustum};
    use mathlib::cg::matrix4f_identity;

    const STRATEGIES: [BvhBuildStrategy; 3] = [
        BvhBuildStrategy::Median,
        BvhBuildStrategy::Sah,
        BvhBuildStrategy::Morton,
    ];

    /// Deterministic pseudo-random boxes in a 20³ volume.
    fn scatter(n: u32) -> Vec<(u32, Aabb)> {
        let mut seed = 0x9E37_79B9_u32;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        (0..n)
            .map(|i| {
                let p = [rnd() * 20.0, rnd() * 20.0, rnd() * 20.0];
                let s = 0.2 + rnd();
                (i, Aabb::new(p, [p[0] + s, p[1] + s, p[2] + s]))
            })
            .collect()
    }

    #[test]
    fn bvh_build_empty() {
        let tree: BvhTree<u32> = BvhTree::build(&[]);
        assert!(tree.nodes().is_empty());
        assert!(tree.bounds().is_none());
        assert!(tree.intersect_ray(&[0.0; 3], &[1.0, 0.0, 0.0]).is_empty());
        assert!(tree.overlapping_pairs().is_empty());
    }

    #[test]
    fn a_trace_finds_the_same_items_as_the_query() {
        let items = scatter(300);
        let query = Aabb::new([4.0; 3], [9.0; 3]);
        for strategy in STRATEGIES {
            let tree = BvhTree::build_with_strategy(&items, strategy);
            let trace = tree.trace(|bounds| bounds.intersects(&query));
            let leaves = trace.iter().filter(|(_, visit)| *visit == BvhVisit::Leaf);
            let mut found: Vec<u32> = leaves
                .flat_map(|(node, _)| tree.leaf_items(&tree.nodes[*node]))
                .filter(|(_, bounds)| bounds.intersects(&query))
                .map(|(id, _)| *id)
                .collect();
            let mut want = tree.intersect_aabb(&query);
            found.sort_unstable();
            want.sort_unstable();
            assert_eq!(found, want, "{strategy:?}");
            assert_eq!(tree.trace(|_| false), [(0, BvhVisit::Skipped)]);
            assert_eq!(tree.trace(|_| true).len(), tree.nodes.len());
        }
    }

    #[test]
    fn bvh_build_single() {
        let items = [(0u32, Aabb::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))];
        let tree = BvhTree::build(&items);
        assert_eq!(tree.nodes().len(), 1);
        assert!(tree.nodes()[0].is_leaf());
        assert_eq!(tree.items(), &items);
    }

    #[test]
    fn every_parent_contains_its_children() {
        for strategy in STRATEGIES {
            let tree = BvhTree::build_with_strategy(&scatter(500), strategy);
            let mut leaf_items = 0;
            for (i, n) in tree.nodes().iter().enumerate() {
                leaf_items += n.count;
                let Some((l, r)) = tree.children(i) else {
                    continue;
                };
                for c in [l, r] {
                    let b = tree.nodes()[c].bounds;
                    assert_eq!(n.bounds.union(&b), n.bounds, "{strategy:?} node {i}");
                }
                assert_eq!(tree.nodes()[r].skip, n.skip);
            }
            assert_eq!(leaf_items, 500);
        }
    }

    #[test]
    fn queries_match_brute_force() {
        let items = scatter(400);
        let query = Aabb::new([5.0; 3], [9.0; 3]);
        let mut expected: Vec<u32> = items
            .iter()
            .filter(|(_, a)| a.intersects(&query))
            .map(|(i, _)| *i)
            .collect();
        expected.sort_unstable();
        let mut pairs = Vec::new();
        for (k, (i, a)) in items.iter().enumerate() {
            for (j, b) in &items[k + 1..] {
                if a.intersects(b) {
                    pairs.push((*i, *j));
                }
            }
        }
        assert!(!expected.is_empty() && !pairs.is_empty());
        for strategy in STRATEGIES {
            let tree = BvhTree::build_with_strategy(&items, strategy);
            let mut got = tree.intersect_aabb(&query);
            got.sort_unstable();
            assert_eq!(got, expected, "{strategy:?}");
            let mut got: Vec<_> = tree
                .overlapping_pairs()
                .into_iter()
                .map(|(a, b)| (a.min(b), a.max(b)))
                .collect();
            got.sort_unstable();
            assert_eq!(got, pairs, "{strategy:?}");
        }
    }

    #[test]
    fn refit_follows_moving_items() {
        let items = scatter(200);
        let mut tree = BvhTree::build(&items);
        let moved: Vec<Aabb> = items
            .iter()
            .map(|(i, a)| {
                let d = (*i as f32 * 0.37).sin();
                Aabb::new(a.min.map(|x| x + d), a.max.map(|x| x + d))
            })
            .collect();
        tree.refit(|i| moved[*i as usize]);
        let query = Aabb::new([3.0; 3], [8.0; 3]);
        let mut got = tree.intersect_aabb(&query);
        got.sort_unstable();
        let expected: Vec<u32> = (0..200)
            .filter(|i| moved[*i as usize].intersects(&query))
            .collect();
        assert_eq!(got, expected);
    }

    #[test]
    fn identical_boxes_do_not_recurse_forever() {
        let items: Vec<_> = (0..64u32)
            .map(|i| (i, Aabb::new([1.0; 3], [2.0; 3])))
            .collect();
        for strategy in STRATEGIES {
            let tree = BvhTree::build_with_strategy(&items, strategy);
            assert_eq!(tree.overlapping_pairs().len(), 64 * 63 / 2);
        }
    }

    #[test]
    fn morton_spread_keeps_every_bit() {
        assert_eq!(spread_bits(0b11_1111_1111), 0x0924_9249);
        assert_eq!(spread_bits(0b101), 0b100_0001);
        let unit = Aabb::new([0.0; 3], [1.0; 3]);
        let near = morton_code([0.1, 0.1, 0.1], &unit) ^ morton_code([0.101, 0.1, 0.1], &unit);
        let far = morton_code([0.1, 0.1, 0.1], &unit) ^ morton_code([0.9, 0.1, 0.1], &unit);
        assert!(near < far);
    }

    #[test]
    fn flat_boxes_have_area() {
        let a = Aabb::new([0.0; 3], [2.0, 0.0, 3.0]);
        assert_eq!(surface_area(&a), 12.0);
    }

    #[test]
    fn bvh_intersect_ray() {
        let items = [
            (0u32, Aabb::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])),
            (1u32, Aabb::new([2.0, 0.0, 0.0], [3.0, 1.0, 1.0])),
        ];
        let tree = BvhTree::build(&items);
        let origin = [0.5, 0.5, 2.0];
        let dir = [0.0, 0.0, -1.0];
        let hit = tree.intersect_ray(&origin, &dir);
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0], 0);
    }

    #[test]
    fn bvh_intersect_frustum() {
        let items = [
            (0u32, Aabb::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])),
            (
                1u32,
                Aabb::new([100.0, 100.0, 100.0], [101.0, 101.0, 101.0]),
            ),
        ];
        let tree = BvhTree::build(&items);
        let view_proj = matrix4f_identity();
        let frustum = Frustum::from_view_proj(&view_proj);
        let visible = tree.intersect_frustum(&frustum);
        assert!(!visible.is_empty());
    }

    #[test]
    fn bvh_intersect_ray_empty() {
        let items = [
            (0u32, Aabb::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])),
            (1u32, Aabb::new([2.0, 0.0, 0.0], [3.0, 1.0, 1.0])),
        ];
        let tree = BvhTree::build(&items);
        let origin = [5.0, 5.0, 5.0];
        let dir = [1.0, 0.0, 0.0];
        let hit = tree.intersect_ray(&origin, &dir);
        assert!(hit.is_empty());
    }

    #[test]
    fn bvh_intersect_frustum_empty() {
        let items = [
            (0u32, Aabb::new([10.0, 10.0, 10.0], [11.0, 11.0, 11.0])),
            (1u32, Aabb::new([20.0, 20.0, 20.0], [21.0, 21.0, 21.0])),
        ];
        let tree = BvhTree::build(&items);
        let view_proj = matrix4f_identity();
        let frustum = Frustum::from_view_proj(&view_proj);
        let visible = tree.intersect_frustum(&frustum);
        assert!(visible.is_empty());
    }
}
