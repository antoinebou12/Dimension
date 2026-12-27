//! Bindings of `algorithms::robots::planning` for the page about the space of angles.

use algorithms::more_statistic::Pcg32;
use algorithms::robots::planning::{Arm, Obstacle, Planner, Rule, World, length};
use std::f64::consts::PI;
use wasm_bindgen::prelude::*;

/// Reads obstacles: 0, x, y and radius of a circle and an unused number, or 1 and the low and the
/// high corner of a box.
fn obstacles(flat: &[f64]) -> Result<Vec<Obstacle>, String> {
    if !flat.len().is_multiple_of(5) || !flat.iter().all(|x| x.is_finite()) {
        return Err("each obstacle needs five numbers".into());
    }
    Ok(flat
        .as_chunks()
        .0
        .iter()
        .map(|&[kind, a, b, c, d]| {
            if kind == 0.0 {
                Obstacle::Circle {
                    center: [a, b],
                    radius: c,
                }
            } else {
                Obstacle::Box {
                    low: [a, b],
                    high: [c, d],
                }
            }
        })
        .collect())
}

fn pose<const N: usize>(flat: &[f64]) -> Result<[f64; N], String> {
    <[f64; N]>::try_from(flat)
        .ok()
        .filter(|pose| pose.iter().all(|x| x.is_finite()))
        .ok_or_else(|| format!("a pose needs {N} numbers"))
}

/// A search with everything that a picture needs. Steps are in radians.
struct Search<const N: usize> {
    world: World<N>,
    planner: Planner<N>,
    step: f64,
    path: Vec<[f64; N]>,
    random: Pcg32,
}

impl<const N: usize> Search<N> {
    fn new(
        world: World<N>,
        start: &[f64],
        goal: &[f64],
        step: f64,
        seed: u32,
    ) -> Result<Self, String> {
        let [start, goal] = [pose(start)?, pose(goal)?].map(|pose| world.project(pose));
        let (Some(start), Some(goal)) = (start, goal) else {
            return Err("the arm cannot do this pose".into());
        };
        if world.clearance(&start).0 <= 0.0 || world.clearance(&goal).0 <= 0.0 {
            return Err("something is in the way at the start or at the goal".into());
        }
        let step = step.clamp(0.02, 1.0);
        Ok(Self {
            planner: Planner::new(start, goal, step, u64::from(seed)),
            random: Pcg32::new(u64::from(seed)),
            path: Vec::new(),
            world,
            step,
        })
    }

    /// For each pose of both trees, in the order in which they were found: number of the tree,
    /// the pose, and the pose that it grew from.
    fn branches(&self) -> Vec<f64> {
        let mut out = Vec::with_capacity((1 + 2 * N) * self.planner.order.len());
        for &(tree, index) in &self.planner.order {
            let own = &self.planner.trees[tree];
            out.push(tree as f64);
            out.extend(own.poses[index]);
            out.extend(own.poses[own.parents[index]]);
        }
        out
    }

    /// The worst error along the path, at 400 places.
    fn worst_error(&self) -> f64 {
        let errors = (0..=400).map(|i| {
            let pose = self.world.along(&self.path, f64::from(i) / 400.0);
            self.world.error(&pose).0.abs()
        });
        errors.fold(0.0, f64::max)
    }
}

