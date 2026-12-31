//! Takes a solid with dents and holes apart into convex pieces, in the way of V-HACD (Mamou, 2016).
//!
//! Voxels tell where the solid is and where air is. A hull that catches air is cut along a layer of
//! voxels, at the place where the two new hulls are smallest together. At the end, pieces whose
//! common hull is hardly larger than both of them are joined again. If the pieces after the first
//! cuts were better than that, they come back.
//!
//! The hulls come from the triangles and not from the voxels, so a convex solid stays as it is.

use crate::hash::FastMap;
use crate::vec3::{area_normal, lerp, V3};
use crate::{flood_fill, GeometryError, InsideTest, TriMesh, VoxelGrid};
use collision::Polyhedron;

/// How much an uneven cut costs, as a share of the difference. A single cut through a ring never
/// makes the hulls smaller, and this makes it go through the middle.
const BALANCE: f32 = 0.05;
/// How much it costs to cut across a short side.
const LENGTH: f32 = 0.05;
/// How far a point may stay outside of a hull, in voxels. Hulls that are only compared are coarser.
const EXACT: f32 = 0.02;
const ROUGH: f32 = 0.1;

/// What [`convex_pieces`] aims for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConvexSettings {
    /// Most pieces.
    pub most: usize,
    /// How much air a piece may catch, as a share of the hull around the whole solid.
    pub air: f32,
    /// Voxels along the longest side. A dent that is narrower than one of them can be missed.
    pub cells: usize,
}

impl Default for ConvexSettings {
    fn default() -> Self {
        Self {
            most: 16,
            air: 0.01,
            cells: 32,
        }
    }
}

/// One convex piece of a solid.
#[derive(Clone, Debug)]
pub struct ConvexPiece {
    /// The piece.
    pub hull: Polyhedron,
    /// Volume of the hull.
    pub volume: f32,
    /// Number of voxels in the hull that are not in the solid.
    pub air: usize,
    /// Every piece gets a new number, so one that changes gets another.
    pub id: usize,
    /// What is inside. Joined pieces are not cut again and have none.
    region: Option<Region>,
}

impl ConvexPiece {
    /// The surface of the piece.
    #[must_use]
    pub fn mesh(&self) -> TriMesh {
        let fan = |c: &[u32]| {
            (2..c.len())
                .map(|k| [c[0], c[k - 1], c[k]])
                .collect::<Vec<_>>()
        };
        TriMesh {
            positions: self.hull.vertices().to_vec(),
            indices: self.hull.faces().flat_map(|f| fan(f.corners)).collect(),
            normals: None,
        }
    }
}

/// The part of the surface in a box of voxels, from the corner `low` up to and without `high`.
#[derive(Clone, Debug)]
struct Region {
    low: [usize; 3],
    high: [usize; 3],
    surface: Vec<Vec<V3>>,
    /// The corners and the sides of these polygons, each only once.
    points: Vec<V3>,
    edges: Vec<[u32; 2]>,
}

impl Region {
    fn new(low: [usize; 3], high: [usize; 3], surface: Vec<Vec<V3>>) -> Self {
        let mut seen: FastMap<[u32; 3], u32> = FastMap::default();
        let mut points = Vec::new();
        let mut edges = Vec::new();
        let mut number = |p: V3| {
            *seen.entry(p.map(f32::to_bits)).or_insert_with(|| {
                points.push(p);
                points.len() as u32 - 1
            })
        };
        for polygon in &surface {
            let mut last = number(polygon[polygon.len() - 1]);
            for p in polygon {
                let next = number(*p);
                edges.push([last.min(next), last.max(next)]);
                last = next;
            }
        }
        edges.sort_unstable();
        edges.dedup();
        Self {
            low,
            high,
            surface,
            points,
            edges,
        }
    }

    /// The box behind (0) or in front of (1) a plane.
    fn half(&self, axis: usize, layer: usize, side: usize) -> ([usize; 3], [usize; 3]) {
        let (mut low, mut high) = (self.low, self.high);
        if side == 0 {
            high[axis] = layer;
        } else {
            low[axis] = layer;
        }
        (low, high)
    }
}

