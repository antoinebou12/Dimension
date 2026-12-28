//! Three things to do with grains: pour a heap, turn an hourglass over, and shake a box.

use super::{Ball, Grains, Shape, Vector, Wall};
use crate::mechanics::dem::{Impossible, Material};
use crate::more_statistic::Pcg32;
use std::f64::consts::TAU;

/// Soft grains, so that a step is not too short. Real sand is about 50 000 times stiffer.
const SOFT: Material = Material {
    young: 1e6,
    poisson: 0.2,
    density: 1500.0,
    bounce: 0.7,
    friction: 0.5,
};
/// Radius of the grains in meters. Each one is up to a tenth larger or smaller.
const RADIUS: f64 = 0.01;
/// Most grains in a scene.
const MOST: usize = 20_000;

/// Grains at rest that touch nothing, in layers from `bottom` upward around the axis.
fn layers(count: usize, wide: f64, bottom: f64, random: &mut Pcg32) -> Vec<Ball> {
    const SPACE: f64 = 2.3 * RADIUS;
    let room = wide - 1.15 * RADIUS;
    let across = (room / SPACE) as i32;
    let mut balls = Vec::with_capacity(count);
    let mut layer = 0;
    while balls.len() < count {
        // Turned a bit from layer to layer, so that the grains do not fall into rows.
        let (sin, cos) = (2.4 * f64::from(layer)).sin_cos();
        for i in -across..=across {
            for j in -across..=across {
                let [x, z] = [i, j].map(|k| SPACE * f64::from(k));
                if x.hypot(z) > room || balls.len() == count {
                    continue;
                }
                let place = [
                    cos * x - sin * z,
                    bottom + RADIUS * 1.15 + SPACE * f64::from(layer),
                    sin * x + cos * z,
                ];
                balls.push(Ball::new(place, RADIUS * (0.9 + 0.2 * random.unit())));
            }
        }
        layer += 1;
    }
    balls
}

fn check(count: usize, friction: f64) -> Result<Material, Impossible> {
    if !(1..=MOST).contains(&count) {
        return Err(Impossible("this number of grains"));
    }
    Ok(Material { friction, ..SOFT })
}

/// A tube full of grains on a tray. When it is lifted, the grains flow out and form a heap.
#[derive(Debug, Clone)]
pub struct Pile {
    /// The grains, the tray and the tube.
    pub inside: Grains,
}

/// Radius and rim of the tray, and radius and length of the tube.
///
/// The tube is almost as wide as the tray, so grains only leave at the edge. A narrow tube would
/// drop them from above, and a heap that is hit all the time gets flat.
const TRAY: [f64; 2] = [0.14, 0.012];
const TUBE: [f64; 2] = [0.12, 0.5];
/// Speed of the tube in m/s.
const LIFT: f64 = 0.15;
/// The tube stops this high above the tray.
const TOP: f64 = 0.35;

impl Pile {
    /// Fills the tube with grains that still have to fall down.
    ///
    /// `rolling` is the resistance against rolling, see [`Grains::set_rolling`].
    ///
    /// # Errors
    ///
    /// [`Impossible`] if there are no grains or too many, or if the friction is out of range.
    pub fn new(count: usize, friction: f64, rolling: f64, seed: u64) -> Result<Self, Impossible> {
        let material = check(count, friction)?;
        let balls = layers(count, TUBE[0], 0.0, &mut Pcg32::new(seed));
        let round = |from, to, joined| Wall::from(Shape::Round { from, to, joined });
        let walls = vec![
            round([0.0, 0.0], [TRAY[0], 0.0], false),
            round([TRAY[0], 0.0], TRAY, true),
            round([TUBE[0], 0.0], TUBE, false),
        ];
        let mut inside = Grains::new(material, balls, walls)?;
        inside.set_rolling(rolling);
        Ok(Self { inside })
    }

    /// Starts to pull the tube up.
    pub fn lift(&mut self) {
        self.inside.walls[2].rise = LIFT;
    }

    /// How high the lower end of the tube is above the tray.
    #[must_use]
    pub fn height(&self) -> f64 {
        match self.inside.walls[2].shape {
            Shape::Round { from, .. } => from[1],
            Shape::Flat { .. } => 0.0,
        }
    }

    /// Moves everything by `time` seconds. Grains that roll off the tray are put aside.
    pub fn advance(&mut self, time: f64) {
        if self.height() > TOP {
            self.inside.walls[2].rise = 0.0;
        }
        self.inside.advance(time);
        for (i, ball) in self.inside.balls.iter_mut().enumerate() {
            if ball.place[1] < -0.08 {
                // Far below and apart from each other, where they fall a little in every call.
                *ball = Ball::new([4.0 * RADIUS * i as f64, -1.0, 0.0], ball.radius);
            }
        }
    }

