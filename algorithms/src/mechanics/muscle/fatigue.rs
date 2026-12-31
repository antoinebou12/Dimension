//! A muscle that gets tired.
//!
//! A muscle consists of many small groups of fibers. Each group is in one of three states: it rests,
//! it pulls, or it is tired. Pulling groups get tired at a steady rate, and tired ones slowly recover.
//! Only the groups that are not tired can pull, so what is left of the strength shrinks while a weight
//! is held.
//!
//! After T. Xia and L. A. Frey Law, *A theoretical approach for modeling peripheral muscle fatigue and
//! recovery*, 2008. The numbers for the elbow are from L. A. Frey-Law, J. M. Looft and J. Heitsman,
//! *A three-compartment muscle fatigue model accurately predicts joint-specific maximum endurance
//! times for sustained isometric tasks*, 2012.

/// Part of the pulling groups that gets tired each second.
const TIRES: f64 = 0.00912;
/// Part of the tired groups that recovers each second while the muscle works.
const RECOVERS: f64 = 0.00094;
/// How much faster they recover while the muscle rests, because blood flows better through it.
const REST: f64 = 15.0;
/// Below this activation, a muscle rests.
const CALM: f64 = 0.05;

/// How tired a muscle is.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::fatigue::Fatigue;
///
/// let mut biceps = Fatigue::default();
/// // Half of the strength for a minute.
/// biceps.advance(0.5, 60.0);
/// assert!(biceps.left() < 0.8);
/// // Two minutes of rest help a lot.
/// biceps.advance(0.0, 120.0);
/// assert!(biceps.left() > 0.9);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Fatigue {
    /// The part of the muscle that is tired, from 0 to 1.
    pub tired: f64,
}

impl Fatigue {
    /// The part of the strength that is left.
    #[must_use]
    pub fn left(&self) -> f64 {
        1.0 - self.tired
    }

    /// Goes on for a time in seconds, while the muscle is active from 0 to 1.
    pub fn advance(&mut self, active: f64, time: f64) {
        let recovers = if active < CALM {
            REST * RECOVERS
        } else {
            RECOVERS
        };
        // Tired groups come and go until both are equal, or no other groups are left.
        let end = TIRES * active / recovers;
        self.tired = end + (self.tired - end) * (-recovers * time).exp();
        self.tired = self.tired.clamp(0.0, 1.0);
    }
}

/// How many seconds a fresh muscle can hold a part of its strength, or infinity if it never gets too
/// tired for it.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::fatigue::endurance;
///
/// assert!(endurance(0.8) < 60.0);
/// assert!(endurance(0.3) > 240.0);
/// assert_eq!(endurance(0.05), f64::INFINITY);
/// ```
#[must_use]
pub fn endurance(active: f64) -> f64 {
    let done = RECOVERS * (1.0 - active) / (TIRES * active);
    if done >= 1.0 {
        f64::INFINITY
    } else {
        -(1.0 - done.max(0.0)).ln() / RECOVERS
    }
}
