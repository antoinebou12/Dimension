//! Thick and thin liquids: layers that rub on each other, and balls that sink through them.
//!
//! Between two walls, a liquid moves in layers. Each layer pulls its neighbors along, and that pull
//! is the shear stress. For honey, it is the viscosity times the difference in speed. For ketchup
//! or toothpaste, the viscosity itself depends on how fast the layers slide. A step computes the
//! viscosity from the current speeds and then solves for all new speeds at once, which stays
//! stable for any time step. It costs a few operations for each layer.
//!
//! After Bird, Stewart and Lightfoot, "Transport Phenomena" (2002).

/// How a liquid resists. The stress is `yield_stress + thickness · rate^power`, as Herschel and
/// Bulkley said in 1926. With no yield stress and the power 1, the thickness is the viscosity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flow {
    /// Kilograms per cubic meter.
    pub density: f64,
    /// Below this shear stress in pascals, nothing flows.
    pub yield_stress: f64,
    /// Shear stress at a rate of 1 per second, on top of the yield stress.
    pub thickness: f64,
    /// Less than 1 for liquids that get thinner when they are stirred, and more for thicker.
    pub power: f64,
}

/// Slower than this, in 1 per second, nobody sees that paste moves. The computer needs some limit,
/// because the viscosity of something that does not flow at all is infinite.
const SLOWEST: f64 = 1e-3;

impl Flow {
    /// A liquid with the same viscosity at all speeds, in pascal seconds.
    #[must_use]
    pub const fn simple(density: f64, viscosity: f64) -> Self {
        Self {
            density,
            yield_stress: 0.0,
            thickness: viscosity,
            power: 1.0,
        }
    }

    /// Shear stress in pascals when the layers slide at this rate, in 1 per second.
    #[must_use]
    pub fn stress(&self, rate: f64) -> f64 {
        self.yield_stress + self.thickness * rate.abs().powf(self.power)
    }

    /// Stress divided by rate: how thick the liquid feels at this rate.
    #[must_use]
    pub fn viscosity(&self, rate: f64) -> f64 {
        let rate = rate.hypot(SLOWEST);
        self.stress(rate) / rate
    }

    /// The exact speed in a channel, `from_middle` meters away from its middle, if the pressure
    /// drops by `push` pascals in each meter. The middle moves as one solid plug if there is a
    /// yield stress.
    #[must_use]
    pub fn channel_speed(&self, width: f64, push: f64, from_middle: f64) -> f64 {
        let half = width / 2.0;
        let plug = self.yield_stress / push;
        if plug >= half {
            return 0.0;
        }
        let bend = 1.0 + 1.0 / self.power;
        let part = |y: f64| (y - plug).max(0.0).powf(bend);
        (push / self.thickness).powf(1.0 / self.power) / bend
            * (part(half) - part(from_middle.abs().min(half)))
    }
}

/// A liquid between two flat walls, cut into thin layers.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::viscosity::{Channel, Flow};
///
/// // Honey between two plates that are 1 cm apart. The upper one moves with 10 cm per second.
/// let mut honey = Channel::new(Flow::simple(1400.0, 10.0), 0.01, 40);
/// honey.upper_wall = 0.1;
/// honey.settle();
/// // In the middle, it is half as fast. Holding the plate takes 10 Pa·s · 0.1 m/s / 0.01 m.
/// assert!((honey.speeds[20] - 0.05).abs() < 0.002);
/// assert!((honey.wall_stress() - 100.0).abs() < 0.1);
/// ```
#[derive(Debug, Clone)]
pub struct Channel {
    /// The liquid.
    pub flow: Flow,
    /// Distance between the walls in meters.
    pub width: f64,
    /// Speed of each layer along the walls, from the lower to the upper one.
    pub speeds: Vec<f64>,
    /// Speed of the upper wall. The lower one stands still.
    pub upper_wall: f64,
    /// Drop of the pressure along the channel, in pascals per meter.
    pub push: f64,
}

impl Channel {
    /// A channel with liquid at rest.
    #[must_use]
    pub fn new(flow: Flow, width: f64, layers: usize) -> Self {
        Self {
            flow,
            width,
            speeds: vec![0.0; layers],
            upper_wall: 0.0,
            push: 0.0,
        }
    }

    /// How fast neighbors slide on each other, in 1 per second. The first and the last number are
    /// for the walls, which are only half a layer away.
    #[must_use]
    pub fn rates(&self) -> Vec<f64> {
        let thin = self.width / self.speeds.len() as f64;
        let mut below = (0.0, thin / 2.0);
        let mut rates: Vec<f64> = Vec::with_capacity(self.speeds.len() + 1);
        for &speed in &self.speeds {
            rates.push((speed - below.0) / below.1);
            below = (speed, thin);
        }
        rates.push((self.upper_wall - below.0) / (thin / 2.0));
        rates
    }

