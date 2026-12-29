//! Zero-dependency hierarchical multigrid spatial-hash broadphase vs BVH and brute force.

use std::collections::{BTreeMap, BTreeSet};

/// Dynamic 2D axis-aligned bounding box.
#[derive(Debug, Clone, Copy)]
pub struct BroadBox {
    /// Center `[x, y]`.
    pub pos: [f64; 2],
    /// Velocity `[vx, vy]`.
    pub vel: [f64; 2],
    /// Half-extents `[hx, hy]`.
    pub half: [f64; 2],
    /// Assigned multigrid hierarchy level (`0` = fine, `1` = mid, `2` = coarse).
    pub level: usize,
}

impl BroadBox {
    /// True if two AABBs overlap.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        (self.pos[0] - other.pos[0]).abs() <= (self.half[0] + other.half[0])
            && (self.pos[1] - other.pos[1]).abs() <= (self.half[1] + other.half[1])
    }

    fn min_x(&self) -> f64 {
        self.pos[0] - self.half[0]
    }
    fn max_x(&self) -> f64 {
        self.pos[0] + self.half[0]
    }
    fn min_y(&self) -> f64 {
        self.pos[1] - self.half[1]
    }
    fn max_y(&self) -> f64 {
        self.pos[1] + self.half[1]
    }
}

/// Performance & accuracy comparison snapshot.
#[derive(Debug, Clone)]
pub struct BroadphaseReport {
    /// Overlapping pairs found by multigrid (sorted `(i, j)` with `i < j`).
    pub pairs: Vec<(usize, usize)>,
    /// Cell/pair probes executed by multigrid.
    pub multigrid_probes: usize,
    /// Node/leaf visits executed by flat BVH.
    pub bvh_visits: usize,
    /// Exact pair checks required by brute force (`n*(n-1)/2`).
    pub brute_checks: usize,
    /// True if multigrid and BVH agree exactly with brute force.
    pub exact_match: bool,
}

/// Dynamic mixed-size broadphase arena comparing multigrid hashing against BVH and brute force.
#[derive(Debug, Clone)]
pub struct MultigridArena {
    /// Active boxes inside `[0, 10]^2`.
    pub boxes: Vec<BroadBox>,
    /// Finest grid cell size (levels double: `base`, `2*base`, `4*base`).
    pub base_cell: f64,
}