/// A plane between two layers of voxels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConvexCut {
    /// 0, 1 or 2 for a plane across x, y or z.
    pub axis: usize,
    /// Where it is on this axis.
    pub at: f32,
    /// Volume of the hulls on both sides together.
    pub volume: f32,
    /// The volume, and a little more for an uneven cut. The lowest cost wins.
    pub cost: f32,
    layer: usize,
}

/// A solid that is taken apart step by step. [`convex_pieces`] takes all steps at once.
///
/// # Examples
///
/// ```
/// use geometry::{convex::ConvexDecomposition, ConvexSettings, TriMesh};
/// let ring = TriMesh::torus(1.0, 0.25, 48, 16);
/// let mut parts = ConvexDecomposition::new(&ring, &ConvexSettings::default())?;
/// assert_eq!(parts.pieces().len(), 1);
/// while parts.cut().is_some() {}
/// while parts.join().is_some() {}
/// assert!(parts.pieces().len() > 4);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
#[derive(Clone, Debug)]
pub struct ConvexDecomposition {
    grid: VoxelGrid,
    inside: InsideTest,
    settings: ConvexSettings,
    /// For each row of voxels, how many of its first ones are air.
    air: Vec<u32>,
    /// Volume that a piece may have too much.
    allowed: f32,
    pieces: Vec<ConvexPiece>,
    /// The pieces when there were exactly as many as allowed.
    first: Option<Vec<ConvexPiece>>,
    /// How many pieces there have been so far.
    made: usize,
    /// How much larger the common hull of two pieces is than both of them, by their numbers.
    gaps: FastMap<[usize; 2], f32>,
}

/// Takes a closed mesh apart into convex pieces that cover it together.
///
/// # Errors
/// Returns `GeometryError::NonManifold` if the mesh is not closed, `EmptyInput` or
/// `DegenerateMesh` if it has no volume, and `InvalidParameter` for settings out of range.
///
/// # Examples
///
/// ```
/// use geometry::{convex_pieces, ConvexSettings, TriMesh};
/// let settings = ConvexSettings::default();
/// assert_eq!(convex_pieces(&TriMesh::icosphere(1.0, 3), &settings)?.len(), 1);
/// assert!(convex_pieces(&TriMesh::torus(1.0, 0.25, 48, 16), &settings)?.len() > 4);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
pub fn convex_pieces(
    mesh: &TriMesh,
    settings: &ConvexSettings,
) -> Result<Vec<ConvexPiece>, GeometryError> {
    let mut parts = ConvexDecomposition::new(mesh, settings)?;
    while parts.cut().is_some() {}
    while parts.join().is_some() {}
    parts.settle();
    Ok(parts.pieces)
}

impl ConvexDecomposition {
    /// Starts with the hull around the whole solid.
    ///
    /// # Errors
    /// See [`convex_pieces`].
    pub fn new(mesh: &TriMesh, settings: &ConvexSettings) -> Result<Self, GeometryError> {
        let ConvexSettings { most, air, cells } = *settings;
        if most == 0 || !(0.0..=1.0).contains(&air) || !(2..=200).contains(&cells) {
            return Err(GeometryError::InvalidParameter(
                "convex pieces need at least one piece, a share of air from 0 to 1, and 2 to 200 \
                 voxels along a side"
                    .to_string(),
            ));
        }
        let bounds = mesh.bounds().ok_or(GeometryError::EmptyInput)?;
        if !mesh.is_closed() {
            return Err(GeometryError::NonManifold(
                "only a closed mesh has an inside".to_string(),
            ));
        }
        let size = [0, 1, 2].map(|k| bounds.max[k] - bounds.min[k]);
        let cube = size.into_iter().fold(0.0, f32::max) / cells as f32;
        let high = size.map(|s| ((s / cube - 1e-3).ceil() as usize).max(1));
        let inside = InsideTest::new(mesh);
        let mut grid = VoxelGrid::new(high[0], high[1], high[2], bounds.min, cube)?;
        for (j, k) in (0..high[2]).flat_map(|k| (0..high[1]).map(move |j| (j, k))) {
            let [_, y, z] = grid.voxel_center(0, j, k);
            for part in inside.stretches([y, z].map(f64::from)) {
                let [start, end] = part.range.map(|x| first_after(&grid, x as f32, 0));
                (start..end).for_each(|i| grid.set(i, j, k, true));
            }
        }
        flood_fill(&mut grid);

        let mut air = Vec::with_capacity((grid.nx + 1) * grid.ny * grid.nz);
        for row in grid.cells.chunks(grid.nx) {
            let mut count = 0;
            air.push(count);
            air.extend(row.iter().map(|solid| {
                count += u32::from(!solid);
                count
            }));
        }
        let mut parts = Self {
            grid,
            inside,
            settings: *settings,
            air,
            allowed: 0.0,
            pieces: Vec::new(),
            first: None,
            made: 0,
            gaps: FastMap::default(),
        };
        let surface = (0..mesh.num_triangles()).map(|i| mesh.triangle(i).to_vec());
        let region = Region::new([0; 3], high, surface.collect());
        let hull = parts
            .hull(&region.points, EXACT)
            .ok_or_else(|| GeometryError::DegenerateMesh("the mesh is flat".to_string()))?;
        let whole = parts.piece(hull, Some(region));
        parts.allowed = settings.air * whole.volume;
        parts.pieces.push(whole);
        Ok(parts)
    }