/// Makes the methods of a search visible in JavaScript, for one number of bones.
macro_rules! search {
    ($name:ident, $bones:literal) => {
        #[wasm_bindgen]
        pub struct $name(Search<$bones>);

        #[wasm_bindgen]
        impl $name {
            /// Goes on for at most `rounds` rounds. Returns whether there is a path.
            pub fn grow(&mut self, rounds: usize) -> bool {
                for _ in 0..rounds {
                    if !self.0.path.is_empty() {
                        break;
                    }
                    self.0.path = self.0.planner.grow(&self.0.world).unwrap_or_default();
                }
                !self.0.path.is_empty()
            }

            /// For each pose in the order in which they were found: number of the tree, the pose,
            /// and the pose that it grew from.
            pub fn branches(&self) -> Vec<f64> {
                self.0.branches()
            }

            /// The corners of the path, or nothing.
            pub fn path(&self) -> Vec<f64> {
                self.0.path.as_flattened().to_vec()
            }

            /// Tries this many shortcuts. Returns how many made the path shorter.
            pub fn shorten(&mut self, tries: usize) -> usize {
                let Search {
                    world,
                    path,
                    random,
                    step,
                    ..
                } = &mut self.0;
                let tries = 0..tries;
                tries.filter(|_| world.shorten(path, *step, random)).count()
            }

            /// Length of the path in radians.
            #[wasm_bindgen(getter)]
            pub fn length(&self) -> f64 {
                length(&self.0.path)
            }

            /// The pose after a part of the path from 0 to 1.
            pub fn along(&self, part: f64) -> Result<Vec<f64>, String> {
                if self.0.path.is_empty() {
                    return Err("there is no path yet".into());
                }
                Ok(self.0.world.along(&self.0.path, part).to_vec())
            }

            /// The largest error of the rule along the path, in radians or meters.
            #[wasm_bindgen(js_name = worstError)]
            pub fn worst_error(&self) -> f64 {
                if self.0.path.is_empty() {
                    return 0.0;
                }
                self.0.worst_error()
            }
        }
    };
}

search!(ArmSearch2, 2);
search!(ArmSearch3, 3);

/// An arm with two bones among obstacles, and the map of its angles.
#[wasm_bindgen]
pub struct ArmMap {
    world: World<2>,
}

#[wasm_bindgen]
impl ArmMap {
    #[wasm_bindgen(constructor)]
    pub fn new(flat: &[f64]) -> Result<Self, String> {
        let arm = Arm {
            lengths: [1.0, 0.8],
            radius: 0.06,
            limits: [[-PI, PI], [-2.7, 2.7]],
        };
        Ok(Self {
            world: World {
                arm,
                obstacles: obstacles(flat)?,
                rule: Rule::Free,
            },
        })
    }

    /// Changes the obstacles.
    #[wasm_bindgen(js_name = setObstacles)]
    pub fn set_obstacles(&mut self, flat: &[f64]) -> Result<(), String> {
        self.world.obstacles = obstacles(flat)?;
        Ok(())
    }

    /// Smallest and largest angle of the first joint, and then of the second one.
    pub fn limits(&self) -> Vec<f64> {
        self.world.arm.limits.as_flattened().to_vec()
    }

    /// Half of the thickness of the arm.
    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f64 {
        self.world.arm.radius
    }

    /// Place of the elbow and of the hand.
    pub fn joints(&self, first: f64, second: f64) -> Vec<f64> {
        let joints = self.world.arm.joints(&[first, second]);
        joints.as_flattened().to_vec()
    }

    /// Both poses that bring the hand to a point.
    pub fn reach(&self, x: f64, y: f64) -> Vec<f64> {
        self.world.arm.reach([x, y]).as_flattened().to_vec()
    }

    /// Free space around the arm in m, and the number of the closest obstacle.
    pub fn clearance(&self, first: f64, second: f64) -> Vec<f64> {
        let (room, obstacle) = self.world.clearance(&[first, second]);
        vec![room, obstacle as f64]
    }

    /// Rows of the map, where each cell holds 0 if the pose is free, or else 1 + the number of the
    /// obstacle. The angle of the first joint grows to the right, and that of the second one up.
    pub fn rows(&self, size: usize, from: usize, count: usize) -> Vec<u8> {
        let size = size.clamp(1, 1000);
        let [[left, right], [bottom, top]] = self.world.arm.limits;
        let middle =
            |i: usize, low: f64, high: f64| low + (high - low) * (i as f64 + 0.5) / size as f64;
        let rows = from..(from + count).min(size);
        let cells = rows.flat_map(|row| (0..size).map(move |column| (row, column)));
        cells
            .map(|(row, column)| {
                let pose = [middle(column, left, right), middle(row, top, bottom)];
                let (room, obstacle) = self.world.clearance(&pose);
                if room > 0.0 { 0 } else { 1 + obstacle as u8 }
            })
            .collect()
    }

    /// Whether the arm can go straight from one pose to another.
    #[wasm_bindgen(js_name = wayIsFree)]
    pub fn way_is_free(&self, from: &[f64], to: &[f64]) -> Result<bool, String> {
        Ok(self.world.way_is_free(&pose(from)?, &pose(to)?))
    }

