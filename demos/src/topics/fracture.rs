//! Things that break: a testing machine, a body that a ball hits, and Mohr's circle.

use algorithms::mechanics::fracture::crash::{Crash, Phase, block, pane, vase};
use algorithms::mechanics::fracture::modes::{Plate, Tip, von_mises};
use algorithms::mechanics::fracture::patterns::Sheet;
use algorithms::mechanics::fracture::testing::{Load, Machine};
use algorithms::mechanics::fracture::{Bond, Solid, Stuff, fracture_criterion};
use wasm_bindgen::prelude::*;

fn check(name: &str, value: f64, range: std::ops::RangeInclusive<f64>) -> Result<f64, String> {
    if range.contains(&value) {
        Ok(value)
    } else {
        let (low, high) = range.into_inner();
        Err(format!(
            "{name} must be from {low} to {high}, but it is {value}"
        ))
    }
}

fn point3(numbers: &[f64]) -> Result<[f64; 3], String> {
    match numbers {
        &[x, y, z] if x.is_finite() && y.is_finite() && z.is_finite() => Ok([x, y, z]),
        _ => Err("a place has three numbers".into()),
    }
}

fn floats(numbers: impl Iterator<Item = f64>) -> Vec<f32> {
    numbers.map(|x| x as f32).collect()
}

fn stuff(name: &str) -> Result<Stuff, String> {
    match name {
        "glass" => Ok(Stuff::glass()),
        "ceramic" => Ok(Stuff::ceramic()),
        "metal" => Ok(Stuff::metal()),
        _ => Err(format!("unknown material {name}")),
    }
}

fn bond_states(solid: &Solid) -> Vec<f32> {
    let state = |b: &Bond| if b.broken { -1.0 } else { b.load as f32 };
    solid.bonds.iter().map(state).collect()
}

fn count_parts(solid: &Solid) -> usize {
    solid.parts().iter().max().map_or(0, |most| most + 1)
}

/// A bar in a testing machine, seen from the front.
#[wasm_bindgen]
pub struct BreakLab {
    machine: Machine,
    /// For each piece, the corners of its front side and the bond behind each edge.
    fronts: Vec<Vec<([f64; 3], Option<usize>)>>,
    rest: Vec<[f64; 3]>,
}

