//! Bindings of `geometry::uv` for the page about texture coordinates.

use crate::surfaces::surface_shape;
use geometry::uv::{Projection, SplitMesh, Unwrap, UvMap, flatten_chart, project, unwrap};
use geometry::{TriMesh, csg_difference, csg_union};
use std::collections::{HashMap, VecDeque};
use wasm_bindgen::prelude::*;

/// Pixels along the side of the picture that counts what the triangles cover.
const PIXELS: usize = 256;
/// Numbers that go to JavaScript have to be finite. Nobody sees a difference above this.
const MOST: f32 = 1e3;

type Uv = [f32; 2];

fn model(name: &str) -> Result<TriMesh, String> {
    let mesh = match name {
        "cube" => TriMesh::cuboid([0.75; 3]),
        "part" => part().map_err(|e| e.to_string())?,
        "duck" => shape(name, 0.12)?,
        "ring" | "ball" | "knot" => shape(name, 0.14)?,
        _ => return Err(format!("there is no shape {name}")),
    };
    Ok(mesh.welded())
}

fn shape(name: &str, edge: f32) -> Result<TriMesh, String> {
    match surface_shape(name, edge) {
        Ok(mesh) => Ok(mesh.mesh().clone()),
        Err(_) => Err(format!("there is no shape {name}")),
    }
}

/// A block with a hole and a ring, cut and joined.
fn part() -> Result<TriMesh, geometry::GeometryError> {
    let block = TriMesh::cuboid([0.95, 0.5, 0.8]);
    let hole = TriMesh::cylinder(0.38, 2.0, 32);
    let ring = TriMesh::torus(0.42, 0.14, 32, 12);
    let ring = ring.map_positions(|p| [p[0] - 0.95, p[1] + 0.5, p[2]]);
    csg_union(&csg_difference(&block, &hole)?, &ring)
}

fn flat<const N: usize>(all: impl IntoIterator<Item = [f32; N]>) -> Vec<f32> {
    all.into_iter().flatten().collect()
}

fn wrong(error: geometry::GeometryError) -> String {
    error.to_string()
}

/// A model with its texture coordinates.
#[wasm_bindgen]
pub struct UvAtlas {
    mesh: TriMesh,
    map: UvMap,
    split: SplitMesh,
}

#[wasm_bindgen]
impl UvAtlas {
    /// `kind` is `unwrap`, `planar`, `box`, `cylinder` or `sphere`. Only `unwrap` needs the largest
    /// angle of a chart, in degrees.
    #[wasm_bindgen(constructor)]
    pub fn new(shape: &str, kind: &str, max_angle: f32) -> Result<Self, String> {
        let mesh = model(shape)?;
        let projection = match kind {
            "unwrap" => None,
            "planar" => Some(Projection::Planar([0.0, 0.0, 1.0])),
            "box" => Some(Projection::Box),
            "cylinder" => Some(Projection::Cylinder),
            "sphere" => Some(Projection::Sphere),
            _ => return Err(format!("there is no map {kind}")),
        };
        let map = match projection {
            Some(projection) => project(&mesh, projection),
            None => unwrap(
                &mesh,
                &Unwrap {
                    max_angle: max_angle.to_radians(),
                    ..Unwrap::default()
                },
            ),
        };
        let map = map.map_err(wrong)?;
        let split = map.split(&mesh);
        Ok(Self { mesh, map, split })
    }

    /// Three numbers for each corner. Corners at a seam appear once for each side.
    pub fn positions(&self) -> Vec<f32> {
        flat(self.split.positions.iter().copied())
    }

    /// Two numbers for each corner.
    pub fn uvs(&self) -> Vec<f32> {
        flat(self.split.uvs.iter().copied())
    }

    /// Three corners for each triangle.
    pub fn triangles(&self) -> Vec<u32> {
        self.split.triangles.iter().flatten().copied().collect()
    }

    /// The chart of each triangle.
    pub fn charts(&self) -> Vec<u32> {
        self.map.charts.clone()
    }

    /// Stretch of the angles and of the area of each triangle.
    pub fn stretch(&self) -> Vec<f32> {
        flat(self.map.stretch(&self.mesh))
            .into_iter()
            .map(|v| v.min(MOST))
            .collect()
    }

    /// The cuts on the model: two ends with three numbers each.
    pub fn seams(&self) -> Vec<f32> {
        let ends = self.map.seams(&self.mesh).into_iter().flatten();
        flat(ends.map(|v| self.mesh.positions[v as usize]))
    }

