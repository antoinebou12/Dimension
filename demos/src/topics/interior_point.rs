//! Bindings of `algorithms::optimization::interior_point` for the page about interior points.

use super::newton::{area, cells, shades};
use algorithms::optimization::corner_walk::corner_walk;
use algorithms::optimization::interior_point::{InteriorPoint, Program, Wall};
use std::f64::consts::TAU;
use wasm_bindgen::prelude::*;

/// Walls that the page offers. All regions hold the place (0, 0).
fn walls(name: &str, sides: usize) -> Result<Vec<Wall<2>>, String> {
    let straight = |x: f64, y: f64, limit: f64| {
        let size = x.hypot(y);
        Wall::Straight {
            out: [x / size, y / size],
            limit: limit / size,
        }
    };
    match name {
        // Six walls that do not look the same.
        "corners" => Ok(vec![
            straight(-1.0, 0.0, 1.9),
            straight(0.0, -1.0, 1.25),
            straight(0.45, 1.0, 1.35),
            straight(1.0, 0.35, 1.75),
            straight(-0.8, 1.0, 2.0),
            straight(1.0, -0.8, 2.1),
        ]),
        // A polygon with equal sides, stretched to the shape of the picture.
        "many" if (3..=400).contains(&sides) => {
            let wall = |i: usize| {
                let (y, x) = (TAU * (i as f64 + 0.35) / sides as f64).sin_cos();
                straight(x / 1.9, y / 1.3, 1.0)
            };
            Ok((0..sides).map(wall).collect())
        }
        "round" => Ok(vec![
            Wall::Round {
                middle: [-0.4, -0.75],
                radius: 2.0,
            },
            Wall::Round {
                middle: [0.35, 1.0],
                radius: 2.2,
            },
            straight(1.0, 0.6, 1.5),
        ]),
        _ => Err(format!("no region {name} with {sides} sides")),
    }
}

/// A region with walls, and a direction in which the cost falls.
#[wasm_bindgen]
pub struct Region {
    program: Program<2>,
    best: [f64; 2],
}

#[wasm_bindgen]
impl Region {
    /// `name` is `corners`, `round` or `many`, and only `many` uses `sides`. The cost falls in the
    /// direction `angle`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, sides: usize, angle: f64) -> Result<Self, String> {
        if !angle.is_finite() {
            return Err("the direction must be a number".into());
        }
        let program = Program {
            cost: [-angle.cos(), -angle.sin()],
            walls: walls(name, sides)?,
        };
        let mut walk = InteriorPoint::new(&program, [0.0; 2], 1.0).ok_or("no place inside")?;
        for _ in 0..100 {
            if walk.gap() < 1e-14 || walk.step(0.05).is_none() {
                break;
            }
        }
        let best = walk.place();
        Ok(Self { program, best })
    }

    /// The best place of the region, as x and y.
    pub fn best(&self) -> Vec<f64> {
        self.best.to_vec()
    }

    /// Points on the edge of the region, all around.
    pub fn outline(&self, count: usize) -> Vec<f64> {
        let rays = (0..count.min(10_000)).map(|i| (TAU * i as f64 / count as f64).sin_cos());
        rays.flat_map(|(y, x)| {
            let far = self.program.first_wall(&[0.0; 2], &[x, y]);
            [far * x, far * y]
        })
        .collect()
    }

    /// The closest place to (x, y) on the way from (0, 0) that keeps away from the walls.
    pub fn inside(&self, x: f64, y: f64) -> Vec<f64> {
        if x == 0.0 && y == 0.0 || !(x.is_finite() && y.is_finite()) {
            return vec![0.0, 0.0];
        }
        let part = (0.97 * self.program.first_wall(&[0.0; 2], &[x, y])).min(1.0);
        vec![part * x, part * y]
    }

    /// The place on the central path for each weight, as x and y. Large weights first are fastest.
    pub fn path(&self, weights: &[f64]) -> Vec<f64> {
        let mut place = [0.0; 2];
        let mut path = Vec::with_capacity(2 * weights.len());
        for &weight in weights.iter().filter(|w| w.is_finite() && **w > 0.0) {
            place = self.program.center(place, weight);
            path.extend(place);
        }
        path
    }

    /// Cost and barrier together as a picture, from 0 for the lowest place to 1 for the highest.
    /// Places outside of the region are no numbers.
    pub fn picture(
        &self,
        weight: f64,
        area_: &[f64],
        columns: usize,
        rows: usize,
    ) -> Result<Vec<f32>, String> {
        let cells = cells(area(area_)?, columns.min(1000), rows.min(1000));
        let height = |place: &[f64; 2]| self.program.barrier(place, weight).value;
        let heights: Vec<f64> = cells.iter().map(height).collect();
        let inside: Vec<f64> = heights.iter().copied().filter(|h| h.is_finite()).collect();
        let mut shades = shades(&inside, 0.7).into_iter();
        let shade = |height: &f64| {
            if height.is_finite() {
                shades.next()
            } else {
                None
            }
        };
        Ok(heights
            .iter()
            .map(shade)
            .map(|s| s.unwrap_or(f32::NAN))
            .collect())
    }

    /// Cost and barrier together as a landscape: for each of `spokes` directions from (0, 0), `rings`
    /// places on the way to the wall, as x, y and a height from 0 to 1. They get closer together
    /// near the wall, and the last one is just before it.
    pub fn surface(&self, weight: f64, rings: usize, spokes: usize) -> Vec<f32> {
        let (rings, spokes) = (rings.clamp(1, 200), spokes.clamp(3, 1000));
        let places: Vec<[f64; 2]> = (0..rings * spokes)
            .map(|i| {
                let (y, x) = (TAU * (i / rings) as f64 / spokes as f64).sin_cos();
                let left = 1.0 - (i % rings + 1) as f64 / rings as f64;
                let wall = self.program.first_wall(&[0.0; 2], &[x, y]);
                let far = 0.999 * wall * (1.0 - left * left);
                [far * x, far * y]
            })
            .collect();
        let height = |place: &[f64; 2]| self.program.barrier(place, weight).value;
        let heights: Vec<f64> = places.iter().map(height).collect();
        let shades = shades(&heights, 0.7);
        let rows = places.iter().zip(shades);
        rows.flat_map(|(p, shade)| [p[0] as f32, p[1] as f32, shade])
            .collect()
    }

    /// The walk through the inside. For each stop: x, y, weight, gap, cost above the best place, and
    /// the jump from there along x and y with the part of it that was taken.
    pub fn walk(&self, x: f64, y: f64, weight: f64, part_of_weight: f64, most: usize) -> Vec<f64> {
        let Some(mut walk) = InteriorPoint::new(&self.program, [x, y], weight) else {
            return Vec::new();
        };
        let mut stops = Vec::new();
        for i in 0..=most.min(1000) {
            let place = walk.place();
            stops.extend([
                place[0],
                place[1],
                walk.weight(),
                walk.gap(),
                self.above(&place),
            ]);
            let step = (i < most && walk.gap() > 1e-9)
                .then(|| walk.step(part_of_weight.clamp(1e-3, 0.99)))
                .flatten();
            let Some(step) = step else {
                stops.extend([0.0; 3]);
                break;
            };
            stops.extend([step.jump[0], step.jump[1], step.part]);
        }
        stops
    }

    /// The walk along the corners, from the corner that is closest to (x, y). For each stop: x, y and
    /// cost above the best place. Empty if the region has round walls.
    pub fn corners(&self, x: f64, y: f64) -> Vec<f64> {
        let walls = self.program.walls.len();
        let pairs = (0..walls).flat_map(|i| (0..i).map(move |j| [i, j]));
        // A walk that starts at two walls exists only if they meet at a corner of the region.
        let meets = |pair: [usize; 2]| self.meet(pair).map(|p| (pair, (p[0] - x).hypot(p[1] - y)));
        let Some((first, _)) = pairs.filter_map(meets).min_by(|a, b| a.1.total_cmp(&b.1)) else {
            return Vec::new();
        };
        let walk = corner_walk(&self.program, first).unwrap_or_default();
        walk.iter()
            .flat_map(|p| [p[0], p[1], self.above(p)])
            .collect()
    }
}

