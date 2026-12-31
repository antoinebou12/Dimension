//! Mud: solid up to a limit, and a thick liquid above it. With less water it is sand, and with more
//! it is soup.
//!
//! Three numbers decide. The *cohesion* is how much shear stress the material bears with nothing
//! pressing on it. The *friction* adds to it where the material is pressed together. Beyond that
//! limit it flows, and the *viscosity* says how fast. Dry sand has only friction, so a slope holds
//! or slides no matter how thick it is. Wet mud has only cohesion, because the water in it carries
//! the load in place of the grains. Then a thin layer stays on a slope where a thick one flows.
//!
//! After Bingham, *Fluidity and Plasticity* (1922), Herschel and Bulkley (1926), and Terzaghi,
//! *Theoretical Soil Mechanics* (1943). The numbers for water are from O'Brien and Julien,
//! *Laboratory Analysis of Mudflow Properties* (1988).

use super::sand_map::bearing;
use std::f64::consts::PI;

/// In meters per second squared.
pub const GRAVITY: f64 = 9.81;
/// Kilograms per cubic meter of rock without gaps.
const ROCK: f64 = 2650.0;
/// Kilograms per cubic meter of water.
const WATER: f64 = 1000.0;
/// Share of the volume that is rock in loose dry sand. Its gaps can take up 40 percent of water.
const PACKED: f64 = 0.6;

/// How mud, sand or a slurry gives way.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::mud::Mud;
///
/// // Dry sand has the same steepest slope for any thickness. Mud holds less when it is thicker.
/// let [sand, mud] = [Mud::with_water(0.0), Mud::with_water(0.6)];
/// assert_eq!(sand.steepest(0.05), sand.steepest(0.5));
/// assert!(mud.steepest(0.05) > 2.0 * mud.steepest(0.5));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mud {
    /// Kilograms per cubic meter.
    pub density: f64,
    /// Angle of the friction between the grains, in radians.
    pub friction: f64,
    /// Shear stress in pascals that it bears without any pressure.
    pub cohesion: f64,
    /// Stress above the limit for a shear rate of one per second, in pascals.
    pub viscosity: f64,
    /// 1 for a Bingham fluid. Below 1, it gets thinner the faster it is sheared (Herschel-Bulkley).
    pub index: f64,
}

