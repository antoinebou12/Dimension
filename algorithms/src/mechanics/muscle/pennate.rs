//! A muscle whose fibers run at an angle, like the threads of a feather.
//!
//! In the biceps, the fibers run from one end to the other. In the calf or the triceps, they are short
//! and run from one sheet of tendon to another one, at an angle. So more fibers fit side by side into
//! the same volume, and the muscle is stronger. In return, it is slower, and a part of the pull goes to
//! the side.
//!
//! The muscle keeps its volume. Both sheets keep their length, so they also keep their distance. When
//! the fibers get shorter, they have to stand up more steeply. That moves the sheets by more than the
//! fibers get shorter, like a gear.
//!
//! After C. Gans and W. J. Bock, *The functional significance of muscle architecture*, 1965, and
//! E. Azizi, E. L. Brainerd and T. J. Roberts, *Variable gearing in pennate muscles*, 2008.

use super::{by_length, by_speed, excite, passive};

/// Newtons for each square meter of fibers, cut straight across.
const TENSION: f64 = 3e5;
/// The fastest that fibers get shorter, in their own lengths per second.
const FASTEST: f64 = 10.0;
/// The shortest and the longest fibers, compared to their best length.
pub const LIMITS: [f64; 2] = [0.55, 1.35];

/// A muscle between two sheets of tendon, which pulls at a load.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::pennate::Pennate;
///
/// // 150 cubic centimeters, 20 cm long and 2.4 cm between the sheets.
/// let muscle = |degrees: f64| Pennate::new(1.5e-4, 0.2, 0.024, degrees.to_radians());
/// let [straight, feather] = [muscle(0.0), muscle(20.0)];
/// // More than twice as strong with the same amount of flesh.
/// assert!(feather.force(1.0, 1.0, 0.0) > 2.0 * straight.force(1.0, 1.0, 0.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pennate {
    /// Best length of the fibers in meters.
    pub fiber: f64,
    /// Distance of the two sheets in meters, or 0 for fibers from end to end.
    pub thick: f64,
    /// Length of a sheet in meters.
    pub sheet: f64,
    /// Area of all fibers, cut straight across, in square meters.
    pub area: f64,
    /// How active it is, from 0 to 1.
    pub activation: f64,
    /// Length of the fibers, compared to the best one.
    pub length: f64,
    /// How fast the fibers get shorter, where 1 is the fastest they can.
    pub speed: f64,
}

impl Pennate {
    /// A muscle at rest with a volume in cubic meters. It is `long` meters long. Its fibers lie
    /// between sheets that are `thick` meters apart, at an angle in radians.
    #[must_use]
    pub fn new(volume: f64, long: f64, thick: f64, angle: f64) -> Self {
        let slanted = thick / angle.sin().max(1e-9);
        // Fibers with a small angle would be longer than the muscle, so they go from end to end.
        let (fiber, thick) = if slanted * angle.cos() < long {
            (slanted, thick)
        } else {
            (long, 0.0)
        };
        Self {
            fiber,
            thick,
            sheet: long - (fiber * fiber - thick * thick).sqrt(),
            area: volume / fiber,
            activation: 0.0,
            length: 1.0,
            speed: 0.0,
        }
    }

    /// Angle between the fibers and the direction of the pull, if they have this length.
    #[must_use]
    pub fn angle(&self, length: f64) -> f64 {
        (self.thick / (length * self.fiber)).min(1.0).asin()
    }

    /// Length of the whole muscle in meters, if its fibers have this length.
    #[must_use]
    pub fn whole(&self, length: f64) -> f64 {
        self.sheet + length * self.fiber * self.angle(length).cos()
    }

    /// The largest force of all fibers together in newtons.
    #[must_use]
    pub fn strength(&self) -> f64 {
        TENSION * self.area
    }

    /// The pull along the muscle in newtons.
    #[must_use]
    pub fn force(&self, activation: f64, length: f64, speed: f64) -> f64 {
        let fibers = activation * by_length(length) * by_speed(speed) + passive(length);
        self.strength() * fibers * self.angle(length).cos()
    }

    /// Moves on by `step` seconds while a load in newtons hangs on it. The fibers take the speed at
    /// which their pull is as large as the load.
    pub fn advance(&mut self, signal: f64, load: f64, step: f64) {
        self.activation = excite(self.activation, signal, step);
        // The pull gets smaller the faster they get shorter, so halving finds the speed.
        let [mut low, mut high] = [-1.0, 1.0];
        for _ in 0..40 {
            let middle = 0.5 * (low + high);
            if self.force(self.activation, self.length, middle) > load {
                low = middle;
            } else {
                high = middle;
            }
        }
        let before = self.length;
        let [shortest, longest] = LIMITS;
        let length = before - 0.5 * (low + high) * FASTEST * step;
        self.length = length.clamp(shortest, longest);
        self.speed = (before - self.length) / (FASTEST * step);
    }
}