    /// Prepares a search among the obstacles of this moment.
    pub fn search(
        &self,
        start: &[f64],
        goal: &[f64],
        step: f64,
        seed: u32,
    ) -> Result<ArmSearch2, String> {
        Search::new(self.world.clone(), start, goal, step, seed).map(ArmSearch2)
    }
}

/// An arm with three bones that carries a glass.
#[wasm_bindgen]
pub struct GlassArm {
    world: World<3>,
}

/// Direction of the last bone if the glass is upright: to the right.
const UPRIGHT: f64 = 0.0;

#[wasm_bindgen]
impl GlassArm {
    /// `rule` is `free`, `upright` or `rail`, a line at the given height that holds the hand.
    #[wasm_bindgen(constructor)]
    pub fn new(flat: &[f64], rule: &str, height: f64) -> Result<Self, String> {
        let arm = Arm {
            lengths: [0.9, 0.75, 0.25],
            // Thicker than in the picture, so that the glass has room as well.
            radius: 0.1,
            limits: [[-0.6, PI + 0.6], [-2.7, 2.7], [-2.7, 2.7]],
        };
        let rule = match rule {
            "free" => Rule::Free,
            "upright" => Rule::Direction(UPRIGHT),
            "rail" => Rule::Line {
                normal: [0.0, 1.0],
                offset: height,
            },
            _ => return Err(format!("unknown rule {rule}")),
        };
        Ok(Self {
            world: World {
                arm,
                obstacles: obstacles(flat)?,
                rule,
            },
        })
    }

    /// Smallest and largest angle of each joint.
    pub fn limits(&self) -> Vec<f64> {
        self.world.arm.limits.as_flattened().to_vec()
    }

    /// Half of the thickness of the arm.
    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f64 {
        self.world.arm.radius
    }

    /// Place of the end of each bone.
    pub fn joints(&self, angles: &[f64]) -> Result<Vec<f64>, String> {
        let joints = self.world.arm.joints(&pose(angles)?);
        Ok(joints.as_flattened().to_vec())
    }

    /// How far the glass leans, in radians.
    pub fn tilt(&self, angles: &[f64]) -> Result<f64, String> {
        Ok(pose::<3>(angles)?.iter().sum::<f64>() - UPRIGHT)
    }

    /// The pose with an upright glass and the hand at a point. `left` picks the side of the elbow.
    pub fn reach(&self, x: f64, y: f64, left: bool) -> Vec<f64> {
        let arm = self.world.arm;
        let [a, b, c] = arm.lengths;
        let short = Arm {
            lengths: [a, b],
            radius: arm.radius,
            limits: [arm.limits[0], arm.limits[1]],
        };
        let wrist = [x - c * UPRIGHT.cos(), y - c * UPRIGHT.sin()];
        let [mut first, second] = short.reach(wrist)[usize::from(!left)];
        if first < arm.limits[0][0] {
            first += 2.0 * PI;
        }
        vec![first, second, UPRIGHT - first - second]
    }

    /// Error of a pose, and how much each angle changes it.
    pub fn error(&self, angles: &[f64]) -> Result<Vec<f64>, String> {
        let (error, slope) = self.world.error(&pose(angles)?);
        Ok([&[error], &slope[..]].concat())
    }

    /// Random poses, each moved onto the rule: the pose before, the pose after, and 1 if nothing is
    /// in the way there. Poses that do not work out are left out.
    pub fn cloud(&self, count: usize, seed: u32) -> Vec<f64> {
        let mut random = Pcg32::new(u64::from(seed));
        let limits = self.world.arm.limits;
        let mut out = Vec::new();
        for _ in 0..count.min(20_000) {
            let before = limits.map(|[low, high]| low + (high - low) * random.unit());
            if let Some(after) = self.world.project(before) {
                out.extend(before);
                out.extend(after);
                out.push(f64::from(u8::from(self.world.clearance(&after).0 > 0.0)));
            }
        }
        out
    }

