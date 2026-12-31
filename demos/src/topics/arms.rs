//! Bindings of `algorithms::robots` for the pages about arms: where the hand is, where it can go, how
//! well it moves there, and what an arm with a joint too many can do.

use algorithms::robots::chain::{Chain, Link, product_of_exponentials};
use algorithms::robots::manipulability::{Damping, Ellipsoid, drive, reach};
use algorithms::robots::redundancy::{Holder, Wish};
use algorithms::robots::workspace::{FlatArm, ReachMap};
use wasm_bindgen::prelude::*;

use super::rough_contact::within;
use super::urdf::numbers;

/// The arms by name.
fn arm(name: &str) -> Result<Chain, String> {
    Ok(match name {
        "flat" => Chain::flat(&[0.5, 0.35]),
        "elbow" => Chain::elbow(HEIGHT, UPPER, FORE),
        "scara" => Chain::scara(),
        "puma" => Chain::puma560(),
        "ur5" => Chain::ur5(),
        "seven" => Chain::seven(),
        _ => return Err(format!("unknown arm {name}")),
    })
}

// Sizes of the arm on the page about ellipsoids, in meters.
const HEIGHT: f64 = 0.35;
const UPPER: f64 = 0.5;
const FORE: f64 = 0.4;

/// An arm that is described by a table of Denavit and Hartenberg.
#[wasm_bindgen]
pub struct SerialArm {
    chain: Chain,
}

#[wasm_bindgen]
impl SerialArm {
    /// `name` is `flat`, `elbow`, `scara`, `puma`, `ur5` or `seven`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<Self, String> {
        Ok(Self { chain: arm(name)? })
    }

    /// For each joint θ, d, a and α, then 1 if it slides, and the ends of its range.
    pub fn table(&self) -> Vec<f64> {
        let links = self.chain.links.iter();
        links
            .flat_map(|link| {
                let [theta, d, a, alpha] = link.numbers(0.0);
                let slides = f64::from(u8::from(link.slides));
                [theta, d, a, alpha, slides, link.range[0], link.range[1]]
            })
            .collect()
    }

    /// The frames of the base, of every link and of the hand, 12 numbers each.
    pub fn frames(&self, positions: &[f64]) -> Vec<f64> {
        let frames = self.chain.frames(positions);
        frames.iter().flat_map(numbers).collect()
    }

    /// The frame of link number `link` while it makes its four moves, seen from the base.
    pub fn partly(&self, positions: &[f64], link: usize, moves: f64) -> Result<Vec<f64>, String> {
        let here = self.chain.links.get(link).ok_or("no such link")?;
        let before = self.chain.frames(positions)[link];
        let at = positions.get(link).copied().unwrap_or(0.0);
        Ok(numbers(&before.then(&here.partly(at, moves))).to_vec())
    }

    /// The screw of every joint: its axis, or zeros if it slides, and the speed at the origin.
    pub fn screws(&self) -> Vec<f64> {
        let screws = self.chain.screws().0;
        screws
            .iter()
            .flat_map(|s| [s.turn, s.shift].concat())
            .collect()
    }

    /// The pose of the hand by the product of exponentials.
    #[wasm_bindgen(js_name = handByScrews)]
    pub fn hand_by_screws(&self, positions: &[f64]) -> Vec<f64> {
        let (screws, home) = self.chain.screws();
        numbers(&product_of_exponentials(&screws, &home, positions)).to_vec()
    }

    /// The axes of the ellipsoid of speeds, three numbers each, and then their sizes in m/s for each
    /// rad/s, from the longest to the shortest.
    pub fn ellipsoid(&self, positions: &[f64]) -> Vec<f64> {
        let columns = self.chain.jacobian(positions);
        let shifts = columns.iter().map(|c| [c[0], c[1], c[2]]);
        let speeds = Ellipsoid::of_speeds(&shifts.collect::<Vec<_>>());
        [speeds.axes.concat(), speeds.sizes.to_vec()].concat()
    }

    /// Positions of the joints that bring the hand close to a point, from positions nearby.
    pub fn reach(&self, positions: &[f64], x: f64, y: f64, z: f64, rounds: usize) -> Vec<f64> {
        reach(&self.chain, positions, [x, y, z], rounds.min(400))
    }

    /// Yoshikawa's measure of the arm `elbow` in a plane through its waist: `columns` × `rows` numbers
    /// from the lower left, for a distance from the axis up to `far` and a height from `low` to `high`.
    /// It is NaN where the hand cannot be.
    #[wasm_bindgen(js_name = measureMap)]
    pub fn measure_map(columns: usize, rows: usize, far: f64, low: f64, high: f64) -> Vec<f32> {
        let arm = Chain::elbow(HEIGHT, UPPER, FORE);
        let plane = FlatArm {
            lengths: [UPPER, FORE, 0.0],
        };
        let (columns, rows) = (columns.min(400), rows.min(400));
        let mut map = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            let z = low + (high - low) * (row as f64 + 0.5) / rows as f64;
            for column in 0..columns {
                let x = far * (column as f64 + 0.5) / columns as f64;
                let measure = plane.pose([x, z - HEIGHT], 0.0, 1.0).map(|[a, b, _]| {
                    let columns = arm.jacobian(&[0.0, a, b]);
                    let shifts = columns.iter().map(|c| [c[0], c[1], c[2]]);
                    Ellipsoid::of_speeds(&shifts.collect::<Vec<_>>()).measure()
                });
                map.push(measure.map_or(f32::NAN, |m| m as f32));
            }
        }
        map
    }

    /// Moves the hand along a straight line within `seconds`, see [`drive`]. For each of `count`
    /// moments: positions and speeds of the joints, error of the hand in meters and length of the
    /// shortest axis of the ellipsoid. With `near` above 0, the damping is only there where this
    /// axis is shorter.
    #[allow(clippy::too_many_arguments)] // plain numbers are the cheapest thing to pass from JavaScript
    pub fn drive(
        &self,
        positions: &[f64],
        line: &[f64],
        seconds: f64,
        damping: f64,
        near: f64,
        limit: f64,
        count: usize,
    ) -> Result<Vec<f64>, String> {
        /// Seconds of one step.
        const DT: f64 = 1.0 / 1000.0;
        let line: [f64; 6] = line.try_into().map_err(|_| "a line needs six numbers")?;
        let [a, b, c, d, e, f] = line;
        let damping = within(damping, 0.0, 10.0, "the damping")?;
        let damping = if near > 0.0 {
            Damping::Near {
                near,
                most: damping,
            }
        } else {
            Damping::Constant(damping)
        };
        let steps = (within(seconds, 0.1, 20.0, "the time")? / DT) as usize;
        let ends = [[a, b, c], [d, e, f]];
        let moments = drive(&self.chain, positions, ends, (steps, DT), damping, limit);
        let count = count.clamp(2, 2000);
        let picked = (0..count).map(|i| &moments[i * (moments.len() - 1) / (count - 1)]);
        Ok(picked
            .flat_map(|m| [&m.positions[..], &m.speeds, &[m.error, m.shortest]].concat())
            .collect())
    }
}

