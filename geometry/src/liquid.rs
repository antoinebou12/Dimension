//! The surface of a liquid that is made of particles.
//!
//! Each place in a grid asks for the average position of the particles around it. It is inside of
//! the liquid if that average is close. Over a flat layer of particles the average is flat too, so
//! still water gets a smooth surface and not one of balls. A short blur takes away the rest of the
//! bumps, and marching cubes turns the grid into triangles. The time is the number of particles
//! times the few hundred corners around each one. Splashes that touch nothing get a grid of their own,
//! so one drop that flies away does not make the grid of the others coarse.
//!
//! After Zhu and Bridson, "Animating Sand as a Fluid" (2005).

use crate::voxel::polygonize;
use crate::TriMesh;
use mathlib::cpu::x4::f32x4;
use std::collections::BTreeMap;

type V3 = [f32; 3];

/// Reach of a particle, in spacings.
const REACH: f32 = 1.75;
/// Distance of the surface from the outer particles, in spacings.
const SKIN: f32 = 0.55;
/// Weight from which a place can be inside, and from which it fully counts. It keeps thin air
/// between two splashes empty, though the average position lies right there.
const ENOUGH: [f32; 2] = [0.35, 0.75];
/// Most corners of one grid. It gets coarser for a liquid that spreads far.
const MOST: usize = 2_000_000;

/// Turns particles into a surface. Keep one per liquid, because it reuses its memory.
///
/// # Examples
///
/// ```
/// use geometry::LiquidSurface;
/// let ball: Vec<[f32; 3]> = (0..1000)
///     .map(|i| [i % 10, i / 10 % 10, i / 100].map(|c| 0.1 * (c as f32 - 4.5)))
///     .filter(|p| p.iter().map(|c| c * c).sum::<f32>() < 0.16)
///     .collect();
/// let mut surface = LiquidSurface::default();
/// surface.build(&ball, &[], 0.1);
/// assert!(surface.mesh.is_closed());
/// assert!((surface.mesh.volume() / (0.001 * ball.len() as f32) - 1.0).abs() < 0.15);
/// ```
#[derive(Clone, Debug, Default)]
pub struct LiquidSurface {
    /// The triangles.
    pub mesh: TriMesh,
    /// Unit normal at each vertex.
    pub normals: Vec<V3>,
    /// The numbers of the particles around each vertex, blended. Empty if they have none.
    pub blends: Vec<[f32; 4]>,
    min: V3,
    cell: f32,
    /// Corners along each axis.
    size: [usize; 3],
    /// Weighted position and weight.
    sums: Vec<f32x4>,
    /// Weighted numbers of the particles, if they have some.
    mixes: Vec<f32x4>,
    /// Distance from the surface, negative inside.
    field: Vec<f32>,
    before: Vec<f32>,
}

/// Groups of points that are too far from each other to share a corner of the grid.
fn apart(points: &[V3], spacing: f32) -> Vec<Vec<usize>> {
    let side = (2.0 * REACH + 2.0) * spacing;
    let mut boxes: BTreeMap<[i32; 3], Vec<usize>> = BTreeMap::new();
    for (i, p) in points.iter().enumerate() {
        let place = p.map(|c| (c / side).floor() as i32);
        boxes.entry(place).or_default().push(i);
    }
    let mut groups = Vec::new();
    while let Some((place, inside)) = boxes.pop_first() {
        let (mut group, mut next) = (inside, vec![place]);
        while let Some([x, y, z]) = next.pop() {
            for n in 0..27 {
                let near = [x + n % 3 - 1, y + n / 3 % 3 - 1, z + n / 9 - 1];
                if let Some(more) = boxes.remove(&near) {
                    group.extend(more);
                    next.push(near);
                }
            }
        }
        // Sums in the same order round the same way, whatever else flies around.
        group.sort_unstable();
        groups.push(group);
    }
    groups
}

impl LiquidSurface {
    /// Builds the surface around `points`, which have the distance `spacing` in a liquid at rest.
    ///
    /// `values` are four numbers for each point that are blended over the surface, such as a color.
    /// It can be empty.
    pub fn build(&mut self, points: &[V3], values: &[[f32; 4]], spacing: f32) {
        self.mesh = TriMesh::new();
        self.normals.clear();
        self.blends.clear();
        let known = points.iter().all(|p| p.iter().all(|c| c.is_finite()));
        if points.is_empty() || !known || spacing <= 0.0 {
            return;
        }
        let parts = apart(points, spacing);
        if parts.len() == 1 {
            return self.add(points, values, spacing);
        }
        for part in parts {
            let points: Vec<V3> = part.iter().map(|i| points[*i]).collect();
            let values: Vec<_> = part
                .iter()
                .filter_map(|i| values.get(*i).copied())
                .collect();
            self.add(&points, &values, spacing);
        }
    }

