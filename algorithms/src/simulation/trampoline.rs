//! A heavy ball on a trampoline, with cloth that pushes back (two-way coupling).
//!
//! The [`Ball`](super::cloth::Ball) of a cloth is only an obstacle and never feels anything. A
//! [`HeavyBall`] has a mass and moves in the same small steps as the cloth. Where both overlap, they
//! move apart, and the lighter one moves more. So whatever momentum the cloth gets, the ball loses.

use super::cloth::{Cloth, add_scaled, dot, sub};

/// A ball that falls on cloth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeavyBall {
    /// Where the middle is.
    pub center: [f32; 3],
    /// How fast it moves.
    pub velocity: [f32; 3],
    /// Distance from the middle to the surface.
    pub radius: f32,
    /// Mass in kilograms.
    pub mass: f32,
    /// Whether the cloth can push the ball. If not, the ball falls as if there were no cloth, and only
    /// the cloth gives way (one-way coupling).
    pub feels_cloth: bool,
}

/// How a particle at `x` and a ball at `center` move until their distance is `reach`, if they are
/// nearer. Each one moves in proportion to its inverse mass.
#[must_use]
pub fn separate(
    x: [f32; 3],
    center: [f32; 3],
    reach: f32,
    inverse_masses: [f32; 2],
) -> Option<[[f32; 3]; 2]> {
    let out = sub(x, center);
    let distance = dot(out, out).sqrt();
    let weight = inverse_masses[0] + inverse_masses[1];
    if distance >= reach || weight == 0.0 {
        return None;
    }
    let normal = if distance > 0.0 {
        out.map(|c| c / distance)
    } else {
        [0.0, -1.0, 0.0]
    };
    let push = (reach - distance) / weight;
    Some([
        normal.map(|c| c * push * inverse_masses[0]),
        normal.map(|c| -c * push * inverse_masses[1]),
    ])
}

/// A square of cloth with a fixed border, which hangs still under its own weight.
///
/// It has `threads` × `threads` particles, `density` kilograms per square meter, and edges that pull
/// with `stiffness` newtons per meter.
#[must_use]
pub fn trampoline(threads: usize, spacing: f32, density: f32, stiffness: f32) -> Cloth {
    let mut cloth = Cloth::sheet(threads, threads, spacing, density);
    let last = threads - 1;
    for i in 0..threads * threads {
        if [0, last].contains(&(i / threads)) || [0, last].contains(&(i % threads)) {
            cloth.pin(i);
        }
    }
    cloth.air = 0.0;
    cloth.substeps = 40;
    cloth.stretch_compliance = 1.0 / stiffness;
    for _ in 0..60 {
        cloth.step(1.0 / 60.0);
        for v in &mut cloth.velocities {
            *v = v.map(|c| 0.7 * c);
        }
    }
    cloth.velocities.fill([0.0; 3]);
    cloth
}

impl Cloth {
    /// Moves the cloth and a ball by one step, and returns the impulse that the ball got from the
    /// cloth, in newton seconds.
    ///
    /// ```
    /// use algorithms::simulation::trampoline::{HeavyBall, trampoline};
    ///
    /// let mut cloth = trampoline(21, 0.05, 0.4, 500.0);
    /// let mut ball = HeavyBall {
    ///     center: [0.0, 0.37, 0.0],
    ///     velocity: [0.0; 3],
    ///     radius: 0.12,
    ///     mass: 0.25,
    ///     feels_cloth: true,
    /// };
    /// for _ in 0..30 {
    ///     cloth.step_with_ball(&mut ball, 1.0 / 60.0);
    /// }
    /// assert!(ball.velocity[1] > 1.0); // on its way up again
    /// ```
    pub fn step_with_ball(&mut self, ball: &mut HeavyBall, time: f32) -> [f32; 3] {
        let mut pushed = [0.0; 3];
        let mut backward = false;
        self.step_with(time, |cloth, step| {
            ball.velocity = add_scaled(ball.velocity, cloth.gravity, step);
            ball.center = add_scaled(ball.center, ball.velocity, step);
            let way = cloth.press(ball, backward);
            backward = !backward;
            ball.velocity = add_scaled(ball.velocity, way, 1.0 / step);
            pushed = add_scaled(pushed, way, ball.mass / step);
        });
        pushed
    }

    /// Moves the particles and the ball apart, and returns the way of the ball.
    ///
    /// The first particles push the most. If the order never changed, the ball would drift to a side.
    fn press(&mut self, ball: &mut HeavyBall, backward: bool) -> [f32; 3] {
        let reach = ball.radius + 0.5 * self.thickness;
        let ball_weight = if ball.feels_cloth {
            1.0 / ball.mass
        } else {
            0.0
        };
        let mut way = [0.0; 3];
        let count = self.positions.len();
        for i in 0..count {
            let i = if backward { count - 1 - i } else { i };
            let weights = [self.inverse_masses[i], ball_weight];
            if let Some([dx, db]) = separate(self.positions[i], ball.center, reach, weights) {
                self.positions[i] = add_scaled(self.positions[i], dx, 1.0);
                ball.center = add_scaled(ball.center, db, 1.0);
                way = add_scaled(way, db, 1.0);
            }
        }
        way
    }
}
