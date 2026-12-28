//! Bindings of `algorithms::gradients` for the page about simulations with slopes.

use algorithms::gradients::simulation::{
    Method, TICK, Try, Wall, Yard, aim, aim_by_luck, find_air, fly, miss, slide,
};
use algorithms::gradients::tape::{Tape, Var};
use algorithms::statistic::Pcg32;
use algorithms::statistic::distributions::normal;
use wasm_bindgen::prelude::*;

/// Reads a fixed count of finite numbers.
fn numbers<const N: usize>(what: &str, given: &[f64]) -> Result<[f64; N], String> {
    match <[f64; N]>::try_from(given) {
        Ok(all) if all.iter().all(|v| v.is_finite()) => Ok(all),
        _ => Err(format!("{what} must be {N} finite numbers")),
    }
}

/// Reads drag and wind.
fn air_of(given: &[f64]) -> Result<[f64; 3], String> {
    let air: [f64; 3] = numbers("the air", given)?;
    if (0.0..=1.0).contains(&air[0]) && air[1].abs().max(air[2].abs()) <= 40.0 {
        Ok(air)
    } else {
        Err("the drag must be from 0 to 1, and the wind at most 40".into())
    }
}

fn method_of(name: &str) -> Result<Method, String> {
    match name {
        "tape" => Ok(Method::Tape),
        "differences" => Ok(Method::Differences),
        _ => Err(format!("unknown method {name}")),
    }
}

/// The way of a thrown ball as x, y and z after each step.
#[wasm_bindgen(js_name = throwPath)]
pub fn throw_path(speed: &[f64], air: &[f64]) -> Result<Vec<f64>, String> {
    let tape = Tape::silent();
    let speed = tape.inputs(numbers::<3>("the speed", speed)?);
    let path = fly(speed, tape.inputs(air_of(air)?)).path;
    Ok(path.iter().flatten().map(|v| v.value).collect())
}

/// Seconds between two places of a throw.
#[wasm_bindgen(js_name = throwTick)]
pub fn throw_tick() -> f64 {
    TICK
}

/// The miss, and its slope for each part of the speed. `method` is `tape` or `differences`.
#[wasm_bindgen(js_name = throwSlope)]
pub fn throw_slope(
    speed: &[f64],
    air: &[f64],
    target: &[f64],
    method: &str,
) -> Result<Vec<f64>, String> {
    let (miss, slope) = miss(
        numbers("the speed", speed)?,
        air_of(air)?,
        numbers("the target", target)?,
        method_of(method)?,
    );
    Ok([miss].into_iter().chain(slope).collect())
}

/// All throws on the way to the target, with 8 numbers each: the speed, the miss, its slope, and
/// the number of throws so far. `method` is `tape`, `differences` or `luck`.
#[wasm_bindgen(js_name = throwSearch)]
pub fn throw_search(
    start: &[f64],
    air: &[f64],
    target: &[f64],
    method: &str,
    most: usize,
    seed: u32,
) -> Result<Vec<f64>, String> {
    let start = numbers("the speed", start)?;
    let air = air_of(air)?;
    let target = numbers("the target", target)?;
    let most = most.min(5000);
    let tries = if method == "luck" {
        aim_by_luck(start, air, target, most, &mut Pcg32::new(u64::from(seed)))
    } else {
        aim(start, air, target, method_of(method)?, most)
    };
    let row = |t: &Try| {
        let [vx, vy, vz] = t.speed;
        let [a, b, c] = t.slope;
        [vx, vy, vz, t.miss, a, b, c, t.throws as f64]
    };
    Ok(tries.iter().flat_map(row).collect())
}

/// Places of a ball that somebody measured, with an error of `noise` meters in each number.
#[wasm_bindgen(js_name = throwSeen)]
pub fn throw_seen(
    speed: &[f64],
    air: &[f64],
    every: usize,
    noise: f64,
    seed: u32,
) -> Result<Vec<f64>, String> {
    let path = throw_path(speed, air)?;
    let mut random = Pcg32::new(u64::from(seed));
    let places = path
        .as_chunks::<3>()
        .0
        .iter()
        .skip(every)
        .step_by(every.max(1));
    Ok(places
        .flatten()
        .map(|v| normal(&mut random, *v, noise.clamp(0.0, 10.0)))
        .collect())
}

/// Finds the air from what was seen. Each guess has drag, wind along x and z, and the typical
/// distance to what was seen.
#[wasm_bindgen(js_name = throwFindAir)]
pub fn throw_find_air(
    speed: &[f64],
    seen: &[f64],
    every: usize,
    start: &[f64],
    rounds: usize,
) -> Result<Vec<f64>, String> {
    let speed = numbers("the speed", speed)?;
    let start = air_of(start)?;
    let seen = seen.as_chunks::<3>().0;
    let guesses = find_air(speed, seen, every.max(1), start, rounds.min(100));
    Ok(guesses
        .iter()
        .flat_map(|([drag, x, z], off)| [*drag, *x, *z, *off])
        .collect())
}