    /// Points on the surface of the heap: how far each one is from the axis, and how high.
    ///
    /// The tray is cut into patches about three grains wide, and the highest grain in each one
    /// gives a point.
    #[must_use]
    pub fn surface(&self) -> Vec<[f64; 2]> {
        const PATCH: f64 = 3.0 * RADIUS;
        let rings = (TRAY[0] / PATCH).ceil() as usize;
        let sectors = |ring: usize| 6 * ring + 1; // so that all patches are about as wide
        let mut tops = vec![[0.0; 2]; 3 * rings * rings];
        for ball in self.inside.balls.iter().filter(|b| b.place[1] > 0.0) {
            let [x, y, z] = ball.place;
            let far = x.hypot(z);
            if far >= TRAY[0] {
                continue;
            }
            let ring = (far / PATCH) as usize;
            let around = z.atan2(x) / TAU + 0.5;
            let sector = (around * sectors(ring) as f64) as usize % sectors(ring);
            // The rings before this one have 1 + 7 + 13 + ... patches.
            let patch = ring * (3 * ring).saturating_sub(2) + sector;
            let top: &mut [f64; 2] = &mut tops[patch];
            if y + ball.radius > top[1] {
                *top = [far, y + ball.radius];
            }
        }
        tops.retain(|t| t[1] > 0.0);
        tops
    }

    /// A straight line through the side of the heap: its angle in radians and its height at the
    /// axis. The tip and the lowest layer do not count, because they are always flat.
    #[must_use]
    pub fn slope(&self) -> [f64; 2] {
        let mut side = self.surface();
        side.retain(|[far, top]| *far > 2.0 * RADIUS && *top > 3.0 * RADIUS);
        if side.len() < 8 {
            return [0.0; 2];
        }
        let count = side.len() as f64;
        let mean = [0, 1].map(|k| side.iter().map(|p| p[k]).sum::<f64>() / count);
        let [mut both, mut square] = [0.0; 2];
        for [far, top] in side {
            both += (far - mean[0]) * (top - mean[1]);
            square += (far - mean[0]).powi(2);
        }
        let fall = (-both / square).max(0.0);
        [fall.atan(), mean[1] + fall * mean[0]]
    }
}

/// An hourglass. Grains run through its neck, always about as many per second.
#[derive(Debug, Clone)]
pub struct Hourglass {
    /// The grains and the glass.
    pub inside: Grains,
    clock: f64,
    /// Radius of the neck.
    neck: f64,
}

/// Radius of the hourglass, height of its upper half, and height where it starts to get narrow.
const GLASS: [f64; 3] = [0.11, 0.36, 0.1];
/// Half the length of the neck.
const NECK: f64 = 0.004;

impl Hourglass {
    /// Fills the upper half. `opening` is the width of the neck in meters.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if the neck or the friction is out of range, or if the grains do not fit.
    pub fn new(count: usize, opening: f64, friction: f64, seed: u64) -> Result<Self, Impossible> {
        let material = check(count, friction)?;
        let neck = 0.5 * opening;
        if !(0.5 * RADIUS..=0.8 * GLASS[0]).contains(&neck) {
            return Err(Impossible("this width of the neck"));
        }
        let balls = layers(count, GLASS[0], GLASS[2], &mut Pcg32::new(seed));
        if balls.iter().any(|b| b.place[1] > GLASS[1] - 1.2 * RADIUS) {
            return Err(Impossible("so many grains in this glass"));
        }
        Ok(Self {
            inside: Grains::new(material, balls, glass(neck))?,
            clock: 0.0,
            neck,
        })
    }

    /// Moves everything by `time` seconds.
    pub fn advance(&mut self, time: f64) {
        self.inside.advance(time);
        self.clock += time;
    }

    /// Turns the glass over at once, with everything in it.
    pub fn turn_over(&mut self) {
        // Half a turn around the third axis.
        let half = |[x, y, z]: Vector| [-x, -y, z];
        for ball in &mut self.inside.balls {
            ball.place = half(ball.place);
            ball.speed = half(ball.speed);
            ball.spin = half(ball.spin);
            let [w, x, y, z] = ball.turn;
            ball.turn = [-z, -y, x, w];
        }
        self.inside.forget();
        self.clock = 0.0;
    }

    /// Seconds since the glass was turned over.
    #[must_use]
    pub fn clock(&self) -> f64 {
        self.clock
    }