    /// The pieces so far.
    #[must_use]
    pub fn pieces(&self) -> &[ConvexPiece] {
        &self.pieces
    }

    /// The voxels, with everything solid that no flood from outside can reach.
    #[must_use]
    pub fn voxels(&self) -> &VoxelGrid {
        &self.grid
    }

    /// Middles of all voxels in the hull of a piece that are not in the solid.
    #[must_use]
    pub fn air_in(&self, hull: &Polyhedron) -> Vec<[f32; 3]> {
        let g = &self.grid;
        let rows = self.rows(hull).flat_map(|([j, k], range)| {
            let empty = move |i: &usize| !g.get(*i, j, k);
            range.filter(empty).map(move |i| g.voxel_center(i, j, k))
        });
        rows.collect()
    }

    /// Cuts the piece with the most air at the best place and returns the cut. The part behind the
    /// plane keeps the place in the list, and the part in front of it comes last.
    ///
    /// `None` if no piece has too much air, or if there are twice as many pieces as allowed.
    /// [`join`](Self::join) brings the number down again.
    pub fn cut(&mut self) -> Option<ConvexCut> {
        if self.settings.most == 1 || self.pieces.len() >= 2 * self.settings.most {
            return None;
        }
        let most_air = self.most_air();
        let mut open: Vec<usize> = (0..self.pieces.len())
            .filter(|&i| self.pieces[i].region.is_some() && self.pieces[i].air as f32 > most_air)
            .collect();
        open.sort_by_key(|&i| std::cmp::Reverse(self.pieces[i].air));
        let cut = open.into_iter().find_map(|i| {
            let best = self.best_cut(self.pieces[i].region.as_ref()?)?;
            self.cut_at(i, &best).then_some(best)
        });
        if self.pieces.len() == self.settings.most {
            self.first = Some(self.pieces.clone());
        }
        cut
    }

    /// All planes that divide a piece, with their costs. Joined pieces have none.
    #[must_use]
    pub fn cuts(&self, piece: usize) -> Vec<ConvexCut> {
        let Some(region) = self.pieces.get(piece).and_then(|p| p.region.as_ref()) else {
            return Vec::new();
        };
        let solid = self.solid_behind(region);
        let all = (0..3).flat_map(|k| (region.low[k] + 1..region.high[k]).map(move |n| (k, n)));
        all.filter_map(|(axis, layer)| self.weigh(region, &solid, axis, layer))
            .collect()
    }