#[wasm_bindgen]
impl BreakLab {
    /// A bar with a length, a height and a depth in meters. `load` is `bend`, `pull` or `shear`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        load: &str,
        material: &str,
        size: &[f64],
        notch: f64,
        count: usize,
        seed: u32,
    ) -> Result<BreakLab, String> {
        let load = match load {
            "bend" => Load::Bend,
            "pull" => Load::Pull,
            "shear" => Load::Shear,
            _ => return Err(format!("unknown load {load}")),
        };
        let size = point3(size)?;
        for side in size {
            check("the size", side, 1e-3..=10.0)?;
        }
        check("the notch", notch, 0.0..=0.8)?;
        check("the number of pieces", count as f64, 2.0..=600.0)?;
        let machine = Machine::new(load, size, notch, count, stuff(material)?, seed.into());
        let bond_of = |i: usize, j: usize| {
            let ends = [i.min(j), i.max(j)];
            machine.solid.bonds.iter().position(|b| b.ends == ends)
        };
        let shapes = machine.solid.shapes.iter().enumerate();
        let fronts = shapes.map(|(i, shape)| {
            let front = shape.sides.iter().find(|s| {
                s.behind.is_none() && s.corners.iter().all(|&c| shape.points[c][2] > 0.0)
            });
            let corners = front.map_or(&[][..], |s| &s.corners);
            let edge = |k: usize| {
                let ends = [corners[k], corners[(k + 1) % corners.len()]];
                let mut sides = shape.sides.iter().filter(|s| s.behind.is_some());
                let side = sides.find(|s| ends.iter().all(|end| s.corners.contains(end)));
                let bond = side.and_then(|s| s.behind).and_then(|j| bond_of(i, j));
                (shape.points[corners[k]], bond)
            };
            (0..corners.len()).map(edge).collect()
        });
        Ok(Self {
            fronts: fronts.collect(),
            rest: machine.solid.bodies.iter().map(|b| b.position).collect(),
            machine,
        })
    }

    /// Goes on for some steps of about a tenth of a microsecond.
    pub fn advance(&mut self, steps: usize) {
        self.machine.advance(steps.min(5000));
    }

    /// The front sides, one after the other: x and y of each corner. All ways are `larger` times as long.
    pub fn outlines(&self, larger: f64) -> Vec<f32> {
        let bodies = self.machine.solid.bodies.iter();
        let pieces = bodies.zip(&self.rest).zip(&self.fronts);
        pieces
            .flat_map(|((body, rest), front)| {
                front.iter().flat_map(move |&(corner, _)| {
                    let now = body.to_world(corner);
                    [0, 1].map(|k| {
                        let before = rest[k] + corner[k];
                        (before + larger * (now[k] - before)) as f32
                    })
                })
            })
            .collect()
    }

    /// The number of corners of each front side.
    pub fn corners(&self) -> Vec<u32> {
        self.fronts.iter().map(|f| f.len() as u32).collect()
    }

    /// For the edge after each corner, the number of its bond, or -1 at the border of the bar.
    pub fn edges(&self) -> Vec<i32> {
        let edges = self.fronts.iter().flatten();
        edges
            .map(|(_, bond)| bond.map_or(-1, |b| b as i32))
            .collect()
    }

    /// For each bond its energy as a share of what breaks it, or -1 if it is broken.
    pub fn loads(&self) -> Vec<f32> {
        bond_states(&self.machine.solid)
    }

    /// Way of the jaw in meters.
    #[wasm_bindgen(getter)]
    pub fn way(&self) -> f64 {
        self.machine.way
    }

    /// Force of the jaw in newtons.
    #[wasm_bindgen(getter)]
    pub fn force(&self) -> f64 {
        self.machine.force
    }

    /// Energy in the cracks and in metal that has flowed, in joules.
    #[wasm_bindgen(getter)]
    pub fn cracks(&self) -> f64 {
        self.machine.solid.crack_energy()
    }

    /// Number of parts that hold together.
    #[wasm_bindgen(getter)]
    pub fn parts(&self) -> usize {
        count_parts(&self.machine.solid)
    }
}

/// A pane, a vase or a block, and a steel ball.
#[wasm_bindgen]
pub struct CrashLab {
    crash: Crash,
}

#[wasm_bindgen]
impl CrashLab {
    /// A new body. The pieces around `near` are smaller. An empty `near` makes them even.
    #[wasm_bindgen(constructor)]
    pub fn new(
        shape: &str,
        material: &str,
        count: usize,
        seed: u32,
        near: &[f64],
    ) -> Result<CrashLab, String> {
        check("the number of pieces", count as f64, 2.0..=600.0)?;
        let make = match shape {
            "pane" => pane,
            "vase" => vase,
            "block" => block,
            _ => return Err(format!("unknown shape {shape}")),
        };
        let near = if near.is_empty() {
            None
        } else {
            Some(point3(near)?)
        };
        Ok(Self {
            crash: make(stuff(material)?, count, seed.into(), near),
        })
    }

    /// The triangles of all pieces, three corners each, as seen from the center of the piece.
    pub fn triangles(&self) -> Vec<f32> {
        let sides = self.crash.solid.shapes.iter().flat_map(|s| s.triangles());
        floats(sides.flatten().flatten())
    }

    /// The piece of each triangle, and behind it the bond, or -1 on the surface of the body.
    pub fn owners(&self) -> Vec<i32> {
        let solid = &self.crash.solid;
        let mut owners = Vec::new();
        for (i, shape) in solid.shapes.iter().enumerate() {
            for side in &shape.sides {
                let bond = side.behind.and_then(|j| {
                    let ends = [i.min(j), i.max(j)];
                    solid.bonds.iter().position(|b| b.ends == ends)
                });
                let owner = [i as i32, bond.map_or(-1, |b| b as i32)];
                owners.extend(owner.repeat(side.corners.len() - 2));
            }
        }
        owners
    }

    /// For each piece its place, a 0, and its orientation as a quaternion.
    pub fn poses(&self) -> Vec<f32> {
        let bodies = self.crash.solid.bodies.iter();
        floats(bodies.flat_map(|b| {
            let ([x, y, z], [w, i, j, k]) = (b.position, b.orientation());
            [x, y, z, 0.0, w, i, j, k]
        }))
    }

