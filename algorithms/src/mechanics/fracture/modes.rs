//! The tip of a crack: three ways to open it, the stress around it, and when it runs.
//!
//! Close to the tip, the stress of every crack looks the same and grows as `1 / √r` toward it. Only three
//! numbers differ, the stress intensities `K` for opening (I), sliding (II) and tearing (III). They say
//! how much energy a longer crack sets free. If this is more than the new surface costs, the crack runs.
//!
//! Sources: A. A. Griffith, *The Phenomena of Rupture and Flow in Solids*, 1921; G. R. Irwin, *Analysis
//! of stresses and strains near the end of a crack traversing a plate*, 1957; F. Erdogan and G. C. Sih,
//! *On the crack extension in plates under plane loading and transverse shear*, 1963.

use std::f64::consts::{PI, TAU};

/// The tip of a crack that comes from the left along y = 0, in a thick body that is loaded.
///
/// ```
/// use algorithms::mechanics::fracture::modes::Tip;
///
/// // Pure sliding makes a crack turn by about 70 degrees.
/// let tip = Tip { opening: 0.0, sliding: 1.0, tearing: 0.0, young: 70e9, poisson: 0.22 };
/// assert!((tip.turn().to_degrees() + 70.5).abs() < 0.1);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tip {
    /// Stress intensity of mode I in Pa √m: the sides move apart.
    pub opening: f64,
    /// Of mode II: the sides slide along the direction of the crack.
    pub sliding: f64,
    /// Of mode III: the sides slide along the front of the crack.
    pub tearing: f64,
    /// Young's modulus in pascals.
    pub young: f64,
    /// Poisson's ratio.
    pub poisson: f64,
}

/// The stresses xx, yy, zz, xy, xz and yz in pascals.
pub type Stress = [f64; 6];

impl Tip {
    /// The stress at a distance from the tip and an angle from the direction of the crack in radians.
    #[must_use]
    pub fn stress(&self, r: f64, angle: f64) -> Stress {
        let (s, c) = (0.5 * angle).sin_cos();
        let (s3, c3) = (1.5 * angle).sin_cos();
        let near = 1.0 / (TAU * r).sqrt();
        let [one, two, three] = [self.opening, self.sliding, self.tearing].map(|k| k * near);
        let xx = one * c * (1.0 - s * s3) - two * s * (2.0 + c * c3);
        let yy = one * c * (1.0 + s * s3) + two * s * c * c3;
        let xy = one * c * s * c3 + two * c * (1.0 - s * s3);
        let zz = self.poisson * (xx + yy);
        [xx, yy, zz, xy, -three * s, three * c]
    }

    /// How far a point has moved in meters.
    #[must_use]
    pub fn shift(&self, r: f64, angle: f64) -> [f64; 3] {
        let (s, c) = (0.5 * angle).sin_cos();
        let shear = self.young / (2.0 * (1.0 + self.poisson));
        let kappa = 3.0 - 4.0 * self.poisson;
        let far = (r / TAU).sqrt() / (2.0 * shear);
        let [one, two, three] = [self.opening, self.sliding, self.tearing].map(|k| k * far);
        [
            one * c * (kappa - 1.0 + 2.0 * s * s) + two * s * (kappa + 1.0 + 2.0 * c * c),
            one * s * (kappa + 1.0 - 2.0 * c * c) - two * c * (kappa - 1.0 - 2.0 * s * s),
            4.0 * three * s,
        ]
    }

    /// Energy in J that a crack sets free for each square meter by which it grows.
    #[must_use]
    pub fn release(&self) -> f64 {
        let flat = self.opening.powi(2) + self.sliding.powi(2);
        let turn = self.tearing.powi(2) / (1.0 - self.poisson);
        (1.0 - self.poisson.powi(2)) / self.young * (flat + turn)
    }

    /// The angle in radians by which the crack turns: toward the largest pull around its tip.
    #[must_use]
    pub fn turn(&self) -> f64 {
        if self.sliding == 0.0 {
            return 0.0;
        }
        let ratio = self.opening / self.sliding;
        2.0 * (0.25 * (ratio - self.sliding.signum() * (ratio * ratio + 8.0).sqrt())).atan()
    }

    /// Distance from the tip in meters up to which a metal with this yield stress flows, at an angle.
    #[must_use]
    pub fn flows(&self, angle: f64, limit: f64) -> f64 {
        (von_mises(self.stress(1.0, angle)) / limit).powi(2)
    }
}

/// The stress of a pulled bar that is as close to flowing.
#[must_use]
pub fn von_mises([xx, yy, zz, xy, xz, yz]: Stress) -> f64 {
    let normal = (xx - yy).powi(2) + (yy - zz).powi(2) + (zz - xx).powi(2);
    (0.5 * normal + 3.0 * (xy * xy + xz * xz + yz * yz)).sqrt()
}

/// A wide thin plate with a crack in the middle, pulled across it. This is the case of Griffith.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plate {
    /// The pull in pascals, far away from the crack.
    pub stress: f64,
    /// Young's modulus in pascals.
    pub young: f64,
    /// Energy that a crack needs for each square meter, in J.
    pub toughness: f64,
}

impl Plate {
    /// The length in meters from which a crack runs by itself.
    #[must_use]
    pub fn critical_length(&self) -> f64 {
        2.0 * self.young * self.toughness / (PI * self.stress * self.stress)
    }

    /// Energy in J for a crack of a length, for each meter of thickness: what its sides cost, and what
    /// the plate gives back.
    #[must_use]
    pub fn energies(&self, length: f64) -> [f64; 2] {
        let half = 0.5 * length;
        let back = PI * self.stress * self.stress * half * half / self.young;
        [self.toughness * length, back]
    }

    /// The stress in pascals at which a crack of this length starts to run.
    #[must_use]
    pub fn strength(&self, length: f64) -> f64 {
        (2.0 * self.young * self.toughness / (PI * length)).sqrt()
    }
}
