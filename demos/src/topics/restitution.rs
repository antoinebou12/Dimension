//! Bindings of `algorithms::mechanics::restitution`.

use algorithms::mechanics::restitution::{self, Ball, BounceMap, Room};
use wasm_bindgen::prelude::*;

use super::rough_contact::within;

/// Radius of all balls in meters.
const RADIUS: f64 = 0.1;
/// More balls than this would only be in each other's way.
const MOST: usize = 40;

/// The coefficients of a floor by name, for places from 0 to 1 along both sides.
fn pattern(name: &str, x: f64, z: f64) -> Option<f64> {
    let from_middle = (2.0 * x - 1.0).hypot(2.0 * z - 1.0);
    Some(match name {
        "zones" => [0.9, 0.75, 0.55, 0.25][(4.0 * x).min(3.0) as usize],
        "slope" => 0.15 + 0.8 * x,
        "checker" => [0.9, 0.35][((4.0 * x) as usize + (4.0 * z) as usize) % 2],
        "hill" => 0.25 + 0.7 * (-2.2 * from_middle * from_middle).exp(),
        _ => return None,
    })
}

/// Balls that bounce on a floor with a map of its coefficient of restitution.
#[wasm_bindgen]
pub struct BounceRoom {
    room: Room,
}

#[wasm_bindgen]
impl BounceRoom {
    /// The floor has `width × depth` meters and `columns × rows` cells. Its `pattern` is `zones`,
    /// `slope`, `checker` or `hill`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        width: f64,
        depth: f64,
        columns: usize,
        rows: usize,
        pattern: &str,
    ) -> Result<Self, String> {
        let size = [
            within(width, 0.5, 100.0, "the width")?,
            within(depth, 0.5, 100.0, "the depth")?,
        ];
        let cells = [columns.clamp(1, 200), rows.clamp(1, 200)];
        let mut made = Self {
            room: Room::new(BounceMap::new(size, cells, |_, _| 0.5)),
        };
        made.lay(pattern)?;
        Ok(made)
    }

    /// Lays another floor with the same size.
    pub fn lay(&mut self, name: &str) -> Result<(), String> {
        pattern(name, 0.0, 0.0).ok_or_else(|| format!("no floor is called {name}"))?;
        let ([width, depth], cells) = (self.room.floor.size(), self.room.floor.cells());
        self.room.floor = BounceMap::new([width, depth], cells, |x, z| {
            pattern(name, x / width, z / depth).unwrap_or(0.5)
        });
        Ok(())
    }

    /// Gives all cells the same coefficient.
    pub fn fill(&mut self, restitution: f64) {
        let floor = &self.room.floor;
        self.room.floor = BounceMap::new(floor.size(), floor.cells(), |_, _| restitution);
    }

    /// Gives a coefficient to all cells in a circle.
    pub fn paint(&mut self, x: f64, z: f64, radius: f64, restitution: f64) {
        self.room.floor.paint([x, z], radius, restitution);
    }

    /// Takes away all balls and starts a new time.
    pub fn clear(&mut self) {
        self.room = Room::new(self.room.floor.clone());
    }

    /// Adds a ball whose lowest point is at `height`, unless there are too many.
    pub fn add(&mut self, x: f64, z: f64, height: f64, vx: f64, vz: f64) -> Result<(), String> {
        let [width, depth] = self.room.floor.size();
        let place = [
            within(x, 0.0, width, "x")?.clamp(RADIUS, width - RADIUS),
            within(height, 0.0, 100.0, "the height")? + RADIUS,
            within(z, 0.0, depth, "z")?.clamp(RADIUS, depth - RADIUS),
        ];
        let velocity = [
            within(vx, -20.0, 20.0, "the speed")?,
            0.0,
            within(vz, -20.0, 20.0, "the speed")?,
        ];
        if self.room.balls.len() < MOST {
            self.room.balls.push(Ball::new(place, velocity, RADIUS));
        }
        Ok(())
    }

    pub fn step(&mut self, seconds: f64) {
        if seconds > 0.0 && seconds.is_finite() {
            // Balls look for each other after each part.
            for _ in 0..4 {
                self.room.step(0.25 * seconds.min(1.0));
            }
        }
    }

    #[wasm_bindgen(getter)]
    pub fn time(&self) -> f64 {
        self.room.time()
    }

    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f64 {
        RADIUS
    }

    /// For each ball: x, y, z, the height that it can still reach, and 1 if it rests.
    pub fn balls(&self) -> Vec<f64> {
        let one = |ball: &Ball| {
            let [x, y, z] = ball.place;
            let reach = ball.reach(self.room.gravity);
            [x, y, z, reach, f64::from(u8::from(ball.rests))]
        };
        self.room.balls.iter().flat_map(one).collect()
    }

    /// For each hit of a ball: the time, x and z, the coefficient, and the height that follows.
    pub fn hits(&self, ball: usize) -> Vec<f64> {
        self.room.balls.get(ball).map_or_else(Vec::new, |ball| {
            ball.hits
                .iter()
                .flat_map(|h| [h.time, h.place[0], h.place[1], h.restitution, h.height])
                .collect()
        })
    }

    /// Places x, y and z of a ball at the top of each flight. The first one is its start.
    pub fn tops(&self, ball: usize) -> Vec<f64> {
        self.room
            .balls
            .get(ball)
            .map_or_else(Vec::new, |ball| ball.tops.as_flattened().to_vec())
    }

    /// The coefficients of all cells, row by row.
    pub fn floor(&self) -> Vec<f64> {
        self.room.floor.values().to_vec()
    }

    /// The coefficient at a place.
    pub fn at(&self, x: f64, z: f64) -> f64 {
        self.room.floor.at(x, z)
    }

    /// Energy of all balls in joules for each kilogram of a ball.
    #[wasm_bindgen(getter)]
    pub fn energy(&self) -> f64 {
        self.room.energy()
    }
}

/// Seconds until a ball that falls from a height has stopped bouncing.
#[wasm_bindgen(js_name = bounceStopsAfter)]
pub fn bounce_stops_after(height: f64, restitution: f64) -> f64 {
    restitution::stops_after(height, restitution.min(0.9999), 9.81)
}