    /// For each bond its energy as a share of what breaks it, or -1 if it is broken.
    pub fn loads(&self) -> Vec<f32> {
        bond_states(&self.crash.solid)
    }

    /// Place, orientation and radius of the ball, or nothing.
    pub fn ball(&self) -> Vec<f64> {
        self.crash.ball.map_or_else(Vec::new, |(ball, radius)| {
            [&ball.position[..], &ball.orientation(), &[radius]].concat()
        })
    }

    /// Throws a steel ball.
    pub fn shoot(&mut self, from: &[f64], velocity: &[f64], radius: f64) -> Result<(), String> {
        check("the radius", radius, 1e-3..=0.1)?;
        let velocity = point3(velocity)?;
        check(
            "the speed",
            velocity.iter().fold(0.0, |a: f64, v| a.max(v.abs())),
            0.0..=100.0,
        )?;
        let mass = 4.0 / 3.0 * std::f64::consts::PI * radius.powi(3) * 7800.0;
        self.crash.shoot(point3(from)?, velocity, radius, mass);
        Ok(())
    }

    /// The place where a ray meets the body, or nothing.
    pub fn aim(&self, origin: &[f64], direction: &[f64]) -> Result<Vec<f64>, String> {
        let hit = self.crash.aim(point3(origin)?, point3(direction)?);
        Ok(hit.map_or_else(Vec::new, Vec::from))
    }

    /// Goes on by at most `most` seconds, with up to `steps` tiny steps in a hit. Returns the time.
    pub fn advance(&mut self, most: f64, steps: usize) -> f64 {
        self.crash.advance(most.clamp(0.0, 0.1), steps.min(5000))
    }

    /// 0 at rest, 1 while things fly, 2 in a hit.
    #[wasm_bindgen(getter)]
    pub fn phase(&self) -> u8 {
        match self.crash.phase() {
            Phase::Still => 0,
            Phase::Loose => 1,
            Phase::Hit => 2,
        }
    }

    /// Number of parts that hold together.
    #[wasm_bindgen(getter)]
    pub fn parts(&self) -> usize {
        self.crash.parts()
    }

    /// Joules in the first hit: ball before, ball now, pieces, stored, cracks and flow, and heat.
    pub fn energies(&self) -> Vec<f64> {
        let e = self.crash.energies();
        vec![e.before, e.ball, e.motion, e.elastic, e.cracks, e.lost()]
    }
}

/// Largest and smallest stress, von Mises stress, radius of Mohr's circle, angle of the crack in degrees,
/// and 1 if it breaks.
#[wasm_bindgen(js_name = fractureCriterion)]
pub fn criterion(sigma: f64, tau: f64, limit: f64) -> Vec<f64> {
    let c = fracture_criterion(sigma, tau, limit);
    vec![
        c.sigma_1,
        c.sigma_2,
        c.von_mises,
        c.mohr_radius,
        c.crack_angle_deg,
        f64::from(c.will_fracture),
    ]
}

/// The tip of a crack. `modes` are the stress intensities for opening, sliding and tearing in Pa √m.
fn tip(modes: &[f64], young: f64, poisson: f64) -> Result<Tip, String> {
    let [opening, sliding, tearing] = modes else {
        return Err("there must be three stress intensities".into());
    };
    if !(young > 0.0 && (0.0..0.5).contains(&poisson)) {
        return Err("there is no such material".into());
    }
    Ok(Tip {
        opening: *opening,
        sliding: *sliding,
        tearing: *tearing,
        young,
        poisson,
    })
}

/// The field around the tip of a crack that comes from the left. `points` are pairs of a distance and an
/// angle. Returns for each of them the shift along x, y and z, and the stress of von Mises.
#[wasm_bindgen(js_name = crackField)]
pub fn crack_field(
    modes: &[f64],
    young: f64,
    poisson: f64,
    points: &[f64],
) -> Result<Vec<f64>, String> {
    let tip = tip(modes, young, poisson)?;
    Ok(points
        .as_chunks()
        .0
        .iter()
        .flat_map(|&[r, angle]| {
            let r = r.max(1e-12);
            let [x, y, z] = tip.shift(r, angle);
            [x, y, z, von_mises(tip.stress(r, angle))]
        })
        .collect())
}