/// An arm with seven joints that holds its hand and moves its elbow.
#[wasm_bindgen]
pub struct RedundantArm {
    holder: Holder,
}

#[wasm_bindgen]
impl RedundantArm {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let start = [0.0, 0.75, 0.0, -1.45, 0.0, 0.9, 0.0];
        Self {
            holder: Holder::new(Chain::seven(), start.to_vec()),
        }
    }

    pub fn positions(&self) -> Vec<f64> {
        self.holder.positions.clone()
    }

    /// The largest turn of each joint. The smallest is its opposite.
    pub fn ranges(&self) -> Vec<f64> {
        let links = self.holder.chain.links.iter();
        links.map(|link| link.range[1]).collect()
    }

    pub fn frames(&self) -> Vec<f64> {
        let frames = self.holder.chain.frames(&self.holder.positions);
        frames.iter().flat_map(numbers).collect()
    }

    /// What the free motion is for: `nothing`, `elbow` with an angle, `middle`, or `away` with the
    /// middle of a ball and its radius.
    pub fn wish(&mut self, kind: &str, values: &[f64]) -> Result<(), String> {
        self.holder.wish = match (kind, values) {
            ("nothing", _) => Wish::Nothing,
            ("middle", _) => Wish::Middle,
            ("elbow", [angle]) => Wish::Elbow(*angle),
            ("away", [x, y, z, radius]) => Wish::Away([*x, *y, *z], *radius),
            _ => return Err(format!("unknown wish {kind}")),
        };
        Ok(())
    }

    /// Moves the goal of the hand. It keeps its direction.
    #[wasm_bindgen(js_name = moveGoal)]
    pub fn move_goal(&mut self, x: f64, y: f64, z: f64) {
        self.holder.goal.place = [x, y, z];
    }

    /// Moves for `dt` seconds. Returns the error of the hand in meters and in radians.
    pub fn step(&mut self, dt: f64) -> Vec<f64> {
        self.holder.step(dt.clamp(0.0, 0.05)).to_vec()
    }

    /// The circle of the elbow: its middle, its axis, the direction to its highest point, its radius,
    /// and the angle of the elbow on it.
    pub fn circle(&self) -> Vec<f64> {
        let Some(circle) = self.holder.elbow_circle() else {
            return Vec::new();
        };
        let elbow = self.holder.chain.frames(&self.holder.positions)[3].place;
        let numbers = [circle.radius, circle.angle(elbow)];
        [&circle.middle[..], &circle.axis, &circle.up, &numbers].concat()
    }

    /// Meters between a ball and the middle lines of the upper arm and the forearm.
    pub fn room(&self, x: f64, y: f64, z: f64, radius: f64) -> f64 {
        self.holder.room([x, y, z], radius)
    }
}