    /// Prepares a search with the rule of this arm.
    pub fn search(
        &self,
        start: &[f64],
        goal: &[f64],
        step: f64,
        seed: u32,
    ) -> Result<ArmSearch3, String> {
        Search::new(self.world.clone(), start, goal, step, seed).map(ArmSearch3)
    }
}

/// How much water stays in a glass that has leaned by an angle, from 0 to 1.
///
/// The glass is flat like the arm, `full` tells how high the water stands, and `slim` how many
/// times the glass is higher than wide.
#[wasm_bindgen(js_name = waterLeft)]
pub fn water_left(tilt: f64, full: f64, slim: f64) -> f64 {
    let tilt = tilt.abs();
    if tilt >= PI / 2.0 {
        return 0.0;
    }
    // The water ends in a level line through the lower edge. Seen from the glass, this line rises
    // by `rise` of the height from one side to the other.
    let rise = tilt.tan() / slim;
    let room = if rise <= 1.0 {
        1.0 - rise / 2.0
    } else {
        0.5 / rise
    };
    (room / full).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BALL: [f64; 5] = [0.0, 1.0, 0.9, 0.25, 0.0];

    #[test]
    fn the_map_agrees_with_the_arm() {
        let map = ArmMap::new(&BALL).unwrap();
        let cells = map.rows(60, 0, 60);
        assert_eq!(cells.len(), 3600);
        assert_eq!(cells[600..1200], map.rows(60, 10, 10));
        let blocked = cells.iter().filter(|&&c| c == 1).count();
        assert!((100..1500).contains(&blocked), "{blocked}");
        // The hand on the middle of the ball, with both elbows.
        for [first, second] in map.reach(1.0, 0.9).as_chunks().0 {
            assert!(map.clearance(*first, *second)[0] < 0.0);
        }
    }

    #[test]
    fn a_search_ends_with_a_path() {
        let map = ArmMap::new(&BALL).unwrap();
        let mut search = map.search(&[1.5, 0.3], &[-0.2, 0.3], 0.15, 1).unwrap();
        assert!(search.path().is_empty() && search.along(0.5).is_err());
        assert!(search.grow(5000));
        let before = search.length();
        assert!(search.shorten(100) > 0 && search.length() < before);
        assert_eq!(search.along(1.0).unwrap(), [-0.2, 0.3]);
        assert_eq!(search.branches().len() % 5, 0);
        assert!(map.search(&[0.7, 0.3], &[0.0, 0.0], 0.15, 1).is_err());
        assert!(map.search(&[0.7], &[0.0, 0.0], 0.15, 1).is_err());
    }

    #[test]
    fn the_glass_stays_upright_only_with_the_rule() {
        // The glass goes from the table onto the shelf above.
        let shelf = [1.0, 0.75, 0.85, 1.6, 0.95];
        let table = [1.0, -2.0, -0.5, 2.0, -0.12];
        let worst = |rule: &str| {
            let arm = GlassArm::new(&[shelf, table].concat(), rule, 0.0).unwrap();
            let (start, goal) = (arm.reach(1.35, 0.35, true), arm.reach(1.15, 1.2, true));
            let mut search = arm.search(&start, &goal, 0.15, 3).unwrap();
            assert!(search.grow(20_000), "{rule}");
            search.shorten(100);
            let tilts = (0..=100).map(|i| {
                let pose = search.along(f64::from(i) / 100.0).unwrap();
                arm.tilt(&pose).unwrap().abs()
            });
            tilts.fold(0.0, f64::max)
        };
        assert!(worst("upright") < 1e-6);
        assert!(worst("free") > 0.3);
    }

    #[test]
    fn water_runs_out_slowly_and_then_fast() {
        assert_eq!(water_left(0.0, 0.8, 1.5), 1.0);
        assert_eq!(water_left(2.0, 0.8, 1.5), 0.0);
        // At this angle, the level goes from one upper edge to the opposite lower one.
        let corner = 1.5_f64.atan();
        assert!((water_left(corner, 0.8, 1.5) - 0.5 / 0.8).abs() < 1e-12);
        let levels: Vec<_> = (0..90)
            .map(|d| water_left(f64::from(d).to_radians(), 0.8, 1.5))
            .collect();
        assert!(levels.windows(2).all(|pair| pair[1] <= pair[0]));
    }
}
