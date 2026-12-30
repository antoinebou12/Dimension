//! Balls that hit cans, and a finger that presses into the wall of one.

use super::shell::material;
use super::{check, check_index};
use algorithms::simulation::impact::{Ball, Block, Finger, Phase, Range, Target, arch, can};
use wasm_bindgen::prelude::*;

fn floats(points: &[[f64; 3]]) -> Vec<f32> {
    points.iter().flatten().map(|x| *x as f32).collect()
}

fn numbers(triangles: &[[usize; 3]]) -> Vec<u32> {
    triangles.iter().flatten().map(|i| *i as u32).collect()
}

fn vector(name: &str, numbers: &[f64]) -> Result<[f64; 3], String> {
    match numbers {
        &[x, y, z] if x.is_finite() && y.is_finite() && z.is_finite() => Ok([x, y, z]),
        _ => Err(format!("{name} has three numbers")),
    }
}

fn block(numbers: &[f64]) -> Result<Block, String> {
    let (low, high) = numbers.split_at(numbers.len().min(3));
    let (low, high) = (
        vector("the low corner", low)?,
        vector("the high corner", high)?,
    );
    if (0..3).any(|k| low[k] >= high[k]) {
        return Err("a box needs its low corner first".into());
    }
    Ok(Block { low, high })
}

/// Cans to shoot at. See `algorithms::simulation::impact`.
#[wasm_bindgen]
pub struct CanRange {
    range: Range,
}

#[wasm_bindgen]
impl CanRange {
    /// Cans at places, with three numbers for the middle of each bottom. `numbers` has the six numbers
    /// of a material, as for `ShellLab`.
    #[wasm_bindgen(constructor)]
    pub fn new(places: &[f64], around: usize, numbers: &[f64]) -> Result<CanRange, String> {
        check("the points around a can", around as f64, 12.0..=60.0)?;
        if !around.is_multiple_of(6) {
            return Err("the points around a can must be a multiple of 6".into());
        }
        check("the number of cans", places.len() as f64 / 3.0, 1.0..=12.0)?;
        let one = Target::new(can(around, material(numbers)?));
        let mut targets = Vec::new();
        for place in places.chunks(3) {
            let mut target = one.clone();
            target.shift(vector("a place", place)?);
            targets.push(target);
        }
        let range = Range::new(targets);
        Ok(Self { range })
    }

    /// The shelf below the cans: six numbers for its low and its high corner.
    #[wasm_bindgen(js_name = setShelf)]
    pub fn set_shelf(&mut self, corners: &[f64]) -> Result<(), String> {
        self.range.shelf = Some(block(corners)?);
        Ok(())
    }

    /// The walls around everything: six numbers for the low and the high corner.
    #[wasm_bindgen(js_name = setRoom)]
    pub fn set_room(&mut self, corners: &[f64]) -> Result<(), String> {
        self.range.room = Some(block(corners)?);
        Ok(())
    }

    /// The number of the first can on a ray, and the place where it is hit. Empty if there is none.
    pub fn aim(&self, origin: &[f64], direction: &[f64]) -> Result<Vec<f64>, String> {
        let hit = self.range.aim(
            vector("the origin", origin)?,
            vector("the direction", direction)?,
        );
        let hit = hit.into_iter();
        Ok(hit.flat_map(|(i, [x, y, z])| [i as f64, x, y, z]).collect())
    }

    /// Throws a ball from one place to another one, with a speed in m/s, a mass in kg and a radius in m.
    pub fn shoot(
        &mut self,
        from: &[f64],
        to: &[f64],
        speed: f64,
        mass: f64,
        radius: f64,
    ) -> Result<(), String> {
        let (from, to) = (vector("the start", from)?, vector("the target", to)?);
        let speed = check("the speed", speed, 0.1..=100.0)?;
        let ball = Ball::thrown(from, to, speed, self.range.gravity);
        self.range.shoot(Ball {
            mass: check("the mass", mass, 1e-3..=1.0)?,
            radius: check("the radius", radius, 2e-3..=0.05)?,
            ..ball
        });
        Ok(())
    }

    /// Goes on by up to `steps` small steps during a hit, and by one long one between hits, but not by
    /// more than `most` seconds. Returns the seconds that have passed.
    pub fn advance(&mut self, most: f64, steps: usize) -> f64 {
        self.range.advance(most.max(1e-6), steps.clamp(1, 2000))
    }

    /// Whether the wall of a can moves at the moment.
    #[wasm_bindgen(js_name = isHit)]
    pub fn is_hit(&self) -> bool {
        self.range.is_hit()
    }

    /// Whether everything but the ball stands still.
    #[wasm_bindgen(js_name = isStill)]
    pub fn is_still(&self) -> bool {
        let mut cans = self.range.targets.iter();
        cans.all(|t| t.phase == Phase::Still)
    }

    /// The can that the last ball has hit first.
    #[wasm_bindgen(js_name = firstHit)]
    pub fn first_hit(&self) -> Option<usize> {
        self.range.first_hit()
    }