    /// The cut with the lowest cost. On each axis it looks at a few planes first, and then at all
    /// planes around the best of them.
    fn best_cut(&self, region: &Region) -> Option<ConvexCut> {
        let solid = self.solid_behind(region);
        let best = |axis: usize, layers: &mut dyn Iterator<Item = usize>| {
            layers
                .filter_map(|layer| self.weigh(region, &solid, axis, layer))
                .min_by(|a, b| a.cost.total_cmp(&b.cost))
        };
        let of_axis = |axis: usize| {
            let (first, end) = (region.low[axis] + 1, region.high[axis]);
            let step = ((end - first) / 8).max(1);
            let rough = best(axis, &mut (first..end).step_by(step))?;
            let near = first.max(rough.layer + 1 - step)..end.min(rough.layer + step);
            best(axis, &mut near.into_iter())
        };
        let found = (0..3).filter_map(of_axis);
        found.min_by(|a, b| a.cost.total_cmp(&b.cost))
    }

    /// For each axis, the solid voxels in the first layers of a box: in none, in one, and so on.
    fn solid_behind(&self, region: &Region) -> [Vec<u32>; 3] {
        let Region { low, high, .. } = region;
        let mut layers = [0, 1, 2].map(|k| vec![0; high[k] - low[k] + 1]);
        for k in low[2]..high[2] {
            for j in low[1]..high[1] {
                for i in (low[0]..high[0]).filter(|&i| self.grid.get(i, j, k)) {
                    layers[0][i - low[0] + 1] += 1;
                    layers[1][j - low[1] + 1] += 1;
                    layers[2][k - low[2] + 1] += 1;
                }
            }
        }
        for layers in &mut layers {
            (1..layers.len()).for_each(|n| layers[n] += layers[n - 1]);
        }
        layers
    }

    fn weigh(
        &self,
        region: &Region,
        solid: &[Vec<u32>; 3],
        axis: usize,
        layer: usize,
    ) -> Option<ConvexCut> {
        let [Some(a), Some(b)] = self.hulls(region, axis, layer, ROUGH) else {
            return None;
        };
        let volume = a.mass_properties().volume + b.mass_properties().volume;
        let cube = self.grid.cell_size.powi(3);
        let length = |k: usize| (region.high[k] - region.low[k]) as f32;
        let short = 1.0 - length(axis) / length(0).max(length(1)).max(length(2));
        let all = *solid[axis].last()? as f32 * cube;
        let behind = solid[axis][layer - region.low[axis]] as f32 * cube;
        Some(ConvexCut {
            axis,
            at: self.plane(axis, layer),
            volume,
            cost: volume + BALANCE * (2.0 * behind - all).abs() + LENGTH * short * all,
            layer,
        })
    }

    /// Cuts a piece at one of its [`cuts`](Self::cuts). `false` if it is none of them.
    pub fn cut_at(&mut self, piece: usize, cut: &ConvexCut) -> bool {
        let (axis, layer) = (cut.axis, cut.layer);
        let region = self.pieces.get(piece).and_then(|p| p.region.as_ref());
        let fits = |r: &&Region| axis < 3 && r.low[axis] < layer && layer < r.high[axis];
        let Some(region) = region.filter(fits) else {
            return false;
        };
        let mut surfaces = [Vec::new(), Vec::new()];
        for polygon in &region.surface {
            let mut parts = [Vec::new(), Vec::new()];
            self.divide(polygon, axis, layer, |side, p| parts[side].push(p));
            for (surface, part) in surfaces.iter_mut().zip(parts) {
                if !part.is_empty() {
                    surface.push(part);
                }
            }
        }
        let [Some(behind), Some(front)] = self.hulls(region, axis, layer, EXACT) else {
            return false;
        };
        let boxes = [0, 1].map(|side| region.half(axis, layer, side));
        let [below, above] = surfaces;
        let behind = self.piece(behind, Some(Region::new(boxes[0].0, boxes[0].1, below)));
        let front = self.piece(front, Some(Region::new(boxes[1].0, boxes[1].1, above)));
        self.pieces[piece] = behind;
        self.pieces.push(front);
        true
    }