/// Small cubes with the share of the directions from which a hand can reach them.
#[wasm_bindgen]
pub struct WorkspaceMap {
    chain: Chain,
    map: ReachMap,
}

#[wasm_bindgen]
impl WorkspaceMap {
    /// `name` is `puma`, `ur5` or `scara`. The first two can bend their wrist up to `bend` radians to
    /// each side. The region is cut into `side` cubes along each edge.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, bend: f64, side: usize) -> Result<Self, String> {
        let mut chain = arm(name)?;
        let bend = within(bend, 0.0, std::f64::consts::PI, "the angle of the wrist")?;
        let (middle, half) = match name {
            "scara" => ([0.0, 0.0, 0.2], 0.66),
            "puma" => ([0.0; 3], 1.08),
            _ => ([0.0, 0.0, 0.09], 1.08),
        };
        if name != "scara" {
            let wrist = &mut chain.links;
            wrist[4].range = [-bend, bend];
            if name == "puma" {
                // A tool. Without it, the hand would be in the middle of the wrist.
                wrist[5].d = 0.12;
            }
        }
        Ok(Self {
            chain,
            map: ReachMap::new(middle, half, side.clamp(4, 40), 7),
        })
    }

    /// Tries more random poses.
    pub fn add(&mut self, count: usize) {
        self.map.add(&self.chain, count);
    }

    #[wasm_bindgen(getter)]
    pub fn samples(&self) -> f64 {
        self.map.samples() as f64
    }

    /// Length of the edge of a cube in meters.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> f64 {
        self.map.size()
    }

    /// Middle of each cube that the hand has reached, and its share of the directions.
    pub fn reached(&self) -> Vec<f32> {
        let cubes = self.map.reached();
        cubes
            .flat_map(|([x, y, z], share)| [x, y, z, share].map(|v| v as f32))
            .collect()
    }
}

/// Distances from the base that a flat arm with three links can reach, and then the smallest and the
/// largest distance of each ring where its hand can point everywhere.
#[wasm_bindgen(js_name = flatRings)]
pub fn flat_rings(a: f64, b: f64, hand: f64) -> Vec<f64> {
    let arm = FlatArm {
        lengths: [a, b, hand],
    };
    [vec![arm.reachable()], arm.dexterous()].concat().concat()
}

/// Angles that its hand can have with the line from the base to its tip, or nothing.
#[wasm_bindgen(js_name = flatDirections)]
pub fn flat_directions(a: f64, b: f64, hand: f64, distance: f64) -> Vec<f64> {
    let arm = FlatArm {
        lengths: [a, b, hand],
    };
    arm.directions(distance).map_or_else(Vec::new, Vec::from)
}

/// Angles of its hinges for a place of the tip and a direction of the hand, or nothing. `side` is 1 or
/// −1 for the two ways to bend the elbow.
#[wasm_bindgen(js_name = flatPose)]
pub fn flat_pose(a: f64, b: f64, hand: f64, x: f64, y: f64, direction: f64, side: f64) -> Vec<f64> {
    let arm = FlatArm {
        lengths: [a, b, hand],
    };
    arm.pose([x, y], direction, side)
        .map_or_else(Vec::new, Vec::from)
}

/// The frame of a single link after some of its four moves, see [`Link::partly`]. The angles are in
/// radians.
#[wasm_bindgen(js_name = linkFrame)]
pub fn link_frame(theta: f64, d: f64, a: f64, alpha: f64, moves: f64) -> Vec<f64> {
    let link = Link::hinge(a, alpha, d, std::f64::consts::PI);
    numbers(&link.partly(theta, moves)).to_vec()
}