    /// The energies of the first hit in joules: of the ball before and now, of the motion of the can,
    /// stored in its wall, used up by metal that flows, and lost.
    pub fn energies(&self) -> Vec<f64> {
        let e = self.range.energies();
        vec![e.before, e.ball, e.motion, e.elastic, e.plastic, e.lost()]
    }

    /// The force of the ball in newtons.
    pub fn force(&self) -> f64 {
        let [x, y, z] = self.range.force;
        x.hypot(y).hypot(z)
    }

    /// The middle and the radius of the ball. Empty without a ball.
    pub fn ball(&self) -> Vec<f64> {
        let ball = self.range.ball.iter();
        ball.flat_map(|b| {
            let [x, y, z] = b.position;
            [x, y, z, b.radius]
        })
        .collect()
    }

    /// How deep the dent of a can is.
    pub fn dent(&self, can: usize) -> Result<f64, String> {
        check_index("can", can, self.range.targets.len())?;
        Ok(self.range.targets[can].dent())
    }

    /// The center of mass of a can.
    pub fn middle(&self, can: usize) -> Result<Vec<f64>, String> {
        check_index("can", can, self.range.targets.len())?;
        Ok(self.range.targets[can].middle().to_vec())
    }

    /// Three numbers for each point of a can.
    pub fn positions(&self, can: usize) -> Result<Vec<f32>, String> {
        check_index("can", can, self.range.targets.len())?;
        Ok(floats(&self.range.targets[can].shell.points))
    }

    /// For each point of a can, how much the metal around it has flowed.
    pub fn flowed(&self, can: usize) -> Result<Vec<f64>, String> {
        check_index("can", can, self.range.targets.len())?;
        Ok(self.range.targets[can].shell.flowed())
    }

    /// Three numbers of points for each triangle. They are the same for all cans.
    pub fn triangles(&self) -> Vec<u32> {
        numbers(&self.range.targets[0].shell.triangles)
    }
}

/// Half a ring out of the wall of a can, and a finger that presses into it.
#[wasm_bindgen]
pub struct FingerLab {
    finger: Finger,
    start: Vec<[f64; 3]>,
    tightest: f64,
}

#[wasm_bindgen]
impl FingerLab {
    /// A wall out of `pieces` with the six numbers of a material, and a finger with a radius that starts
    /// at x and z.
    #[wasm_bindgen(constructor)]
    pub fn new(
        pieces: usize,
        x: f64,
        z: f64,
        radius: f64,
        numbers: &[f64],
    ) -> Result<FingerLab, String> {
        check("the number of pieces", pieces as f64, 8.0..=80.0)?;
        check("the radius", radius, 1e-3..=0.05)?;
        let material = material(numbers)?;
        let mut shell = arch(pieces, material);
        // As if the wall moved in honey, so that it does not swing for long.
        shell.drag = 1000.0;
        Ok(Self {
            start: shell.points.clone(),
            finger: Finger::new(shell, [x, 0.0, z], radius),
            tightest: material.tightest_bend(),
        })
    }

    /// Moves the finger towards x and z with at most this speed, in small steps.
    pub fn follow(&mut self, x: f64, z: f64, speed: f64, steps: usize) {
        if x.is_finite() && z.is_finite() && speed >= 0.0 {
            self.finger
                .follow([x, 0.0, z], speed.min(20.0), steps.min(5000));
        }
    }

    /// Where the finger is: x and z.
    pub fn place(&self) -> Vec<f64> {
        vec![self.finger.place[0], self.finger.place[2]]
    }

    /// The force of the finger on the wall: x and z.
    pub fn force(&self) -> Vec<f64> {
        vec![self.finger.force[0], self.finger.force[2]]
    }

    /// The upper edge of the wall: x and z of each point from one end to the other.
    pub fn line(&self) -> Vec<f64> {
        edge(&self.finger.shell.points)
    }

    /// The same edge at the start.
    #[wasm_bindgen(js_name = startLine)]
    pub fn start_line(&self) -> Vec<f64> {
        edge(&self.start)
    }

    /// For each point of the edge, how much the metal has flowed.
    pub fn flowed(&self) -> Vec<f64> {
        self.finger
            .shell
            .flowed()
            .into_iter()
            .skip(1)
            .step_by(2)
            .collect()
    }

    /// For each point of the edge, how much more it is bent than at the start: the change of 1 / radius.
    pub fn bends(&self) -> Vec<f64> {
        self.finger.bends()
    }

    /// The work that has gone into bending the metal for good, in joules.
    #[wasm_bindgen(js_name = plasticWork)]
    pub fn plastic_work(&self) -> f64 {
        self.finger.shell.plastic_work()
    }

    /// The smallest radius to which a flat piece of the wall can be bent without staying bent.
    #[wasm_bindgen(getter)]
    pub fn tightest(&self) -> f64 {
        self.tightest
    }
}

/// Every second point of an arch: its points go up and down along the wall.
fn edge(points: &[[f64; 3]]) -> Vec<f64> {
    let upper = points.iter().skip(1).step_by(2);
    upper.flat_map(|p| [p[0], p[2]]).collect()
}