/// A small program on a tape, to look at each line.
#[wasm_bindgen]
pub struct TapeLesson {
    names: Vec<&'static str>,
    /// Value, both input lines and both slopes of each line.
    lines: Vec<f64>,
    /// The slopes after each step of the way back: first without any step, then one line more each.
    back: Vec<Vec<f64>>,
    inputs: usize,
}

#[wasm_bindgen]
impl TapeLesson {
    /// `product` is x · y + sin x. `spring` moves a weight on a spring for three steps of 0.1
    /// seconds, and asks for the square of its place at the end. Its inputs are the stiffness, the
    /// place and the speed.
    #[wasm_bindgen(constructor)]
    pub fn new(program: &str, inputs: &[f64]) -> Result<Self, String> {
        let tape = Tape::new();
        // Each line of the program is one line of the tape, with its name.
        let mut program_lines: Vec<(&str, Var)>;
        let count = match program {
            "product" => {
                let [x, y] = tape.inputs(numbers::<2>("the inputs", inputs)?);
                let product = x * y;
                let sine = x.sin();
                program_lines = vec![
                    ("x", x),
                    ("y", y),
                    ("x · y", product),
                    ("sin x", sine),
                    ("sum", product + sine),
                ];
                2
            }
            "spring" => {
                let [stiffness, mut x, mut v] = tape.inputs(numbers::<3>("the inputs", inputs)?);
                program_lines = vec![("k", stiffness), ("x", x), ("v", v)];
                for _ in 0..3 {
                    let pull = stiffness * x;
                    let change = pull * 0.1;
                    v = v - change;
                    let way = v * 0.1;
                    x = x + way;
                    let round = [("k · x", pull), ("× 0.1", change), ("v", v)];
                    program_lines.extend(round);
                    program_lines.extend([("v × 0.1", way), ("x", x)]);
                }
                program_lines.push(("x²", x.square()));
                3
            }
            _ => return Err(format!("unknown program {program}")),
        };
        let steps = tape.steps();
        let result = program_lines[steps.len() - 1].1;
        let lines = steps
            .iter()
            .zip(&program_lines)
            .flat_map(|(step, (_, var))| {
                let [a, b] = step.from.map(f64::from);
                [var.value, a, b, step.slope[0], step.slope[1]]
            });
        let back = (0..=steps.len())
            .map(|done| {
                let first = steps.len() - done;
                tape.backward_down_to(&[(result, 1.0)], first)
                    .all()
                    .to_vec()
            })
            .collect();
        Ok(Self {
            names: program_lines.iter().map(|(name, _)| *name).collect(),
            lines: lines.collect(),
            back,
            inputs: count,
        })
    }

    /// Number of inputs. They are the first lines.
    #[wasm_bindgen(getter)]
    pub fn inputs(&self) -> usize {
        self.inputs
    }

    /// What each line calculates.
    pub fn names(&self) -> Vec<String> {
        self.names.iter().map(|name| (*name).to_owned()).collect()
    }

    /// For each line: value, the lines of both inputs, and the slope for each of them.
    pub fn lines(&self) -> Vec<f64> {
        self.lines.clone()
    }

    /// The slopes after the way back has done this number of lines.
    pub fn slopes(&self, done: usize) -> Vec<f64> {
        self.back[done.min(self.back.len() - 1)].clone()
    }
}

/// Reads the kind of wall: `step`, `moment` or `soft`.
fn wall_of(name: &str, softness: f64) -> Result<Wall, String> {
    match name {
        "step" => Ok(Wall::EachStep),
        "moment" => Ok(Wall::ExactMoment),
        "soft" if (1e-4..=1.0).contains(&softness) => Ok(Wall::Soft(softness)),
        _ => Err(format!("unknown wall {name}")),
    }
}

fn steps_of(time: f64, step: f64) -> Result<usize, String> {
    if (1e-4..=1.0).contains(&step) && (0.0..=10.0).contains(&time) {
        Ok((time / step).round() as usize)
    } else {
        Err("the step must be from 0.0001 to 1 s, and the time at most 10 s".into())
    }
}

/// Places of a puck after each step. It slides with 1 m/s towards a wall at 0.
#[wasm_bindgen(js_name = puckWay)]
pub fn puck_way(
    start: f64,
    wall: &str,
    softness: f64,
    step: f64,
    time: f64,
) -> Result<Vec<f64>, String> {
    let tape = Tape::silent();
    let steps = steps_of(time, step)?;
    let way = slide(
        tape.input(start),
        1.0,
        wall_of(wall, softness)?,
        step,
        steps,
    );
    Ok(way.iter().map(|x| x.value).collect())
}

