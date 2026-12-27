//! Bindings of `algorithms::mechanics::ccd`.

use algorithms::mechanics::ccd::{self, Ball, Balls, TurningBox, Way};
use wasm_bindgen::prelude::*;

/// The same balls in two rooms. In one, the program looks for walls only after each step.
#[wasm_bindgen]
pub struct CcdRooms {
    after: Balls,
    along: Balls,
    hits: usize,
}

const WIDE: f64 = 1.5;
const HIGH: f64 = 1.0;

#[wasm_bindgen]
impl CcdRooms {
    /// A room with `count` balls of a `radius` that fly with `speed`, and thin walls.
    #[wasm_bindgen(constructor)]
    pub fn new(count: usize, radius: f64, speed: f64) -> Result<Self, String> {
        if !(1..=200).contains(&count)
            || !(0.01..=0.1).contains(&radius)
            || !(0.0..=1e4).contains(&speed)
        {
            return Err(format!(
                "no room for {count} balls of {radius} m with {speed} m/s"
            ));
        }
        let corners = [[-WIDE, -HIGH], [WIDE, -HIGH], [WIDE, HIGH], [-WIDE, HIGH]];
        let mut walls: Vec<_> = (0..4).map(|i| [corners[i], corners[(i + 1) % 4]]).collect();
        walls.extend([[[-0.5, -HIGH], [-0.5, 0.25]], [[0.5, HIGH], [0.5, -0.25]]]);
        // The golden angle spreads the directions evenly.
        let ball = |i: usize| {
            let (sin, cos) = (0.4 + 2.399_963 * i as f64).sin_cos();
            let at = [-1.0 + 0.09 * (i % 5) as f64, -0.5 + 0.12 * (i / 5) as f64];
            Ball {
                at,
                speed: [speed * cos, speed * sin],
            }
        };
        let room = Balls {
            balls: (0..count).map(ball).collect(),
            radius,
            walls,
        };
        Ok(Self {
            after: room.clone(),
            along: room,
            hits: 0,
        })
    }

    pub fn step(&mut self, seconds: f64) {
        self.after.step_and_look(seconds);
        self.hits += self.along.step_to_hits(seconds, 100);
    }

    /// Both ends of each wall.
    pub fn walls(&self) -> Vec<f64> {
        self.along.walls.as_flattened().as_flattened().to_vec()
    }

    /// Places of the balls of one of the rooms.
    pub fn balls(&self, along: bool) -> Vec<f64> {
        self.room(along).balls.iter().flat_map(|b| b.at).collect()
    }

    /// Number of balls that are outside.
    pub fn lost(&self, along: bool) -> usize {
        let outside = |b: &&Ball| b.at[0].abs() > WIDE || b.at[1].abs() > HIGH;
        self.room(along).balls.iter().filter(outside).count()
    }

    /// Number of hits in the room with sweeps.
    #[wasm_bindgen(getter)]
    pub fn hits(&self) -> usize {
        self.hits
    }

    fn room(&self, along: bool) -> &Balls {
        if along { &self.along } else { &self.after }
    }
}

/// Reads start and end of a point and of both ends of an edge from twelve numbers.
fn ways(numbers: &[f64]) -> Result<(Way, [Way; 2]), String> {
    let way = |k: usize| Way {
        from: [numbers[4 * k], numbers[4 * k + 1]],
        to: [numbers[4 * k + 2], numbers[4 * k + 3]],
    };
    if numbers.len() == 12 {
        Ok((way(0), [way(1), way(2)]))
    } else {
        Err(format!("12 numbers are needed, not {}", numbers.len()))
    }
}

/// Time of the hit and where on the edge it is, or nothing.
#[wasm_bindgen(js_name = ccdHit)]
pub fn ccd_hit(numbers: &[f64]) -> Result<Vec<f64>, String> {
    let (point, edge) = ways(numbers)?;
    Ok(ccd::point_edge_hit(point, edge).map_or(Vec::new(), |hit| vec![hit.time, hit.along]))
}

/// The three numbers of the equation for the area.
#[wasm_bindgen(js_name = ccdEquation)]
pub fn ccd_equation(numbers: &[f64]) -> Result<Vec<f64>, String> {
    let (point, edge) = ways(numbers)?;
    Ok(ccd::area_equation(point, edge).to_vec())
}

/// Time and distance of each safe jump of a turning box.
#[wasm_bindgen(js_name = ccdJumps)]
pub fn ccd_jumps(
    distance: f64,
    speed: f64,
    angle: f64,
    turn: f64,
    width: f64,
    height: f64,
) -> Vec<f64> {
    let shape = TurningBox {
        distance,
        speed,
        angle,
        turn,
        half: [0.5 * width, 0.5 * height],
    };
    ccd::advance_box(&shape, 1e-3, 200)
        .iter()
        .flat_map(|j| [j.time, j.distance])
        .collect()
}
