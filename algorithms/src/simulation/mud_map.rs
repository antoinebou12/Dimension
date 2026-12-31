//! A box of mud as a map of heights, with things that sink into it and stick.
//!
//! The mud of [`Mud`] flows between columns where its own weight is more than it can bear: down a
//! slope of its surface, or because the box is tilted. How much passes from one column to the next
//! follows from the speed at every height of the layer. A thin film does not depend on what happens
//! at its sides, so no equation for the pressure is needed.
//!
//! A step solves one small system of equations for each row and each column. That stays stable even
//! for a slurry as thin as water, where explicit steps would have to be a thousand times shorter.
//! Mud only moves from one column to another, or over the rim, so its volume stays exact.
//!
//! Simplified: each place has one height, and mud has no momentum, so nothing splashes.
//!
//! After Liu and Mei, *Slow spreading of a sheet of Bingham fluid on an inclined plane* (1989), and
//! Balmforth, Craster and Sassi, *Shallow viscoplastic flow on an inclined plane* (2002). Wheels are
//! after Bekker, *Theory of Land Locomotion* (1956).

use super::mud::{GRAVITY, Mud};
use super::sand_map::{Grip, Rake, Roller, SandMap, Shape, slowed};
use crate::robots::pose::{add, dot, scaled};

/// A boot is free when it has come up this far from the bottom of its hole, in meters.
const TEAR: f64 = 0.008;

/// A box of mud with one height for each square column.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::mud::Mud;
/// use algorithms::simulation::mud_map::MudMap;
///
/// let highest = |water: f64| {
///     let mut map = MudMap::new([60, 60], 0.005, 0.01, Mud::with_water(water));
///     map.pour([0.15, 0.15], 0.03, 2e-4);
///     for _ in 0..400 {
///         map.flow(1.0 / 240.0);
///     }
///     map.heights().iter().fold(0.0, |a: f64, &b| a.max(b))
/// };
/// // A heap of stiff mud stays, and one of soup spreads until it is flat.
/// assert!(highest(0.5) > 2.0 * highest(0.8));
/// ```
#[derive(Debug, Clone)]
pub struct MudMap {
    map: SandMap,
    mud: Mud,
    tilt: f64,
    rim: f64,
    spilled: f64,
    turned: bool,
}

impl MudMap {
    /// Flat mud of a depth, with a number of columns and rows. All lengths are in meters.
    ///
    /// # Panics
    ///
    /// If there is no column.
    #[must_use]
    pub fn new([columns, rows]: [usize; 2], spacing: f64, depth: f64, mud: Mud) -> Self {
        let mut new = Self {
            map: SandMap::new(columns, rows, spacing, depth),
            mud,
            tilt: 0.0,
            rim: f64::INFINITY,
            spilled: 0.0,
            turned: false,
        };
        new.map.closes = true;
        new.set_mud(mud);
        new
    }

    /// Exchanges the mud, for example for the same one with more water. All heights stay.
    pub fn set_mud(&mut self, mud: Mud) {
        self.mud = mud;
        self.map.set_angle(mud.friction.to_degrees());
        self.map.carries = mud.factors()[1] * mud.density * GRAVITY;
    }

    /// The mud in the box.
    #[must_use]
    pub const fn mud(&self) -> &Mud {
        &self.mud
    }

    /// Tilts the box, so that the side at the end of the x axis is lower. In radians.
    pub fn set_tilt(&mut self, tilt: f64) {
        self.tilt = tilt;
    }

    /// Sets the height of the walls. What is higher at a wall flows over it.
    pub fn set_rim(&mut self, rim: f64) {
        self.rim = rim;
    }

    /// All heights in meters, row by row.
    #[must_use]
    pub fn heights(&self) -> &[f64] {
        &self.map.heights
    }

