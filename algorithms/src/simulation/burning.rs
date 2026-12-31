//! Burning wood: heat turns it into gas and char, and the gas burns in the air above.
//!
//! Wood itself does not burn. At about 300 °C it falls apart into gas and char (pyrolysis). The gas
//! burns where it meets air, and this flame heats the wood, so it goes on. The char stays and hardly
//! lets heat through. That is why a thick beam survives a fire that destroys a thin board.
//!
//! [`Wood`] is one small piece with one temperature. A [`Beam`] is a row of them, from the surface
//! to the cold side, and [`Fire`] has a grid of them with air around.
//!
//! Liu et al., *FlameForge: Combustion of Generalized Wooden Structures*, 2024. EN 1995-1-2
//! (Eurocode 5), 2004, for how well hot wood conducts heat.

mod fire;
mod picture;
mod volume;

pub use fire::Fire;
pub use volume::Fire3;

/// Temperature of the air and of everything that is not hot, in kelvins.
pub const COLD: f32 = 293.0;
/// Dry spruce, in kilograms for each cubic meter.
pub const DENSITY: f32 = 450.0;
/// How much of the dry wood stays as char. The rest becomes gas.
pub const CHAR_SHARE: f32 = 0.25;
/// Constant of Stefan and Boltzmann: a black surface sends out this × temperature⁴ in W/m².
const RADIATION: f32 = 5.670_374e-8;
/// Joules to turn one kilogram of boiling water into steam.
const STEAM: f32 = 2.26e6;
const BOILING: f32 = 373.0;
/// The hottest wood turns to gas this fast: a share for each second.
const FASTEST: f32 = 0.03;
/// Joules from one kilogram of glowing char.
const CHAR_HEAT: f32 = 3.2e7;
/// Most kilograms of char that glow away on a square meter in one second. In calm air, no more
/// oxygen gets to the surface.
const GLOW: f32 = 1.7e-3;