    /// Number of grains below the neck.
    #[must_use]
    pub fn passed(&self) -> usize {
        let balls = self.inside.balls.iter();
        balls.filter(|b| b.place[1] < -NECK).count()
    }

    /// Grains per second that Beverloo's law predicts for this neck.
    ///
    /// Beverloo, Leniger and van de Velde (1961) measured the flow of seeds out of silos. It grows
    /// with (D − 1.4·d)^2.5 for an opening D and grains of width d, and does not depend on how high
    /// the grains stand above.
    #[must_use]
    pub fn beverloo(&self) -> f64 {
        const LOOSE: f64 = 0.6; // part of the space that grains fill
        let free = (2.0 * self.neck - 1.4 * 2.0 * RADIUS).max(0.0);
        let volume = 0.58 * LOOSE * 9.81_f64.sqrt() * free.powf(2.5);
        volume / (4.0 / 3.0 * std::f64::consts::PI * RADIUS.powi(3))
    }
}

fn glass(neck: f64) -> Vec<Wall> {
    let [wide, high, shoulder] = GLASS;
    let line = [
        [0.0, high],
        [wide, high],
        [wide, shoulder],
        [neck, NECK],
        [neck, -NECK],
        [wide, -shoulder],
        [wide, -high],
        [0.0, -high],
    ];
    let walls = line.windows(2).enumerate().map(|(i, ends)| Shape::Round {
        from: ends[0],
        to: ends[1],
        joined: i > 0,
    });
    walls.map(Wall::from).collect()
}

/// A box that is shaken up and down, with one large ball under many small ones.
#[derive(Debug, Clone)]
pub struct Shaker {
    /// The grains, with the large one first, and the box.
    pub inside: Grains,
    clock: f64,
    /// Largest acceleration as a part of gravity, and shakes per second.
    shaking: [f64; 2],
}

/// Radius and height of the box.
const BOX: [f64; 2] = [0.09, 0.4];

impl Shaker {
    /// Puts the large ball on the floor and `count` small ones above it. Its radius is `size` times
    /// that of the small ones.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if the grains do not fit, or if the friction is out of range.
    pub fn new(count: usize, size: f64, friction: f64, seed: u64) -> Result<Self, Impossible> {
        let material = check(count, friction)?;
        if !(1.0..=5.0).contains(&size) {
            return Err(Impossible("this size of the large ball"));
        }
        let large = size * RADIUS;
        let mut balls = vec![Ball::new([0.0, large, 0.0], large)];
        balls.extend(layers(count, BOX[0], 2.0 * large, &mut Pcg32::new(seed)));
        if balls.iter().any(|b| b.place[1] > BOX[1]) {
            return Err(Impossible("so many grains in this box"));
        }
        let round = |from, to, joined| Wall::from(Shape::Round { from, to, joined });
        let walls = vec![
            round([0.0, 0.0], [BOX[0], 0.0], false),
            round([BOX[0], 0.0], BOX, true),
            round(BOX, [0.0, BOX[1]], true),
        ];
        Ok(Self {
            inside: Grains::new(material, balls, walls)?,
            clock: 0.0,
            shaking: [0.0, 1.0],
        })
    }

    /// Shakes with an acceleration of up to `strength` times gravity, `rate` times per second.
    /// Strength 0 stops.
    pub fn shake(&mut self, strength: f64, rate: f64) {
        self.shaking = [strength.clamp(0.0, 10.0), rate.clamp(1.0, 50.0)];
    }

    /// Moves everything by `time` seconds.
    pub fn advance(&mut self, time: f64) {
        // The picture moves with the box, so the shaking acts on the grains, like in a lift.
        const PIECE: f64 = 1.0 / 240.0;
        let pieces = (time / PIECE).ceil().max(1.0);
        for _ in 0..pieces as usize {
            let [strength, rate] = self.shaking;
            let push = strength * (TAU * rate * self.clock).sin();
            self.inside.gravity[1] = -9.81 * (1.0 + push);
            self.inside.advance(time / pieces);
            self.clock += time / pieces;
        }
    }

    /// Where the box is right now, in meters above its middle position.
    #[must_use]
    pub fn shift(&self) -> f64 {
        let [strength, rate] = self.shaking;
        // The acceleration of this motion is the one that `advance` uses.
        -strength * 9.81 / (TAU * rate).powi(2) * (TAU * rate * self.clock).sin()
    }

    /// Part of the small grains that is below the center of the large ball.
    #[must_use]
    pub fn risen(&self) -> f64 {
        let [large, small @ ..] = &self.inside.balls[..] else {
            return 0.0;
        };
        let below = small.iter().filter(|b| b.place[1] < large.place[1]);
        below.count() as f64 / small.len() as f64
    }
}