/// Start, end and slope of the end for `count` starts between two places.
#[wasm_bindgen(js_name = puckEnds)]
pub fn puck_ends(
    from: f64,
    to: f64,
    count: usize,
    wall: &str,
    softness: f64,
    step: f64,
    time: f64,
) -> Result<Vec<f64>, String> {
    let steps = steps_of(time, step)?;
    let wall = wall_of(wall, softness)?;
    let mut tape = Tape::new();
    let mut out = Vec::with_capacity(3 * count);
    for i in 0..count.min(2000) {
        tape.clear();
        let part = i as f64 / (count.max(2) - 1) as f64;
        let start = tape.input(from + part * (to - from));
        let end = slide(start, 1.0, wall, step, steps)[steps];
        out.extend([start.value, end.value, tape.backward(end).of(start)]);
    }
    Ok(out)
}

/// A yard with a wall, and somebody who throws balls at 12 m/s. All angles are in degrees.
#[wasm_bindgen]
pub struct ThrowYard {
    yard: Yard,
}

#[wasm_bindgen]
impl ThrowYard {
    /// Distance and height of the wall in meters.
    #[wasm_bindgen(constructor)]
    pub fn new(wall: f64, height: f64) -> Result<Self, String> {
        if !(0.1..=100.0).contains(&wall) || !(0.0..=100.0).contains(&height) {
            return Err("the wall must be at most 100 m away and 100 m high".into());
        }
        Ok(Self {
            yard: Yard {
                speed: 12.0,
                wall,
                height,
            },
        })
    }

    /// For `count` angles from 0 to 90 degrees: the angle, the distance and the average distance.
    pub fn curve(&self, spread: f64, count: usize) -> Vec<f64> {
        let last = (count.clamp(2, 1000) - 1) as f64;
        // All averages share the same throws, four for each degree.
        let throws = |i: i32| {
            (
                0.25 * f64::from(i),
                self.yard.at((0.25 * f64::from(i)).to_radians()).0,
            )
        };
        let throws: Vec<(f64, f64)> = (-360..=720).map(throws).collect();
        let average = |angle: f64| {
            let (mut sum, mut weights) = (0.0, 0.0);
            for (other, distance) in &throws {
                let weight = (-0.5 * ((other - angle) / spread).powi(2)).exp();
                sum += weight * distance;
                weights += weight;
            }
            sum / weights
        };
        (0..count.clamp(2, 1000))
            .flat_map(|i| {
                let angle = 90.0 * i as f64 / last;
                [angle, self.yard.at(angle.to_radians()).0, average(angle)]
            })
            .collect()
    }

    /// The average distance, the slope of this average, the average of the slopes, and distance
    /// and slope without any spread. Slopes are in meters for each degree.
    pub fn average(&self, angle: f64, spread: f64) -> Vec<f64> {
        let spread = spread.clamp(0.1, 45.0).to_radians();
        let (distance, estimate) = self.yard.average(angle.to_radians(), spread);
        let (value, slope) = self.yard.at(angle.to_radians());
        let slopes = [estimate.from_distances, estimate.from_slopes, slope].map(f64::to_radians);
        vec![distance, slopes[0], slopes[1], value, slopes[2]]
    }

    /// Both estimates of the slope from random throws, and then the angle of each throw.
    pub fn estimate(&self, angle: f64, spread: f64, throws: usize, seed: u32) -> Vec<f64> {
        let random = &mut Pcg32::new(u64::from(seed));
        let spread = spread.clamp(0.1, 45.0).to_radians();
        let throws = throws.min(10_000);
        let (angles, estimate) = self
            .yard
            .estimate(angle.to_radians(), spread, throws, random);
        [estimate.from_distances, estimate.from_slopes]
            .into_iter()
            .map(f64::to_radians)
            .chain(angles.into_iter().map(f64::to_degrees))
            .collect()
    }

    /// The way of one ball as distance and height.
    pub fn path(&self, angle: f64) -> Vec<f64> {
        let path = self.yard.path(angle.to_radians(), 40);
        path.into_flattened()
    }