    /// The mud in the box in cubic meters.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.map.volume()
    }

    /// What went over the rim, in cubic meters.
    #[must_use]
    pub const fn spilled(&self) -> f64 {
        self.spilled
    }

    /// Lets a volume of mud fall into a circle.
    pub fn pour(&mut self, place: [f64; 2], radius: f64, volume: f64) {
        self.map.pour(place, radius, volume);
    }

    /// Draws a line with round tips.
    pub fn rake(&mut self, from: [f64; 2], to: [f64; 2], rake: &Rake) {
        // The sand map would let steep banks slide at once, and mud takes its time.
        self.map.closes = false;
        self.map.draw(from, to, rake, |_| {});
        self.map.closes = true;
    }

    /// Makes the mud flat.
    pub fn smooth(&mut self) {
        self.map.smooth();
    }

    /// Takes the thing away that was pressed in.
    pub fn release(&mut self) {
        self.map.release();
    }

    /// Flows on for a time in seconds, much shorter than a hundredth. Returns the volume that moved
    /// from one column to the next.
    pub fn flow(&mut self, time: f64) -> f64 {
        self.turned = !self.turned;
        let mut moved = 0.0;
        for axis in if self.turned { [0, 1] } else { [1, 0] } {
            moved += self.sweep(axis, time);
        }
        self.spill();
        moved * self.map.spacing * self.map.spacing
    }

    /// One direction of a step. Each line of columns is a system of its own.
    fn sweep(&mut self, axis: usize, time: f64) -> f64 {
        let (columns, rows, spacing) = (self.map.columns, self.map.rows, self.map.spacing);
        let (count, lines, stride, next) = if axis == 0 {
            (columns, rows, 1, columns)
        } else {
            (rows, columns, columns, 1)
        };
        if count < 2 {
            return 0.0;
        }
        let lean = self.tilt.tan();
        let [along, across] = if axis == 0 { [lean, 0.0] } else { [0.0, lean] };
        let weight = self.mud.density * GRAVITY * self.tilt.cos();
        let friction = self.mud.friction.tan();
        let share = time / spacing;
        let most_fluid = 20.0 * spacing / share;
        let before = self.map.heights.clone();
        let mut moved = 0.0;

        // For the border between a column and the next one: how much more flows for each step of
        // slope, and the slope that does not count because the mud bears it.
        let mut borders = vec![[0.0_f64; 2]; count - 1];
        let mut solved = vec![[0.0_f64; 2]; count];
        for line in 0..lines {
            let mut busy = false;
            let start = line * next;
            for (i, border) in borders.iter_mut().enumerate() {
                *border = [0.0; 2];
                let k = start + i * stride;
                let (own, other) = (before[k], before[k + stride]);
                let dx = (own - other) / spacing + along;
                let (upper, lower) = if dx > 0.0 {
                    (own, k + stride)
                } else {
                    (other, k)
                };
                if upper <= 0.0 || self.map.rings[lower] != 0 {
                    continue;
                }
                let least = friction + self.mud.cohesion / (weight * upper);
                // The slope to the side, from the four columns around.
                let side = |k: usize| {
                    let back = if line > 0 { k - next } else { k };
                    let ahead = if line + 1 < lines { k + next } else { k };
                    before[back] - before[ahead]
                };
                let dz = 0.25 * (side(k) + side(k + stride)) / spacing + across;
                let slope = dx.hypot(dz);
                if slope <= least {
                    continue;
                }
                let flux = self.mud.flow(upper, weight * (slope - friction)).flux();
                let mut fluid = (flux / (slope - least)).min(most_fluid);
                if lean != 0.0 {
                    // The tilt moves everything along, by at most this share of a column.
                    fluid = fluid.min(0.4 * upper / (share * lean.abs()));
                }
                *border = [fluid, along - least * dx / slope];
                busy = true;
            }
            if !busy {
                continue;
            }
            // Heights after the step, so that the flow cannot overshoot (Thomas algorithm).
            for i in 0..count {
                let k = start + i * stride;
                let [left, right] = [i.checked_sub(1), (i + 1 < count).then_some(i)]
                    .map(|b| b.map_or([0.0; 2], |b| borders[b]));
                let [a, c] = [left[0], right[0]].map(|f| f * share / spacing);
                let value = before[k] - share * (right[0] * right[1] - left[0] * left[1]);
                let last = if i > 0 { solved[i - 1] } else { [0.0; 2] };
                let pivot = 1.0 + a + c - a * last[0];
                solved[i] = [c / pivot, (value + a * last[1]) / pivot];
            }
            for i in (0..count - 1).rev() {
                solved[i][1] += solved[i][0] * solved[i + 1][1];
            }
            for (i, &[fluid, known]) in borders.iter().enumerate() {
                if fluid <= 0.0 {
                    continue;
                }
                let k = start + i * stride;
                let dx = (before[k] - before[k + stride]) / spacing + along;
                let flux = fluid * ((solved[i][1] - solved[i + 1][1]) / spacing + known);
                // Never back up the slope, and never more than half of what is there.
                let (from, to) = if dx > 0.0 {
                    (k, k + stride)
                } else {
                    (k + stride, k)
                };
                let part = (flux * dx.signum() * share).clamp(0.0, 0.5 * before[from]);
                self.map.heights[from] -= part;
                self.map.heights[to] += part;
                moved += part;
            }
        }
        moved
    }

    fn spill(&mut self) {
        let (columns, rows) = (self.map.columns, self.map.rows);
        let area = self.map.spacing * self.map.spacing;
        let ends = (0..columns).flat_map(|i| [i, (rows - 1) * columns + i]);
        let sides = (0..rows).flat_map(|j| [j * columns, (j + 1) * columns - 1]);
        for k in ends.chain(sides) {
            let above = self.map.heights[k] - self.rim;
            if above > 0.0 {
                self.map.heights[k] = self.rim;
                self.spilled += above * area;
            }
        }
    }

    /// Area below the thing that is pressed in.
    fn area(&self) -> f64 {
        self.map.covered.len() as f64 * self.map.spacing * self.map.spacing
    }

    /// Newtons with which the cohesion holds a thing of a size, and how many more for each meter per
    /// second of its speed.
    fn holds(&self, area: f64, size: f64, speed: f64) -> [f64; 2] {
        let [factor, _] = self.mud.factors();
        let rate = (speed.abs() / size).max(0.05);
        let drag = self.mud.viscosity * rate.powf(self.mud.index - 1.0) / size;
        [factor * self.mud.cohesion * area, factor * drag * area]
    }

    /// Moves a ball on for a time in seconds.
    pub fn roll(&mut self, ball: &mut Roller, time: f64) {
        ball.velocity[0] += GRAVITY * self.tilt.sin() * time;
        ball.velocity[1] -= GRAVITY * self.tilt.cos() * time;
        let force = self.map.press(&ball.shape, ball.place);
        let size = dot(force, force).sqrt();
        // A liquid pushes a ball up again. Grains only bear it.
        let wet = self.mud.suction();
        ball.velocity[1] += wet * self.mud.density * GRAVITY * self.map.sunk * time / ball.mass;
        if size > 0.0 {
            let lift = wet / self.mud.factors()[1];
            ball.velocity = add(ball.velocity, scaled(force, lift * time / ball.mass));
            let speed = dot(ball.velocity, ball.velocity).sqrt();
            let [held, drag] = self.holds(self.area(), 2.0 * ball.shape.radius(), speed);
            let normal = scaled(force, 1.0 / size);
            let out = dot(ball.velocity, normal);
            if out > 0.0 {
                let slow = slowed(out, wet * held * time, wet * drag * time, ball.mass);
                ball.velocity = add(ball.velocity, scaled(normal, slow - out));
            }
            let grip = Grip {
                friction: self.map.slopes[0],
                stick: self.mud.cohesion * self.area(),
                drag,
            };
            ball.brake(scaled(force, 1.0 - lift + held / size), grip, time);
        }
        ball.advance(&self.map, time);
        self.stand(ball);
    }

    /// The box has a floor.
    fn stand(&self, ball: &mut Roller) {
        let radius = ball.shape.radius();
        if ball.place[1] < radius {
            ball.place[1] = radius;
            ball.velocity[1] = ball.velocity[1].max(0.0);
        }
    }

    /// Drives a wheel toward a place with a motor that keeps the speed of the tire. Returns the slip:
    /// 0 if it rolls, and 1 if it only spins in place.
    ///
    /// The mud holds the tire with its cohesion and friction. The wheel has to press a track in front
    /// of it. If that takes more force than the mud can hold, the wheel spins and digs itself in.
    pub fn drive(&mut self, wheel: &mut Roller, goal: [f64; 2], speed: f64, time: f64) -> f64 {
        let old = wheel.velocity[0].hypot(wheel.velocity[2]);
        wheel.drive(goal, speed, time);
        let Shape::Wheel {
            radius,
            width,
            heading,
            ..
        } = wheel.shape
        else {
            return 0.0;
        };
        wheel.velocity[1] -= GRAVITY * self.tilt.cos() * time;
        let [up, area] = [self.map.press(&wheel.shape, wheel.place)[1], self.area()];
        let deep = (self.map.level() - wheel.place[1] + radius).clamp(0.0, 2.0 * radius);
        let slip = if speed.abs() > 1e-6 {
            (1.0 - old / speed.abs()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let weight = wheel.mass * GRAVITY;
        // Only a part of the tire touches from behind and carries the load at the same time.
        let held = self.mud.cohesion * area + weight.min(up.max(0.0)) * self.map.slopes[0];
        let [factor, _] = self.mud.factors();
        let track =
            width * deep * (0.5 * factor * self.mud.cohesion + 0.5 * self.map.carries * deep);
        let track = track.min(weight * 2.0);
        let now = if area > 0.0 {
            (old + (held - track) / wheel.mass * time).clamp(0.0, speed.abs())
        } else {
            old
        };
        let (sine, cosine) = heading.sin_cos();
        let now = now * speed.signum();
        wheel.velocity = [now * cosine, wheel.velocity[1], now * sine];
        if up > 0.0 {
            let [held, drag] = self.holds(area, 2.0 * radius, wheel.velocity[1]);
            let push = up + held * (1.0 - 0.6 * slip);
            let grip = Grip {
                friction: 0.0,
                stick: 0.0,
                drag,
            };
            wheel.brake([0.0, push, 0.0], grip, time);
        }
        wheel.advance(&self.map, time);
        if let Shape::Wheel { turn, .. } = &mut wheel.shape {
            *turn += (speed - now) / radius * time;
        }
        self.stand(wheel);
        slip
    }

    /// Moves a boot up or down for a time in seconds, with a hand that pulls it up with `lift` newtons.
    /// Returns the force of the mud: positive if it carries, and negative if it holds the boot back.
    pub fn tread(&mut self, boot: &mut Boot, lift: f64, time: f64) -> f64 {
        let force = self.map.press(&boot.shape(), boot.place);
        let area = self.area();
        let Boot { mass, .. } = *boot;
        let floating = self.mud.suction() * self.mud.density * GRAVITY;
        if area > 0.0 {
            let deep = (self.map.level() - boot.place[1]).max(0.0);
            boot.hole = Some(Hole {
                bottom: boot.place[1],
                area,
                deep,
            });
        }
        // Mud follows a sole that goes up a little. Then air gets in.
        let hole = boot.hole.filter(|h| boot.place[1] - h.bottom < TEAR);
        boot.hole = hole;
        let Some(hole) = hole else {
            boot.speed += (lift / mass - GRAVITY) * time;
            boot.place[1] += boot.speed * time;
            return 0.0;
        };
        let buoyancy = (floating * hole.deep * hole.area).min(force[1].max(0.0));
        let free = boot.speed + ((lift + buoyancy) / mass - GRAVITY) * time;
        let [held, drag] = self.holds(hole.area, boot.width, boot.speed);
        boot.speed = if free < 0.0 {
            let push = force[1] - buoyancy + held;
            -slowed(-free, push * time, drag * time, mass)
        } else {
            let torn = 1.0 - (boot.place[1] - hole.bottom) / TEAR;
            let around = 1.8 * (boot.length + boot.width) * hole.deep;
            let share = torn * self.mud.suction();
            let push = share * held + self.mud.cohesion * around;
            slowed(free, push * time, share * drag * time, mass)
        };
        let from_mud = buoyancy + (boot.speed - free) * mass / time;
        boot.place[1] += boot.speed * time;
        if boot.place[1] < 0.0 {
            boot.place[1] = 0.0;
            boot.speed = 0.0;
        }
        from_mud
    }
}

/// A boot that somebody puts into the mud and pulls out again. It only moves up and down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boot {
    /// The middle of the lower side of its sole.
    pub place: [f64; 3],
    /// Where the toes point to: an angle from the x axis toward the z axis, in radians.
    pub heading: f64,
    /// Length of the sole in meters.
    pub length: f64,
    /// Width of the sole in meters.
    pub width: f64,
    /// Kilograms that stand on it.
    pub mass: f64,
    /// Up, in meters per second.
    pub speed: f64,
    hole: Option<Hole>,
}

/// Where a boot has touched the mud.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hole {
    bottom: f64,
    area: f64,
    deep: f64,
}

impl Boot {
    /// A boot at rest.
    #[must_use]
    pub const fn new(place: [f64; 3], heading: f64, length: f64, width: f64, mass: f64) -> Self {
        Self {
            place,
            heading,
            length,
            width,
            mass,
            speed: 0.0,
            hole: None,
        }
    }

    /// Whether it touches the mud.
    #[must_use]
    pub const fn touches(&self) -> bool {
        self.hole.is_some()
    }

    /// How deep the sole is below the mud around it, in meters.
    #[must_use]
    pub fn depth(&self) -> f64 {
        self.hole
            .map_or(0.0, |h| (h.bottom + h.deep - self.place[1]).max(0.0))
    }

    const fn shape(&self) -> Shape {
        Shape::Sole {
            length: self.length,
            width: self.width,
            heading: self.heading,
        }
    }
}