    /// The borders of the charts in the picture: two ends with two numbers each.
    pub fn borders(&self) -> Vec<f32> {
        let sides = |t: &[u32; 3]| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]];
        let all: std::collections::HashSet<[u32; 2]> =
            self.map.triangles.iter().flat_map(sides).collect();
        let open = self.map.triangles.iter().flat_map(sides);
        let open = open.filter(|[a, b]| !all.contains(&[*b, *a]));
        flat(open.flatten().map(|v| self.map.uvs[v as usize]))
    }

    /// Triangles, charts, length of the seams compared with the size of the model, mean stretch of
    /// the angles, how many times larger the most enlarged part is than the least enlarged one
    /// (without the 5 % at both ends), share of the picture that is used, and share of the used
    /// pixels that belong to more than one triangle.
    pub fn numbers(&self) -> Vec<f64> {
        let mut charts = self.map.charts.clone();
        charts.sort_unstable();
        charts.dedup();
        let long: f64 = self
            .seams()
            .as_chunks::<6>()
            .0
            .iter()
            .map(|s| {
                (0..3)
                    .map(|k| f64::from(s[k + 3] - s[k]).powi(2))
                    .sum::<f64>()
            })
            .map(f64::sqrt)
            .sum();
        let size = f64::from(self.mesh.area()).sqrt();

        let mut stretch: Vec<([f32; 2], f64)> = (0..)
            .zip(self.map.stretch(&self.mesh))
            .map(|(t, s)| (s, area(self.mesh.triangle(t))))
            .collect();
        let whole: f64 = stretch.iter().map(|s| s.1).sum();
        let angles: f64 = stretch
            .iter()
            .map(|([angle, _], area)| f64::from(angle.min(MOST)) * area)
            .sum();
        stretch.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]));
        let at = |share: f64| {
            let mut sum = 0.0;
            let place = stretch.iter().position(|s| {
                sum += s.1;
                sum >= share * whole
            });
            f64::from(stretch[place.unwrap_or(0)].0[1])
        };
        let [used, twice] = self.cover();
        vec![
            self.mesh.num_triangles() as f64,
            charts.len() as f64,
            long / size,
            angles / whole,
            (at(0.95) / at(0.05)).min(f64::from(MOST)),
            used,
            twice,
        ]
    }

    /// How far each triangle is from the middle of its chart, as a number of triangles.
    pub fn rings(&self) -> Vec<u32> {
        let count = self.map.charts.iter().max().map_or(0, |c| *c as usize + 1);
        let middles: Vec<[f64; 3]> = (0..self.mesh.num_triangles())
            .map(|t| {
                let [a, b, c] = self.mesh.triangle(t);
                [0, 1, 2].map(|k| f64::from(a[k] + b[k] + c[k]) / 3.0)
            })
            .collect();
        let mut sums = vec![[0.0; 4]; count];
        for (t, chart) in self.map.charts.iter().enumerate() {
            let area = area(self.mesh.triangle(t));
            let sum = &mut sums[*chart as usize];
            (0..3).for_each(|k| sum[k] += area * middles[t][k]);
            sum[3] += area;
        }
        let far = |t: usize| {
            let sum = sums[self.map.charts[t] as usize];
            (0..3)
                .map(|k| (middles[t][k] - sum[k] / sum[3]).powi(2))
                .sum::<f64>()
        };
        let mut starts: Vec<Option<usize>> = vec![None; count];
        for t in 0..middles.len() {
            let start = &mut starts[self.map.charts[t] as usize];
            if start.is_none_or(|old| far(t) < far(old)) {
                *start = Some(t);
            }
        }

        let sides = |t: usize| {
            let t = self.map.triangles[t];
            [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]]
        };
        let owner: HashMap<[u32; 2], usize> = (0..middles.len())
            .flat_map(|t| sides(t).map(|side| (side, t)))
            .collect();
        let mut rings = vec![u32::MAX; middles.len()];
        let mut waiting: VecDeque<usize> = starts.into_iter().flatten().collect();
        waiting.iter().for_each(|t| rings[*t] = 0);
        while let Some(t) = waiting.pop_front() {
            for [a, b] in sides(t) {
                if let Some(next) = owner.get(&[b, a]).filter(|n| rings[**n] == u32::MAX) {
                    rings[*next] = rings[t] + 1;
                    waiting.push_back(*next);
                }
            }
        }
        // Triangles that got no chart of their own appear with the first ones.
        rings
            .into_iter()
            .map(|r| if r == u32::MAX { 0 } else { r })
            .collect()
    }

    /// One chart on its own.
    pub fn chart(&self, index: u32) -> Result<UvChart, String> {
        let mut number: HashMap<u32, u32> = HashMap::new();
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        let mut triangles = Vec::new();
        for (t, corners) in self.split.triangles.iter().enumerate() {
            if self.map.charts[t] != index || area(self.mesh.triangle(t)) == 0.0 {
                continue;
            }
            triangles.push(t as u32);
            indices.push(corners.map(|v| {
                *number.entry(v).or_insert_with(|| {
                    positions.push(self.split.positions[v as usize]);
                    positions.len() as u32 - 1
                })
            }));
        }
        let mesh = TriMesh::from_positions_and_indices(positions, indices).map_err(wrong)?;
        Ok(UvChart { mesh, triangles })
    }
}