impl Mud {
    /// Soil with a share of water in its volume, from 0 to 0.9.
    ///
    /// Up to 0.4, the water only fills gaps, and its surface pulls the grains together. From there on,
    /// it pushes them apart, and every percent of water makes the mud much softer.
    #[must_use]
    pub fn with_water(water: f64) -> Self {
        let water = water.clamp(0.0, 0.9);
        let rock = PACKED.min(1.0 - water);
        let smooth = |from: f64, to: f64| {
            let t = ((water - from) / (to - from)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let damp = 1800.0 * (1.0 - (-water / 0.05).exp());
        let measured = |a: f64, b: f64| a * (b * (1.0 - water)).exp();
        Self {
            density: ROCK * rock + WATER * water,
            friction: 34_f64.to_radians() * (1.0 - smooth(0.3, 0.5)),
            cohesion: damp.min(measured(0.0181, 25.7)),
            viscosity: measured(0.0036, 22.1).min(120.0) * smooth(0.1, 0.45),
            index: 1.0,
        }
    }

    /// The largest shear stress in pascals without any flow, below a pressure in pascals.
    #[must_use]
    pub fn yield_stress(&self, pressure: f64) -> f64 {
        self.cohesion + pressure.max(0.0) * self.friction.tan()
    }

    /// The shear stress that it takes to shear it with a rate per second.
    #[must_use]
    pub fn shear_stress(&self, pressure: f64, rate: f64) -> f64 {
        self.yield_stress(pressure) + self.viscosity * rate.powf(self.index)
    }

    /// The shear rate per second that a stress causes, or 0 below the limit.
    #[must_use]
    pub fn shear_rate(&self, pressure: f64, stress: f64) -> f64 {
        let above = stress - self.yield_stress(pressure);
        if above > 0.0 {
            (above / self.viscosity.max(1e-9)).powf(1.0 / self.index)
        } else {
            0.0
        }
    }

    /// The steepest angle in radians on which a layer of a thickness in meters stays.
    #[must_use]
    pub fn steepest(&self, thickness: f64) -> f64 {
        let weight = self.density * GRAVITY * thickness.max(1e-9);
        self.friction
            + (self.cohesion * self.friction.cos() / weight)
                .min(1.0)
                .asin()
    }

    /// The steady flow of a layer down a slope with an angle in radians.
    #[must_use]
    pub fn layer(&self, thickness: f64, angle: f64) -> Layer {
        let drive = angle.sin() - angle.cos() * self.friction.tan();
        self.flow(thickness, self.density * GRAVITY * drive)
    }

    /// A layer whose own weight pulls it along its base with `drive` pascals for each meter of
    /// thickness, after subtracting the friction.
    pub(super) fn flow(&self, thickness: f64, drive: f64) -> Layer {
        // The stress grows from the surface down. Above the depth where it reaches the limit, the
        // mud moves as one piece.
        let plug = if drive > 0.0 {
            (self.cohesion / drive).min(thickness)
        } else {
            thickness
        };
        let sheared = thickness - plug;
        let n = self.index;
        let speed = if sheared > 0.0 {
            let fluidity = drive / self.viscosity.max(1e-9);
            if n == 1.0 {
                0.5 * fluidity * sheared * sheared
            } else {
                n / (n + 1.0) * fluidity.powf(1.0 / n) * sheared.powf(1.0 + 1.0 / n)
            }
        } else {
            0.0
        };
        Layer {
            thickness,
            plug,
            speed,
            index: n,
        }
    }

    /// The pressure that it bears below a sole at a depth, in pascals: what is needed to press the
    /// mud out to the sides (Prandtl 1920, Terzaghi 1943).
    ///
    /// Without friction and cohesion, this is the pressure in water, so Archimedes is a special case.
    #[must_use]
    pub fn bears(&self, depth: f64) -> f64 {
        let [cohesion, weight] = self.factors();
        cohesion * self.cohesion + weight * self.density * GRAVITY * depth.max(0.0)
    }

    /// How many times the cohesion and the weight above count for a sole.
    #[must_use]
    pub fn factors(&self) -> [f64; 2] {
        let weight = bearing(self.friction.to_degrees());
        let cohesion = if self.friction > 1e-3 {
            (weight - 1.0) / self.friction.tan()
        } else {
            2.0 + PI
        };
        [cohesion, weight]
    }

    /// How firmly it holds what is pulled out, from 0 to 1. In dry grains, air gets below a sole at
    /// once. Mud without gaps lets no air in, so it pulls back as strongly as it pushed.
    #[must_use]
    pub fn suction(&self) -> f64 {
        1.0 - self.friction / 34_f64.to_radians()
    }
}

/// A layer of mud on a slope, without a beginning or an end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    /// In meters.
    pub thickness: f64,
    /// The upper part in meters that moves as one piece. All of it if the layer stays.
    pub plug: f64,
    /// Speed of the surface in meters per second.
    pub speed: f64,
    index: f64,
}

impl Layer {
    /// The speed at a height above the ground, in meters per second.
    #[must_use]
    pub fn speed_at(&self, height: f64) -> f64 {
        let sheared = self.thickness - self.plug;
        let below = 1.0 - height.max(0.0) / sheared.max(1e-12);
        if below <= 0.0 {
            return self.speed;
        }
        self.speed * (1.0 - below.min(1.0).powf(1.0 + 1.0 / self.index))
    }

    /// The volume that passes each second for one meter of width, in square meters per second.
    #[must_use]
    pub fn flux(&self) -> f64 {
        let n = self.index;
        self.speed * (self.thickness - n / (2.0 * n + 1.0) * (self.thickness - self.plug))
    }
}