    /// Shear stress at the upper wall in pascals. This much force per area holds the wall back.
    #[must_use]
    pub fn wall_stress(&self) -> f64 {
        let rate = self.rates()[self.speeds.len()];
        self.flow.viscosity(rate) * rate
    }

    /// Lets some seconds pass. Any step is stable, and a small one follows the start of the flow.
    pub fn step(&mut self, time: f64) {
        self.solve(self.flow.density / time, 1.0);
    }

    /// Goes to the flow that does not change anymore, and returns the number of rounds.
    pub fn settle(&mut self) -> usize {
        for round in 1..=4000 {
            let before = self.speeds.clone();
            // Half of the way is safer, because the viscosity may jump a lot.
            self.solve(0.0, 0.5);
            let pairs = || self.speeds.iter().zip(&before);
            let largest = self
                .speeds
                .iter()
                .fold(1e-12_f64, |most, v| most.max(v.abs()));
            if pairs().all(|(new, old)| (new - old).abs() < 1e-9 * largest) {
                return round;
            }
        }
        4000
    }

    /// Finds speeds for which the pull of the neighbors, the pressure and the inertia fit together.
    /// Each layer only knows its two neighbors, so one way up and one way down solves it exactly.
    fn solve(&mut self, inertia: f64, share: f64) {
        let count = self.speeds.len();
        let thin = self.width / count as f64;
        // The pull between two layers for each difference in speed.
        let pull: Vec<f64> = self
            .rates()
            .iter()
            .enumerate()
            .map(|(k, &rate)| {
                let gap = if k == 0 || k == count {
                    thin / 2.0
                } else {
                    thin
                };
                self.flow.viscosity(rate) / (gap * thin)
            })
            .collect();
        let mut ahead = vec![0.0; count];
        let mut new = vec![0.0; count];
        let (mut last, mut last_ahead) = (0.0, 0.0);
        for i in 0..count {
            let mut known = inertia * self.speeds[i] + self.push + pull[i] * last;
            if i + 1 == count {
                known += pull[count] * self.upper_wall;
            }
            let own = inertia + pull[i] + pull[i + 1] - pull[i] * last_ahead;
            last_ahead = pull[i + 1] / own;
            last = known / own;
            (ahead[i], new[i]) = (last_ahead, last);
        }
        for i in (0..count - 1).rev() {
            new[i] += ahead[i] * new[i + 1];
        }
        for (old, new) in self.speeds.iter_mut().zip(new) {
            *old += share * (new - *old);
        }
    }
}

/// A ball that sinks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ball {
    /// Radius in meters.
    pub radius: f64,
    /// Kilograms per cubic meter.
    pub density: f64,
}

const GRAVITY: f64 = 9.81;

impl Ball {
    /// The number of Reynolds: how strong the inertia is compared to the viscosity. Below 1, the
    /// liquid flows smoothly around the ball. Above some hundreds, it swirls behind it.
    #[must_use]
    pub fn reynolds(&self, density: f64, viscosity: f64, speed: f64) -> f64 {
        2.0 * self.radius * density * speed.abs() / viscosity
    }

    /// The force that holds the ball back, in newtons. For slow balls, it is the law of Stokes.
    /// The part for faster ones is the formula of Schiller and Naumann, which fits experiments.
    #[must_use]
    pub fn drag(&self, density: f64, viscosity: f64, speed: f64) -> f64 {
        let reynolds = self.reynolds(density, viscosity, speed);
        let stokes = 6.0 * std::f64::consts::PI * viscosity * self.radius * speed;
        let smooth = stokes * (1.0 + 0.15 * reynolds.powf(0.687));
        // From about 1000 on, the drag grows with the square of the speed.
        let area = std::f64::consts::PI * self.radius * self.radius;
        let swirling = 0.44 * 0.5 * density * area * speed * speed;
        smooth.max(swirling)
    }

    /// The speed at which drag and weight are equal, in meters per second. A light ball rises, and
    /// its speed is negative.
    #[must_use]
    pub fn final_speed(&self, density: f64, viscosity: f64) -> f64 {
        let volume = 4.0 / 3.0 * std::f64::consts::PI * self.radius.powi(3);
        let weight = (self.density - density) * volume * GRAVITY;
        // Stokes alone is too fast, so the answer is between 0 and that. Halve until it is found.
        let (mut low, mut high) = (
            0.0,
            weight.abs() / (6.0 * std::f64::consts::PI * viscosity * self.radius),
        );
        for _ in 0..200 {
            let middle = f64::midpoint(low, high);
            if self.drag(density, viscosity, middle) < weight.abs() {
                low = middle;
            } else {
                high = middle;
            }
        }
        low.copysign(weight)
    }
}
