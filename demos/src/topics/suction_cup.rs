//! Bindings of `algorithms::mechanics::suction_cup`.

use algorithms::mechanics::suction_cup::{Cup, Hold, OUTSIDE, Pull, SuctionCup};
use wasm_bindgen::prelude::*;

use super::rough_contact::within;

/// A leak takes about so many seconds in the picture, however long it takes in truth.
const PICTURE: f64 = 9.0;

/// The largest number of the row 1, 2, 5, 10, 20, … that is not larger than `x`.
fn round_down(x: f64) -> f64 {
    let ten = 10_f64.powf(x.log10().floor());
    let first = [5.0, 2.0, 1.0].into_iter().find(|f| f * ten <= x);
    first.unwrap_or(1.0) * ten
}

/// A suction cup on a plate, with a pull on it.
#[wasm_bindgen]
pub struct SuctionLab {
    held: SuctionCup,
    left: f64,
    off: bool,
    rate: f64,
}

#[wasm_bindgen]
impl SuctionLab {
    /// A cup with a radius in meters, pressed on until the share `left` of the air is still there.
    #[wasm_bindgen(constructor)]
    pub fn new(radius: f64, left: f64) -> Result<Self, String> {
        let left = within(left, 0.0, 1.0, "the rest of the air")?;
        let cup = Cup::new(within(radius, 0.005, 0.5, "the radius")?);
        Ok(Self {
            held: SuctionCup::press(cup, left),
            left,
            off: false,
            rate: 1.0,
        })
    }

    /// Sets the height of the handle above the plate and the gap below the rim, both in meters.
    #[wasm_bindgen(js_name = setCup)]
    pub fn set_cup(&mut self, handle: f64, gap: f64) -> Result<(), String> {
        self.held.cup.handle = within(handle, 0.0, 1.0, "the height of the handle")?;
        self.held.cup.gap = within(gap, 1e-9, 1e-3, "the gap")?;
        Ok(())
    }

    /// Sets the pull in newtons, and its angle in degrees away from straight up.
    #[wasm_bindgen(js_name = setPull)]
    pub fn set_pull(&mut self, force: f64, degrees: f64) -> Result<(), String> {
        self.held.pull = Pull {
            force: within(force, 0.0, 1e5, "the pull")?,
            angle: within(degrees, 0.0, 90.0, "the angle")?.to_radians(),
        };
        self.off |= self.held.hold() == Hold::Off;
        Ok(())
    }

    /// Presses the cup on again until the share `left` of the air is still there.
    pub fn press(&mut self, left: f64) -> Result<(), String> {
        self.left = within(left, 0.0, 1.0, "the rest of the air")?;
        let pull = self.held.pull;
        self.held = SuctionCup::press(self.held.cup, self.left);
        self.held.pull = pull;
        self.off = false;
        Ok(())
    }

    /// Goes on by some seconds of the picture. How long they are in truth depends on the leak, and the
    /// result is the number of seconds for each second of the picture.
    pub fn step(&mut self, seconds: f64) -> f64 {
        if !self.off && seconds > 0.0 && seconds.is_finite() {
            let fills_in = self.held.fills_in();
            if fills_in.is_finite() && fills_in > 0.0 {
                self.rate = round_down(fills_in / PICTURE);
                self.held.step(seconds.min(0.1) * self.rate);
            }
        }
        self.off |= self.held.hold() == Hold::Off;
        self.rate
    }

    /// What it does: `holds`, `slides`, `opens` or `off`.
    #[wasm_bindgen(getter)]
    pub fn hold(&self) -> String {
        let hold = if self.off {
            Hold::Off
        } else {
            self.held.hold()
        };
        match hold {
            Hold::Holds => "holds",
            Hold::Slides => "slides",
            Hold::Opens => "opens",
            Hold::Off => "off",
        }
        .into()
    }

    /// Height of the dome and of the free dome in m, pressure below the cup in Pa, the force of the
    /// outer air in N, the leak in m³/s of outer air, seconds since the press, and the share of the
    /// air that is in it, compared with a cup that was not pressed.
    pub fn state(&self) -> Vec<f64> {
        let SuctionCup { cup, air, time, .. } = self.held;
        let full = OUTSIDE * cup.volume(cup.dome);
        if self.off {
            return vec![cup.dome, cup.dome, OUTSIDE, 0.0, 0.0, time, 1.0];
        }
        vec![
            self.held.dome(),
            cup.dome,
            self.held.pressure(),
            self.held.suction(),
            self.held.leak() / OUTSIDE,
            time,
            air / full,
        ]
    }

    /// The area below the cup times the pressure outside, in newtons. No cup can hold more.
    #[wasm_bindgen(getter)]
    pub fn best(&self) -> f64 {
        OUTSIDE * self.held.cup.area()
    }

    /// Seconds until a side opens, for the pull as it is.
    #[wasm_bindgen(js_name = holdsFor)]
    pub fn holds_for(&self) -> f64 {
        if self.off { 0.0 } else { self.held.holds_for() }
    }

    /// Around the rim, from the side that the pull goes to: the push in N/m and how far it has lifted
    /// in m. Everything is 0 if the cup is off.
    pub fn rim(&self, count: usize) -> Vec<f64> {
        let rim = if self.off { None } else { self.held.rim() };
        let angle = |i: usize| i as f64 / count as f64 * std::f64::consts::TAU;
        (0..count.min(1000))
            .flat_map(|i| rim.map_or([0.0; 2], |r| [r.push(angle(i)), r.lift(angle(i))]))
            .collect()
    }

    /// The strongest pull in N that it can take under the current angle, with the air that is in it now.
    #[wasm_bindgen(getter)]
    pub fn limit(&self) -> f64 {
        let [opens, slides] = self.held.limits(self.held.pull.angle);
        if self.off { 0.0 } else { opens.min(slides) }
    }

    /// The pulls in N at which the rim opens and at which the cup slides, for `count` angles from 0 to
    /// 90°, with the air that is in it now.
    pub fn limits(&self, count: usize) -> Vec<f64> {
        let last = (count.clamp(2, 200) - 1) as f64;
        (0..count.clamp(2, 200))
            .flat_map(|i| {
                self.held
                    .limits(i as f64 / last * std::f64::consts::FRAC_PI_2)
            })
            .collect()
    }

    /// How strong the cup will be: for some moments from now, the seconds since the press and the
    /// pull in N that it can take under the current angle.
    pub fn future(&self, count: usize) -> Vec<f64> {
        let mut cup = self.held;
        let mut out = Vec::new();
        for _ in 0..count.min(200) {
            let [opens, slides] = cup.limits(cup.pull.angle);
            out.extend([cup.time, opens.min(slides)]);
            if self.off || matches!(cup.hold(), Hold::Opens | Hold::Off) {
                break;
            }
            cup.step(0.06 * cup.fills_in());
        }
        out
    }
}