    /// The angles of a search that goes uphill along one of the estimates.
    pub fn climb(
        &self,
        start: f64,
        spread: f64,
        throws: usize,
        steps: usize,
        from_slopes: bool,
        seed: u32,
    ) -> Vec<f64> {
        let random = &mut Pcg32::new(u64::from(seed));
        let spread = spread.clamp(0.1, 45.0).to_radians();
        let (throws, steps) = (throws.min(1000), steps.min(1000));
        let start = start.to_radians();
        self.yard
            .climb(start, spread, throws, steps, from_slopes, random)
            .into_iter()
            .map(f64::to_degrees)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_a_lesson_has_its_name_and_value() {
        for (program, inputs) in [
            ("product", vec![2.0, 3.0]),
            ("spring", vec![4.0, 1.0, -0.5]),
        ] {
            let lesson = TapeLesson::new(program, &inputs).unwrap();
            let count = lesson.names().len();
            assert_eq!(lesson.lines().len(), 5 * count);
            assert_eq!(lesson.slopes(count).len(), count);
            // Each value follows from the values and slopes of its inputs, if the inputs move.
            let small = 1e-6;
            for i in 0..inputs.len() {
                let mut moved = inputs.clone();
                moved[i] += small;
                let other = TapeLesson::new(program, &moved).unwrap().lines();
                let change = (other[5 * (count - 1)] - lesson.lines()[5 * (count - 1)]) / small;
                assert!((change - lesson.slopes(count)[i]).abs() < 1e-4);
            }
        }
        // x · y + sin x at (2, 3): y + cos x and x.
        let lesson = TapeLesson::new("product", &[2.0, 3.0]).unwrap();
        assert!((lesson.lines()[20] - (6.0 + 2_f64.sin())).abs() < 1e-15);
        assert_eq!(lesson.slopes(5)[..2], [3.0 + 2_f64.cos(), 2.0]);
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(TapeLesson::new("cube", &[1.0]).is_err());
        assert!(TapeLesson::new("product", &[1.0]).is_err());
        assert!(throw_path(&[1.0, 2.0], &[0.0; 3]).is_err());
        assert!(throw_path(&[1.0, 2.0, f64::NAN], &[0.0; 3]).is_err());
        assert!(throw_slope(&[1.0; 3], &[-1.0, 0.0, 0.0], &[1.0; 2], "tape").is_err());
        assert!(throw_slope(&[1.0; 3], &[0.0; 3], &[1.0; 2], "magic").is_err());
        assert!(puck_way(1.0, "brick", 0.1, 0.1, 1.0).is_err());
        assert!(puck_way(1.0, "step", 0.1, 0.0, 1.0).is_err());
        assert!(ThrowYard::new(0.0, 1.0).is_err());
    }
}

/// Runs a smooth friction + bumper-restitution slide and returns interleaved `[x, v]` pairs.
#[wasm_bindgen(js_name = frictionSlidePath)]
#[must_use]
pub fn friction_slide_path(
    v0: f64,
    mu: f64,
    restitution: f64,
    slope_deg: f64,
    wall_x: f64,
) -> Vec<f64> {
    let tape = Tape::silent();
    let path = algorithms::gradients::simulation::slide_with_friction(
        tape.input(v0),
        tape.input(mu.clamp(0.05, 1.5)),
        tape.input(restitution.clamp(0.05, 0.98)),
        slope_deg.clamp(-15.0, 20.0),
        wall_x.clamp(2.0, 14.0),
        0.03,
        90,
    );
    path.into_iter()
        .flat_map(|[x, v]| [x.value, v.value])
        .collect()
}

/// Uses reverse-mode autodiff to optimize launch speed `v0` for a target stopping position.
/// Returns interleaved `[v0, x_end, loss]` triples.
#[wasm_bindgen(js_name = optimizeFrictionShot)]
#[must_use]
pub fn optimize_friction_shot_wasm(
    start_v0: f64,
    mu: f64,
    restitution: f64,
    slope_deg: f64,
    wall_x: f64,
    target_x: f64,
    iters: usize,
) -> Vec<f64> {
    algorithms::gradients::simulation::optimize_friction_shot(
        start_v0.clamp(0.5, 15.0),
        mu.clamp(0.05, 1.5),
        restitution.clamp(0.05, 0.98),
        slope_deg.clamp(-15.0, 20.0),
        wall_x.clamp(2.0, 14.0),
        target_x.clamp(0.5, 11.0),
        iters.min(60),
    )
    .into_flattened()
}

/// Uses reverse-mode autodiff to recover unknown `(mu, restitution)` from observed stopping spots.
/// Returns interleaved `[mu_guess, e_guess, rmse]` triples.
#[wasm_bindgen(js_name = identifyFrictionParams)]
#[must_use]
pub fn identify_friction_params_wasm(
    start_mu: f64,
    start_e: f64,
    true_mu: f64,
    true_e: f64,
    slope_deg: f64,
    wall_x: f64,
    iters: usize,
) -> Vec<f64> {
    algorithms::gradients::simulation::identify_friction_params(
        start_mu.clamp(0.05, 1.2),
        start_e.clamp(0.05, 0.95),
        true_mu.clamp(0.05, 1.2),
        true_e.clamp(0.05, 0.95),
        slope_deg.clamp(-15.0, 20.0),
        wall_x.clamp(2.0, 14.0),
        iters.min(60),
    )
    .into_flattened()
}