    /// Joins the two pieces whose common hull is the least larger than both of them. Returns their
    /// places before that. The first one keeps its place, and the last piece takes the other place.
    ///
    /// `None` if there are few enough pieces and even this pair would catch too much air.
    pub fn join(&mut self) -> Option<[usize; 2]> {
        let count = self.pieces.len();
        let mut best = (f32::INFINITY, [0; 2]);
        for (a, p) in self.pieces.iter().enumerate() {
            for (b, q) in self.pieces.iter().enumerate().skip(a + 1) {
                let key = [p.id.min(q.id), p.id.max(q.id)];
                let gap = self.gaps.get(&key).copied().unwrap_or_else(|| {
                    let both = self.common_hull(p, q);
                    both.map_or(f32::INFINITY, |hull| {
                        hull.mass_properties().volume - p.volume - q.volume
                    })
                });
                self.gaps.insert(key, gap);
                if gap < best.0 {
                    best = (gap, [a, b]);
                }
            }
        }
        let (gap, [a, b]) = best;
        if gap == f32::INFINITY {
            return None;
        }
        let hull = self.common_hull(&self.pieces[a], &self.pieces[b])?;
        let both = self.piece(hull, None);
        let good = gap <= self.allowed && both.air as f32 <= self.most_air();
        if count <= self.settings.most && !good {
            return None;
        }
        self.pieces[a] = both;
        self.pieces.swap_remove(b);
        Some([a, b])
    }

    /// Goes back to the pieces before the extra cuts if they fit better than the joined ones. Call it
    /// after the last [`join`](Self::join). Returns whether it did.
    ///
    /// Each join only looks for the best next one, and that can end in a worse place.
    pub fn settle(&mut self) -> bool {
        let volume = |pieces: &[ConvexPiece]| pieces.iter().map(|p| p.volume).sum::<f32>();
        let full = self.pieces.len() == self.settings.most;
        match self.first.take() {
            Some(first) if full && volume(&first) < volume(&self.pieces) => {
                self.pieces = first;
                true
            }
            _ => false,
        }
    }

    fn common_hull(&self, a: &ConvexPiece, b: &ConvexPiece) -> Option<Polyhedron> {
        self.hull(&[a.hull.vertices(), b.hull.vertices()].concat(), EXACT)
    }

    /// The air that a piece may have, in voxels.
    fn most_air(&self) -> f32 {
        self.allowed / self.grid.cell_size.powi(3)
    }

    fn plane(&self, axis: usize, layer: usize) -> f32 {
        self.grid.min[axis] + layer as f32 * self.grid.cell_size
    }

    fn hull(&self, points: &[V3], tolerance: f32) -> Option<Polyhedron> {
        Polyhedron::from_points(points, tolerance * self.grid.cell_size, usize::MAX)
    }

    fn piece(&mut self, hull: Polyhedron, region: Option<Region>) -> ConvexPiece {
        self.made += 1;
        let g = &self.grid;
        let count = |([j, k], range): ([usize; 2], std::ops::Range<usize>)| {
            let row = (g.nx + 1) * (j + k * g.ny);
            self.air[row + range.end] - self.air[row + range.start]
        };
        ConvexPiece {
            volume: hull.mass_properties().volume,
            air: self.rows(&hull).map(count).sum::<u32>() as usize,
            hull,
            id: self.made,
            region,
        }
    }