/// 0 below `low`, 1 above `high`, and a soft step between them.
fn ramp(value: f32, low: f32, high: f32) -> f32 {
    let x = ((value - low) / (high - low)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A small piece of wood. The masses are kilograms for each cubic meter that the fresh wood had.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wood {
    /// In kelvins.
    pub temperature: f32,
    /// Dry wood that heat has not changed yet.
    pub fresh: f32,
    /// Char.
    pub char: f32,
    /// Water in the wood.
    pub water: f32,
}

impl Wood {
    /// Cold wood. `moisture` is the mass of its water divided by its dry mass: 0.12 in a dry room,
    /// and more than 0.5 in a tree.
    #[must_use]
    pub fn new(moisture: f32) -> Self {
        Self {
            temperature: COLD,
            fresh: DENSITY,
            char: 0.0,
            water: moisture * DENSITY,
        }
    }

    /// Joules that heat one cubic meter by one kelvin.
    #[must_use]
    pub fn capacity(&self) -> f32 {
        // The last number is the air in the pores.
        1700.0 * self.fresh + 1200.0 * self.char + 4180.0 * self.water + 1200.0
    }

    /// Watts that go through a cube of one meter for each kelvin. Hot char conducts better, because
    /// light carries the heat across its cracks.
    #[must_use]
    pub fn conductivity(&self) -> f32 {
        let fresh = self.fresh / DENSITY;
        let hot = (self.temperature - 623.0).max(0.0) / 450.0;
        0.13 * fresh + (1.0 - fresh) * (0.07 + 0.3 * hot * hot)
    }

    /// Takes heat, or gives it if it is negative, in joules for each cubic meter. Water boils away
    /// before the wood gets hotter than 100 °C, and then the wood falls apart. Returns the mass of
    /// the gas and of the steam that leave.
    pub fn warm(&mut self, heat: f32, time: f32) -> [f32; 2] {
        let capacity = self.capacity();
        self.temperature = (self.temperature + heat / capacity).max(COLD);
        let mut steam = 0.0;
        if self.water > 0.0 && self.temperature > BOILING {
            steam = ((self.temperature - BOILING) * capacity / STEAM).min(self.water);
            self.water -= steam;
            self.temperature -= steam * STEAM / capacity;
        }
        let speed = FASTEST * ramp(self.temperature, 473.0, 723.0);
        let lost = self.fresh * -(-time * speed).exp_m1();
        self.fresh -= lost;
        self.char += CHAR_SHARE * lost;
        [(1.0 - CHAR_SHARE) * lost, steam]
    }

    /// Lets the char at the surface glow. `surface` is its area for each cubic meter, and `air` the
    /// share of the oxygen that is still there. Returns the heat in joules for each cubic meter.
    pub fn glow(&mut self, surface: f32, air: f32, time: f32) -> f32 {
        let open = 1.0 - self.fresh / DENSITY;
        let speed = GLOW * air * open * ramp(self.temperature, 570.0, 800.0);
        let lost = (speed * surface * time).min(self.char);
        self.char -= lost;
        CHAR_HEAT * lost
    }

    /// Whether only ash is left.
    #[must_use]
    pub fn is_gone(&self) -> bool {
        self.fresh + self.char < 0.04 * DENSITY
    }
}

/// How much heat goes from one piece to its neighbor, times the distance between them.
fn between(from: &Wood, to: &Wood) -> f32 {
    let (a, b) = (from.conductivity(), to.conductivity());
    2.0 * a * b / (a + b) * (from.temperature - to.temperature)
}

/// Temperature in the furnace that tests how long a wall resists a fire, in kelvins after some
/// seconds: the standard curve of ISO 834.
#[must_use]
pub fn standard_fire(seconds: f32) -> f32 {
    COLD + 345.0 * (8.0 * seconds / 60.0 + 1.0).log10()
}

/// A thick piece of wood with fire on one side.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::burning::{Beam, standard_fire};
///
/// let mut beam = Beam::new(0.08, 80, 0.12);
/// for second in 0..1800 {
///     beam.step(1.0, standard_fire(second as f32));
/// }
/// // Half an hour turns about 2 cm to char, and on the other side the wood is still cold.
/// assert!((0.015..0.025).contains(&beam.charred()));
/// assert!(beam.cells().last().unwrap().temperature < 310.0);
/// ```
#[derive(Debug, Clone)]
pub struct Beam {
    cells: Vec<Wood>,
    cell: f32,
    /// How much has been taken off at the surface.
    lost: f32,
    heat: Vec<f32>,
}

impl Beam {
    /// `count` pieces for a thickness in meters.
    ///
    /// # Panics
    ///
    /// If there is no piece.
    #[must_use]
    pub fn new(thickness: f32, count: usize, moisture: f32) -> Self {
        assert!(count > 0, "a beam needs wood");
        Self {
            cells: vec![Wood::new(moisture); count],
            cell: thickness / count as f32,
            lost: 0.0,
            heat: vec![0.0; count],
        }
    }

    /// The pieces that are left, with the one at the surface first.
    #[must_use]
    pub fn cells(&self) -> &[Wood] {
        &self.cells
    }

    /// Lets some seconds pass, with gas of this temperature in front of the surface.
    pub fn step(&mut self, time: f32, fire: f32) {
        let fastest = |w: &Wood| 2.0 * w.conductivity() / (w.capacity() * self.cell * self.cell);
        // In a longer step, a piece would give away more heat than it has.
        let limit = self.cells.iter().map(fastest).fold(1e-9, f32::max);
        let parts = (1.3 * time * limit).ceil().max(1.0);
        for _ in 0..parts as usize {
            self.part(time / parts, fire);
        }
    }

    fn part(&mut self, time: f32, fire: f32) {
        let Some(first) = self.cells.first() else {
            return;
        };
        let surface = first.temperature;
        self.heat.fill(0.0);
        self.heat[0] = 25.0 * (fire - surface) + 0.8 * RADIATION * (fire.powi(4) - surface.powi(4));
        for (i, two) in self.cells.windows(2).enumerate() {
            let flow = between(&two[0], &two[1]) / self.cell;
            self.heat[i] -= flow;
            self.heat[i + 1] += flow;
        }
        for (wood, heat) in self.cells.iter_mut().zip(&self.heat) {
            wood.warm(heat / self.cell * time, time);
        }
    }

    /// Takes the char off, down to the wood that is still firm.
    pub fn brush(&mut self) {
        let loose = |w: &&Wood| w.fresh < 0.2 * DENSITY;
        let count = self.cells.iter().take_while(loose).count();
        self.cells.drain(..count);
        self.heat.truncate(self.cells.len());
        self.lost += count as f32 * self.cell;
    }

    /// How deep the fire got, in meters from the first surface: up to the line where it is 300 °C,
    /// as engineers count it.
    #[must_use]
    pub fn charred(&self) -> f32 {
        let line = 573.0;
        let Some(i) = self.cells.iter().position(|w| w.temperature < line) else {
            return self.lost + self.cells.len() as f32 * self.cell;
        };
        if i == 0 {
            return self.lost;
        }
        let (hot, cold) = (self.cells[i - 1].temperature, self.cells[i].temperature);
        let part = (hot - line) / (hot - cold);
        self.lost + self.cell * (i as f32 - 0.5 + part)
    }
}