impl MultigridArena {
    /// Generates a preset arena (`"mixed-sizes"`, `"uniform"`, or `"clusters"`).
    #[must_use]
    pub fn preset(name: &str) -> Self {
        let base_cell = 0.65;
        let mut seed = 0xCAFE_BABE_u64;
        let mut rand = || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1_u64 << 31) as f64
        };
        let count = 36usize;
        let mut boxes = Vec::with_capacity(count);
        for i in 0..count {
            let half = match name {
                "uniform" => 0.22,
                "clusters" => {
                    if i.is_multiple_of(12) {
                        0.62
                    } else {
                        0.16
                    }
                }
                _ => {
                    if i < 3 {
                        0.95
                    } else if i < 10 {
                        0.45
                    } else {
                        0.15 + 0.08 * rand()
                    }
                }
            };
            let pos = if name == "clusters" {
                let cluster = (i / 12) as f64;
                let cx = 2.2 + cluster * 2.8;
                let cy = 3.0 + (cluster % 2.0) * 3.8;
                [
                    (cx + (rand() - 0.5) * 1.8).clamp(half, 10.0 - half),
                    (cy + (rand() - 0.5) * 1.8).clamp(half, 10.0 - half),
                ]
            } else {
                [
                    half + rand() * (10.0 - 2.0 * half),
                    half + rand() * (10.0 - 2.0 * half),
                ]
            };
            let vel = [(rand() - 0.5) * 1.8, (rand() - 0.5) * 1.8];
            let level = level_for(half, base_cell);
            boxes.push(BroadBox {
                pos,
                vel,
                half: [half, half],
                level,
            });
        }
        Self { boxes, base_cell }
    }

    /// Moves boxes with wall bounces.
    pub fn step(&mut self, dt: f64) {
        let h = dt.clamp(0.002, 0.05);
        for b in &mut self.boxes {
            b.pos[0] += b.vel[0] * h;
            b.pos[1] += b.vel[1] * h;
            if b.pos[0] < b.half[0] {
                b.pos[0] = b.half[0];
                b.vel[0] = b.vel[0].abs();
            } else if b.pos[0] > 10.0 - b.half[0] {
                b.pos[0] = 10.0 - b.half[0];
                b.vel[0] = -b.vel[0].abs();
            }
            if b.pos[1] < b.half[1] {
                b.pos[1] = b.half[1];
                b.vel[1] = b.vel[1].abs();
            } else if b.pos[1] > 10.0 - b.half[1] {
                b.pos[1] = 10.0 - b.half[1];
                b.vel[1] = -b.vel[1].abs();
            }
        }
    }

    /// Runs multigrid, simple flat BVH, and brute force and compares exact overlap pairs.
    #[must_use]
    pub fn evaluate(&self) -> BroadphaseReport {
        let n = self.boxes.len();
        let brute_checks = n * n.saturating_sub(1) / 2;

        // 1. Exact brute force ground truth.
        let mut brute_pairs = BTreeSet::new();
        for i in 0..n {
            for j in (i + 1)..n {
                if self.boxes[i].overlaps(&self.boxes[j]) {
                    brute_pairs.insert((i, j));
                }
            }
        }

        // 2. Hierarchical multigrid spatial hash (3 levels: 1x, 2x, 4x base_cell).
        let mut grids: [BTreeMap<(i32, i32), Vec<usize>>; 3] =
            [BTreeMap::new(), BTreeMap::new(), BTreeMap::new()];
        for (idx, b) in self.boxes.iter().enumerate() {
            let cs = self.base_cell * (1_u32 << b.level) as f64;
            let gx = (b.pos[0] / cs).floor() as i32;
            let gy = (b.pos[1] / cs).floor() as i32;
            grids[b.level].entry((gx, gy)).or_default().push(idx);
        }

        let mut mg_pairs = BTreeSet::new();
        let mut mg_probes = 0usize;
        for (i, bi) in self.boxes.iter().enumerate() {
            // Check current level and coarser levels so each box checks only its local 3x3 neighborhood.
            for (lvl, grid) in grids.iter().enumerate().skip(bi.level) {
                let cs = self.base_cell * (1_u32 << lvl) as f64;
                let gx0 = (bi.min_x() / cs).floor() as i32;
                let gx1 = (bi.max_x() / cs).floor() as i32;
                let gy0 = (bi.min_y() / cs).floor() as i32;
                let gy1 = (bi.max_y() / cs).floor() as i32;
                for gy in (gy0 - 1)..=(gy1 + 1) {
                    for gx in (gx0 - 1)..=(gx1 + 1) {
                        if let Some(bucket) = grid.get(&(gx, gy)) {
                            for &j in bucket {
                                if j == i {
                                    continue;
                                }
                                let pair = if i < j { (i, j) } else { (j, i) };
                                if pair.0 == i || lvl > bi.level {
                                    mg_probes += 1;
                                    if bi.overlaps(&self.boxes[j]) {
                                        mg_pairs.insert(pair);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3. Simple top-down median BVH query counter.
        let indices: Vec<usize> = (0..n).collect();
        let bvh = build_bvh(&self.boxes, &indices);
        let mut bvh_pairs = BTreeSet::new();
        let mut bvh_visits = 0usize;
        for i in 0..n {
            query_bvh(&bvh, &self.boxes, i, &mut bvh_visits, &mut bvh_pairs);
        }

        let exact_match = mg_pairs == brute_pairs && bvh_pairs == brute_pairs;
        BroadphaseReport {
            pairs: mg_pairs.into_iter().collect(),
            multigrid_probes: mg_probes,
            bvh_visits,
            brute_checks,
            exact_match,
        }
    }
}

fn level_for(half: f64, base_cell: f64) -> usize {
    let diam = half * 2.0;
    if diam <= base_cell {
        0
    } else if diam <= base_cell * 2.0 {
        1
    } else {
        2
    }
}

struct BvhNode {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    leaf: Option<usize>,
    left: Option<Box<BvhNode>>,
    right: Option<Box<BvhNode>>,
}

fn build_bvh(boxes: &[BroadBox], indices: &[usize]) -> BvhNode {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &idx in indices {
        let b = &boxes[idx];
        min_x = min_x.min(b.min_x());
        max_x = max_x.max(b.max_x());
        min_y = min_y.min(b.min_y());
        max_y = max_y.max(b.max_y());
    }
    if indices.len() == 1 {
        return BvhNode {
            min_x,
            max_x,
            min_y,
            max_y,
            leaf: Some(indices[0]),
            left: None,
            right: None,
        };
    }
    let mut sorted = indices.to_vec();
    if (max_x - min_x) >= (max_y - min_y) {
        sorted.sort_by(|&a, &b| boxes[a].pos[0].total_cmp(&boxes[b].pos[0]));
    } else {
        sorted.sort_by(|&a, &b| boxes[a].pos[1].total_cmp(&boxes[b].pos[1]));
    }
    let mid = sorted.len() / 2;
    BvhNode {
        min_x,
        max_x,
        min_y,
        max_y,
        leaf: None,
        left: Some(Box::new(build_bvh(boxes, &sorted[..mid]))),
        right: Some(Box::new(build_bvh(boxes, &sorted[mid..]))),
    }
}

fn query_bvh(
    node: &BvhNode,
    boxes: &[BroadBox],
    i: usize,
    visits: &mut usize,
    out: &mut BTreeSet<(usize, usize)>,
) {
    *visits += 1;
    let b = &boxes[i];
    if b.max_x() < node.min_x
        || b.min_x() > node.max_x
        || b.max_y() < node.min_y
        || b.min_y() > node.max_y
    {
        return;
    }
    if let Some(j) = node.leaf {
        if j > i && b.overlaps(&boxes[j]) {
            out.insert((i, j));
        }
        return;
    }
    if let Some(ref l) = node.left {
        query_bvh(l, boxes, i, visits, out);
    }
    if let Some(ref r) = node.right {
        query_bvh(r, boxes, i, visits, out);
    }
}