/// Energy that the crack sets free in J/m², and the angle in degrees by which it turns.
#[wasm_bindgen(js_name = crackRun)]
pub fn crack_run(modes: &[f64], young: f64, poisson: f64) -> Result<Vec<f64>, String> {
    let tip = tip(modes, young, poisson)?;
    Ok(vec![tip.release(), tip.turn().to_degrees()])
}

/// Distances from the tip in meters up to which a metal flows, at `count` angles from −180° to 180°.
#[wasm_bindgen(js_name = crackFlows)]
pub fn crack_flows(
    modes: &[f64],
    young: f64,
    poisson: f64,
    limit: f64,
    count: usize,
) -> Result<Vec<f64>, String> {
    let tip = tip(modes, young, poisson)?;
    let last = count.clamp(2, 1000) - 1;
    let angles = (0..=last).map(|i| std::f64::consts::PI * (2.0 * i as f64 / last as f64 - 1.0));
    Ok(angles.map(|angle| tip.flows(angle, limit)).collect())
}

/// A plate with a crack: the length from which it runs in meters, and for each of `lengths` what its
/// sides cost and what the plate gives back in J/m.
#[wasm_bindgen(js_name = griffithPlate)]
pub fn griffith_plate(stress: f64, young: f64, toughness: f64, lengths: &[f64]) -> Vec<f64> {
    let plate = Plate {
        stress,
        young,
        toughness,
    };
    let mut out = vec![plate.critical_length()];
    out.extend(lengths.iter().flat_map(|length| plate.energies(*length)));
    out
}

/// A sheet of glass, wood or bricks that breaks spring by spring.
#[wasm_bindgen]
pub struct CrackSheet {
    sheet: Sheet,
}

#[wasm_bindgen]
impl CrackSheet {
    /// `kind` is glass, wood or bricks. `number` is the angle of the grain in degrees for wood, and the
    /// strength of the mortar compared with the bricks for a wall.
    #[wasm_bindgen(constructor)]
    pub fn new(
        kind: &str,
        columns: usize,
        rows: usize,
        number: f64,
        seed: u32,
    ) -> Result<Self, String> {
        if !((4..=120).contains(&columns) && (4..=120).contains(&rows) && number.is_finite()) {
            return Err("this sheet is not possible".into());
        }
        let seed = u64::from(seed);
        let sheet = match kind {
            "glass" => Sheet::glass(columns, rows, seed),
            "wood" => Sheet::wood(columns, rows, number.to_radians(), seed),
            "bricks" => Sheet::bricks(columns, rows, number.max(0.01), seed),
            _ => return Err(format!("unknown material {kind}")),
        };
        Ok(Self { sheet })
    }

    /// Breaks the next spring. Returns the load that this needs, or 0 if the sheet is in parts.
    pub fn advance(&mut self) -> f64 {
        self.sheet.advance().unwrap_or(0.0)
    }

    /// Width and height.
    pub fn size(&self) -> Vec<f64> {
        self.sheet.size().to_vec()
    }

    /// Places of all points, and how far each one moves for a load of 1.
    pub fn points(&self) -> Vec<f64> {
        let both = self.sheet.points().iter().zip(self.sheet.shifts());
        both.flat_map(|(p, u)| [p[0], p[1], u[0], u[1]]).collect()
    }

    /// For each spring its two points, and the force compared with its limit for a load of 1.
    pub fn springs(&self) -> Vec<f64> {
        let springs = self.sheet.springs().iter().enumerate();
        springs
            .filter(|(_, spring)| !spring.broken)
            .flat_map(|(i, spring)| {
                let [a, b] = spring.ends;
                [a as f64, b as f64, self.sheet.strain(i)]
            })
            .collect()
    }

    /// For each broken spring the two ends of the crack, and whether it goes through mortar.
    pub fn cracks(&self) -> Vec<f64> {
        let broken = self.sheet.springs().iter().filter(|spring| spring.broken);
        broken
            .flat_map(|spring| {
                let [a, b] = spring.crack;
                [a[0], a[1], b[0], b[1], f64::from(spring.joint)]
            })
            .collect()
    }
}