    fn add(&mut self, points: &[V3], values: &[[f32; 4]], spacing: f32) {
        self.lay_out(points, spacing);
        self.collect(points, values, spacing);
        self.measure(spacing);
        self.blur();
        let (size, min, cell, field) = (self.size, self.min, self.cell, &self.field);
        let part = polygonize(
            size,
            |p| [0, 1, 2].map(|k| min[k] + p[k] as f32 * cell),
            |[i, j, k]| field[i + size[0] * (j + size[1] * k)],
        );
        self.finish(&part.positions);
        let first = self.mesh.positions.len() as u32;
        self.mesh.positions.extend(part.positions);
        let corners = part.indices.iter().map(|t| t.map(|i| first + i));
        self.mesh.indices.extend(corners);
    }

    fn lay_out(&mut self, points: &[V3], spacing: f32) {
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in points {
            for k in 0..3 {
                (low[k], high[k]) = (low[k].min(p[k]), high[k].max(p[k]));
            }
        }
        let free = REACH * spacing;
        self.cell = 0.5 * spacing;
        loop {
            let count = |k: usize| ((high[k] - low[k] + 2.0 * free) / self.cell).ceil() + 3.0;
            let size = [0, 1, 2].map(count);
            if size.iter().product::<f32>() <= MOST as f32 {
                self.size = size.map(|n| n as usize);
                break;
            }
            self.cell *= 1.25;
        }
        // Always on the same lattice, or the surface would tremble while the liquid moves.
        self.min = low.map(|c| ((c - free) / self.cell).floor() * self.cell);
    }

    fn collect(&mut self, points: &[V3], values: &[[f32; 4]], spacing: f32) {
        let [nx, ny, nz] = self.size;
        self.sums.clear();
        self.sums.resize(nx * ny * nz, f32x4::ZERO);
        self.mixes.clear();
        if !values.is_empty() {
            self.mixes.resize(nx * ny * nz, f32x4::ZERO);
        }
        let reach = (REACH * spacing).max(1.01 * self.cell);
        let scale = 1.0 / (reach * reach);
        for (n, p) in points.iter().enumerate() {
            let own = f32x4::from([p[0], p[1], p[2], 1.0]);
            let range = |k: usize, last: usize, reach: f32| {
                let at = |side: f32| (p[k] + side - self.min[k]) / self.cell;
                (at(-reach).ceil().max(0.0) as usize)..(at(reach) as usize + 1).min(last)
            };
            let square = |k: usize, i: usize| {
                let d = self.min[k] + i as f32 * self.cell - p[k];
                d * d * scale
            };
            let weight = |rest: f32, i: usize| {
                let inner = (rest - square(0, i)).max(0.0);
                f32x4::splat(inner * inner * inner)
            };
            for k in range(2, nz, reach) {
                let z = 1.0 - square(2, k);
                for j in range(1, ny, reach) {
                    let y = z - square(1, j);
                    if y <= 0.0 {
                        continue;
                    }
                    let row = nx * (j + ny * k);
                    let near = range(0, nx, reach * y.sqrt());
                    let places = row + near.start..row + near.end.max(near.start);
                    for (i, sum) in near.clone().zip(&mut self.sums[places.clone()]) {
                        *sum = *sum + own * weight(y, i);
                    }
                    if let Some(value) = values.get(n) {
                        let value = f32x4::from(*value);
                        for (i, mix) in near.zip(&mut self.mixes[places]) {
                            *mix = *mix + value * weight(y, i);
                        }
                    }
                }
            }
        }
    }

    fn measure(&mut self, spacing: f32) {
        let [nx, ny, _] = self.size;
        let far = REACH * spacing;
        let skin = SKIN * spacing;
        self.field.clear();
        self.field
            .extend(self.sums.iter().enumerate().map(|(n, sum)| {
                let [x, y, z, weight] = sum.to_array();
                if weight <= ENOUGH[0] {
                    return far - skin;
                }
                let corner = [n % nx, n / nx % ny, n / (nx * ny)];
                let d = [x, y, z].map(|c| c / weight);
                let d = [0, 1, 2].map(|k| self.min[k] + corner[k] as f32 * self.cell - d[k]);
                let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let sure = ((weight - ENOUGH[0]) / (ENOUGH[1] - ENOUGH[0])).min(1.0);
                distance.min(far) - skin * sure
            }));
    }

    /// Each corner becomes ¼, ½ and ¼ of its neighbors along each axis.
    fn blur(&mut self) {
        let [nx, ny, nz] = self.size;
        // Along y, a whole row goes at once, and along z a whole layer.
        for (wide, count) in [(1, nx), (nx, ny), (nx * ny, nz)] {
            for part in self.field.chunks_exact_mut(wide * count) {
                self.before.clear();
                self.before.extend_from_slice(&part[..wide]);
                for i in 1..count - 1 {
                    let (now, after) = part[i * wide..].split_at_mut(wide);
                    for ((now, before), after) in now.iter_mut().zip(&mut self.before).zip(after) {
                        let old = *now;
                        *now = 0.25 * (*before + *after) + 0.5 * old;
                        *before = old;
                    }
                }
            }
        }
    }