impl UvAtlas {
    /// Share of the picture that is covered, and share of this that is covered more than once.
    fn cover(&self) -> [f64; 2] {
        let mut hits = vec![0_u32; PIXELS * PIXELS];
        for t in &self.map.triangles {
            let [a, b, c] = t.map(|v| self.map.uvs[v as usize].map(|x| x * PIXELS as f32));
            let ends = |k: usize| {
                let low = a[k].min(b[k]).min(c[k]).floor() as i32;
                low..=a[k].max(b[k]).max(c[k]).ceil() as i32
            };
            let side =
                |p: Uv, q: Uv, x: Uv| (q[0] - p[0]) * (x[1] - p[1]) - (q[1] - p[1]) * (x[0] - p[0]);
            for y in ends(1) {
                for x in ends(0) {
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    let signs = [side(a, b, p), side(b, c, p), side(c, a, p)];
                    if signs.iter().all(|s| *s > 0.0) || signs.iter().all(|s| *s < 0.0) {
                        // The picture repeats, and a map may go past its right end.
                        let [x, y] = [x, y].map(|v| v.rem_euclid(PIXELS as i32) as usize);
                        hits[y * PIXELS + x] += 1;
                    }
                }
            }
        }
        let used = hits.iter().filter(|h| **h > 0).count() as f64;
        let twice = hits.iter().filter(|h| **h > 1).count() as f64;
        [used / hits.len() as f64, twice / used.max(1.0)]
    }
}

fn area([a, b, c]: [[f32; 3]; 3]) -> f64 {
    let [u, v] = [b, c].map(|p| [0, 1, 2].map(|k| f64::from(p[k] - a[k])));
    let normal = [0, 1, 2].map(|k| {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        u[i] * v[j] - u[j] * v[i]
    });
    0.5 * normal.iter().map(|n| n * n).sum::<f64>().sqrt()
}

/// One chart, while it gets flat.
#[wasm_bindgen]
pub struct UvChart {
    mesh: TriMesh,
    triangles: Vec<u32>,
}

#[wasm_bindgen]
impl UvChart {
    /// Three corners for each triangle, in the order of [`UvChart::flatten`].
    pub fn triangles(&self) -> Vec<u32> {
        self.mesh.indices.iter().flatten().copied().collect()
    }

    /// The triangles of the model that the chart consists of.
    pub fn source(&self) -> Vec<u32> {
        self.triangles.clone()
    }

    /// Two numbers for each corner after some rounds of conjugate gradients, then the stretch of the
    /// angles of each triangle, and last the energy that is left.
    pub fn flatten(&self, rounds: usize) -> Result<Vec<f32>, String> {
        let (uvs, energy) = flatten_chart(&self.mesh, rounds.min(100_000)).map_err(wrong)?;
        let map = UvMap {
            triangles: self.mesh.indices.clone(),
            charts: vec![0; self.mesh.num_triangles()],
            uvs,
        };
        let stretch = map.stretch(&self.mesh);
        let mut all = flat(map.uvs);
        all.extend(stretch.iter().map(|s| s[0].min(MOST)));
        all.push(energy as f32);
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_unwrapped_map_has_no_overlap() {
        for shape in ["duck", "part", "ring", "ball", "knot", "cube"] {
            let numbers = |kind: &str| UvAtlas::new(shape, kind, 57.0).unwrap().numbers();
            let own = numbers("unwrap");
            assert_eq!(own[6], 0.0, "{shape}");
            assert!(own[5] > 0.35, "{shape} {own:?}");
            for kind in ["planar", "box"] {
                assert!(numbers(kind)[6] > 0.5, "{shape} {kind}");
            }
        }
        assert!(UvAtlas::new("duck", "banana", 57.0).is_err());
        assert!(UvAtlas::new("banana", "box", 57.0).is_err());
    }

    #[test]
    fn a_chart_loses_energy_until_it_is_flat() {
        let atlas = UvAtlas::new("duck", "unwrap", 57.0).unwrap();
        let chart = atlas.chart(0).unwrap();
        let energy = |rounds| *chart.flatten(rounds).unwrap().last().unwrap();
        let steps = [0, 4, 32, 256].map(energy);
        assert!(steps.windows(2).all(|w| w[1] < w[0]), "{steps:?}");
        assert_eq!(
            atlas.rings().iter().filter(|r| **r == 0).count() as f64,
            atlas.numbers()[1]
        );
        assert!(atlas.chart(1_000_000).is_err());
    }
}