impl Region {
    /// The corner where two walls meet, if it belongs to the region.
    fn meet(&self, [i, j]: [usize; 2]) -> Option<[f64; 2]> {
        let line = |wall: usize| match self.program.walls[wall] {
            Wall::Straight { out, limit } => Some((out, limit)),
            Wall::Round { .. } => None,
        };
        let ((a, b), (c, d)) = (line(i)?, line(j)?);
        let under = a[0] * c[1] - a[1] * c[0];
        let place = [(b * c[1] - d * a[1]) / under, (a[0] * d - c[0] * b) / under];
        let holds = |wall: &Wall<2>| wall.room(&place).value > -1e-9;
        (under.abs() > 1e-12 && self.program.walls.iter().all(holds)).then_some(place)
    }

    fn above(&self, place: &[f64; 2]) -> f64 {
        self.program.cost_at(place) - self.program.cost_at(&self.best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGIONS: [(&str, usize); 4] = [("corners", 0), ("round", 0), ("many", 5), ("many", 100)];

    #[test]
    fn every_direction_of_the_page_has_an_answer() {
        for (name, sides) in REGIONS {
            for turn in 0..24 {
                let region = Region::new(name, sides, TAU * f64::from(turn) / 24.0).unwrap();
                let walk = region.walk(-0.5, 0.4, 0.5, 0.1, 60);
                assert!(walk.iter().all(|v| v.is_finite()));
                let last = &walk[walk.len() - 8..];
                assert!(
                    last[3] < 1e-6 && last[4].abs() < 1e-6,
                    "{name} {turn}: {last:?}"
                );
                assert!(walk.len() / 8 < 40, "{name} {turn}: {}", walk.len() / 8);
                let corners = region.corners(-1.0, -1.0);
                assert_eq!(corners.is_empty(), name == "round");
                assert!(corners.last().is_none_or(|above| above.abs() < 1e-6));
                let path = region.path(&[3.0, 1.0, 0.1, 0.01]);
                assert!(path.len() == 8 && path.iter().all(|v| v.is_finite()));
            }
        }
    }

    #[test]
    fn the_picture_is_empty_outside() {
        let region = Region::new("round", 0, 1.0).unwrap();
        let area = [-2.4, -1.6, 2.4, 1.6];
        let picture = region.picture(0.3, &area, 60, 40).unwrap();
        assert!(picture[0].is_nan() && (0.0..=1.0).contains(&picture[20 * 60 + 30]));
        assert_eq!(region.outline(90).len(), 180);
        let near = region.inside(9.0, 0.0);
        assert!(near[0] > 0.5 && region.program.is_inside(&[near[0], near[1]]));
        assert_eq!(region.inside(f64::NAN, 0.0), [0.0, 0.0]);
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(Region::new("moon", 0, 0.0).is_err() && Region::new("many", 2, 0.0).is_err());
        assert!(Region::new("round", 0, f64::NAN).is_err());
        let region = Region::new("corners", 0, 0.0).unwrap();
        assert!(region.walk(50.0, 0.0, 1.0, 0.1, 10).is_empty());
        assert!(region.path(&[f64::NAN, -1.0]).is_empty());
    }
}