    /// Normals and blended numbers at the vertices.
    fn finish(&mut self, positions: &[V3]) {
        let [nx, ny, _] = self.size;
        let step = [1, nx, nx * ny];
        let slope = |n: usize| -> V3 {
            [0, 1, 2].map(|k| {
                let at = n / step[k] % self.size[k];
                let after = if at + 1 < self.size[k] {
                    n + step[k]
                } else {
                    n
                };
                let before = if at > 0 { n - step[k] } else { n };
                self.field[after] - self.field[before]
            })
        };
        for p in positions {
            // A vertex lies on an edge of the grid, so two corners are enough.
            let at = [0, 1, 2].map(|k| (p[k] - self.min[k]) / self.cell);
            let along = (0..3)
                .max_by(|a, b| {
                    let off = |k: usize| (at[k] - at[k].round()).abs();
                    off(*a).total_cmp(&off(*b))
                })
                .unwrap_or(0);
            let low = [0, 1, 2].map(|k| {
                let whole = if k == along {
                    at[k].floor()
                } else {
                    at[k].round()
                };
                (whole.max(0.0) as usize).min(self.size[k] - 1 - usize::from(k == along))
            });
            let a = low[0] + step[1] * low[1] + step[2] * low[2];
            let b = a + step[along];
            let t = at[along] - low[along] as f32;
            let [m, n] = [slope(a), slope(b)];
            let n = [0, 1, 2].map(|k| m[k] + t * (n[k] - m[k]));
            let size = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            self.normals.push(if size > 1e-12 {
                n.map(|c| c / size)
            } else {
                [0.0, 1.0, 0.0]
            });
            if self.mixes.is_empty() {
                continue;
            }
            let both = |all: &[f32x4]| all[a] * f32x4::splat(1.0 - t) + all[b] * f32x4::splat(t);
            let weight = both(&self.sums).to_array()[3].max(1e-9);
            let mix = both(&self.mixes) / f32x4::splat(weight);
            self.blends.push(mix.to_array());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers from -1 to 1 that look random.
    fn shaken(n: usize) -> f32 {
        (n as f32 * 12.9898).sin() * 43758.547 % 1.0
    }

    #[test]
    fn a_drop_that_flies_away_leaves_the_surface_as_it_was() {
        let layer = (0..900).map(|n| [n % 30, 0, n / 30].map(|c| 0.05 * c as f32));
        let mut points: Vec<V3> = layer.collect();
        let mut surface = LiquidSurface::default();
        surface.build(&points, &[], 0.05);
        let alone = surface.mesh.clone();
        points.push([40.0, 25.0, -60.0]);
        surface.build(&points, &[], 0.05);
        assert!(surface.mesh.is_closed());
        let count = alone.positions.len();
        assert!(count > 3000, "only {count} vertices");
        let same = |p: &V3| surface.mesh.positions.contains(p);
        assert!(alone.positions.iter().step_by(50).all(same));
        assert_eq!(surface.normals.len(), surface.mesh.positions.len());
    }

    #[test]
    fn a_pool_of_shaken_particles_gets_a_flat_top() {
        let count = [24, 6, 24];
        let points: Vec<V3> = (0..count.iter().product())
            .map(|n| {
                let i = [
                    n % count[0],
                    n / count[0] % count[1],
                    n / (count[0] * count[1]),
                ];
                [0, 1, 2].map(|k| 0.1 * (i[k] as f32 + 0.15 * shaken(3 * n + k)))
            })
            .collect();
        let values: Vec<[f32; 4]> = points.iter().map(|p| [p[0], 1.0, 0.0, 0.5]).collect();
        let mut surface = LiquidSurface::default();
        surface.build(&points, &values, 0.1);
        assert!(surface.mesh.is_closed());
        let mut seen = 0;
        for (n, p) in surface.mesh.positions.iter().enumerate() {
            let inside = [p[0], p[2]].iter().all(|c| *c > 0.4 && *c < 1.9);
            if inside && p[1] > 0.3 {
                seen += 1;
                assert!((p[1] - 0.55).abs() < 0.03, "bump at {p:?}");
                assert!(surface.normals[n][1] > 0.95, "{:?}", surface.normals[n]);
                assert!((surface.blends[n][0] - p[0]).abs() < 0.03, "{p:?}");
                assert!((surface.blends[n][3] - 0.5).abs() < 1e-3);
            }
        }
        assert!(seen > 800, "only {seen} vertices");
    }
}