    /// For each row of voxels through a hull: its y and z, and the voxels with their middle inside.
    fn rows<'a>(
        &'a self,
        hull: &'a Polyhedron,
    ) -> impl Iterator<Item = ([usize; 2], std::ops::Range<usize>)> + 'a {
        let g = &self.grid;
        let reach = |axis: usize| {
            let all = hull.vertices().iter().map(|v| v[axis]);
            let (low, high) = all.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
            first_after(g, low, axis)..first_after(g, high, axis)
        };
        let columns = reach(1);
        reach(2)
            .flat_map(move |k| columns.clone().map(move |j| [j, k]))
            .filter_map(move |[j, k]| {
                let [_, y, z] = g.voxel_center(0, j, k);
                let (mut low, mut high) = (f32::NEG_INFINITY, f32::INFINITY);
                for plane in hull.faces().map(|f| f.plane) {
                    let [nx, ny, nz] = plane.normal;
                    let left = plane.offset - ny * y - nz * z;
                    if nx > 1e-6 {
                        high = high.min(left / nx);
                    } else if nx < -1e-6 {
                        low = low.max(left / nx);
                    } else if left < 0.0 {
                        return None;
                    }
                }
                let range = first_after(g, low, 0)..first_after(g, high, 0);
                (range.start < range.end).then_some(([j, k], range))
            })
    }

    /// Hands the corners of a polygon to the side of the plane that they are on: 0 behind it, 1 in
    /// front of it. Where the polygon crosses the plane, both sides get a new corner.
    fn divide(&self, polygon: &[V3], axis: usize, layer: usize, mut put: impl FnMut(usize, V3)) {
        let at = self.plane(axis, layer);
        let near = 1e-3 * self.grid.cell_size;
        let height = |p: &V3| {
            let h = p[axis] - at;
            if h.abs() <= near {
                0.0
            } else {
                h
            }
        };
        let (low, high) = polygon
            .iter()
            .map(height)
            .fold((0.0_f32, 0.0_f32), |(l, h), v| (l.min(v), h.max(v)));
        let mut touched = [low < 0.0, high > 0.0];
        if touched == [false; 2] {
            // It lies in the plane, so it belongs to the solid behind it.
            let normal = area_normal([polygon[0], polygon[1], polygon[2]]);
            touched[usize::from(normal[axis] < 0.0)] = true;
        }
        for side in (0..2).filter(|&s| touched[s]) {
            let sign = [-1.0, 1.0][side];
            for (i, p) in polygon.iter().enumerate() {
                let q = &polygon[(i + 1) % polygon.len()];
                let (h, next) = (sign * height(p), sign * height(q));
                if h >= 0.0 {
                    put(side, *p);
                }
                if h * next < 0.0 {
                    let mut middle = lerp(*p, *q, h / (h - next));
                    middle[axis] = at;
                    put(side, middle);
                }
            }
        }
    }

    /// Hulls of what is behind a plane and in front of it: the surface there, and the corners of the
    /// box that are inside of the solid.
    fn hulls(
        &self,
        region: &Region,
        axis: usize,
        layer: usize,
        tolerance: f32,
    ) -> [Option<Polyhedron>; 2] {
        let at = self.plane(axis, layer);
        let near = 1e-3 * self.grid.cell_size;
        let height = |p: &V3| p[axis] - at;
        let mut points = [Vec::new(), Vec::new()];
        for p in &region.points {
            if height(p).abs() > near {
                points[usize::from(height(p) > 0.0)].push(*p);
            }
        }
        for edge in &region.edges {
            let [p, q] = edge.map(|i| region.points[i as usize]);
            let (h, next) = (height(&p), height(&q));
            // A point in the plane belongs to the sides that its edges lead to.
            match (h.abs() <= near, next.abs() <= near) {
                (true, true) => {}
                (true, false) => points[usize::from(next > 0.0)].push(p),
                (false, true) => points[usize::from(h > 0.0)].push(q),
                (false, false) if h * next < 0.0 => {
                    let mut middle = lerp(p, q, h / (h - next));
                    middle[axis] = at;
                    points.iter_mut().for_each(|side| side.push(middle));
                }
                (false, false) => {}
            }
        }
        for (side, points) in points.iter_mut().enumerate() {
            let (low, high) = region.half(axis, layer, side);
            for corner in 0..8 {
                let upper = |k: usize| corner >> k & 1 == 1;
                let p = [0, 1, 2].map(|k| self.plane(k, if upper(k) { high[k] } else { low[k] }));
                let within = |k: usize| if upper(k) { p[k] - near } else { p[k] + near };
                if self.inside.contains([0, 1, 2].map(within)) {
                    points.push(p);
                }
            }
        }
        points.map(|points| self.hull(&points, tolerance))
    }
}

/// The first voxel on an axis whose middle is not before `x`.
fn first_after(g: &VoxelGrid, x: f32, axis: usize) -> usize {
    let layer = ((x - g.min[axis]) / g.cell_size - 0.5).ceil().max(0.0);
    (layer as usize).min([g.nx, g.ny, g.nz][axis])
}
