//! Bindings of `algorithms::mechanics::rough_contact` for the page about rough contact.
//!
//! Lengths are in micrometers, pressures in MPa, and forces in millionths of a newton (µN).

use algorithms::mechanics::rough_contact::{Grid, RoughSurface, Theory, Tip};
use algorithms::more_statistic::{Pcg32, distributions::normal_density};
use wasm_bindgen::prelude::*;

/// Rubber with a Young's modulus of 3 MPa, on glass. The tips are as round as a ball of 10 µm.
const TIP: Tip = Tip {
    radius: 10.0,
    modulus: 3.0 / (1.0 - 0.5 * 0.5),
};
/// Peaks along each side, and the distance between them.
const PEAKS: usize = 20;
const SPACING: f64 = 10.0;
const SIDE: f64 = PEAKS as f64 * SPACING;
const SEED: u64 = 12;

/// Checks a number from JavaScript.
pub(super) fn within(value: f64, low: f64, high: f64, name: &str) -> Result<f64, String> {
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "{name} must be between {low} and {high}, not {value}"
        ))
    }
}

fn surface(spread: f64) -> Result<RoughSurface, String> {
    let spread = within(spread, 0.0, 1.0, "the spread")?;
    RoughSurface::random(TIP, [PEAKS, PEAKS], SPACING, spread, &mut Pcg32::new(SEED))
        .map_err(|e| e.to_string())
}

/// A square piece of rough rubber with a flat glass plate on it.
#[wasm_bindgen]
pub struct RoughPress {
    /// The peaks under the plate, and the others.
    under: RoughSurface,
    beside: Option<RoughSurface>,
    width: f64,
    plate: f64,
}

#[wasm_bindgen]
impl RoughPress {
    /// The heights of the peaks have the standard deviation `spread`. The plate covers a share of
    /// the rubber from the left side, and presses with `load`.
    #[wasm_bindgen(constructor)]
    pub fn new(spread: f64, share: f64, load: f64) -> Result<Self, String> {
        let width = SIDE * within(share, 0.1, 1.0, "the share")?;
        let all = surface(spread)?;
        let under = all.under(width).map_err(|e| e.to_string())?;
        let rest = all.peaks().iter().filter(|peak| peak.at[0] >= width);
        let mut press = Self {
            plate: under.press(0.0),
            beside: RoughSurface::new(TIP, rest.copied().collect()).ok(),
            under,
            width,
        };
        press.press(load)?;
        Ok(press)
    }

    /// Presses with another load.
    pub fn press(&mut self, load: f64) -> Result<(), String> {
        self.plate = self.under.press(within(load, 0.0, 1e4, "the load")?);
        Ok(())
    }

    /// Length of a side of the rubber.
    #[wasm_bindgen(getter)]
    pub fn side(&self) -> f64 {
        SIDE
    }

    /// Height of the plate above the mean height of the peaks.
    #[wasm_bindgen(getter)]
    pub fn plate(&self) -> f64 {
        self.plate
    }

    /// Visible area, area that touches, load, highest pressure, number of peaks that touch, and
    /// number of separate spots.
    pub fn numbers(&self) -> Vec<f64> {
        let contact = self.under.contact(self.plate);
        vec![
            self.width * SIDE,
            contact.area,
            contact.load,
            TIP.highest_pressure(self.under.peaks()[0].height - self.plate),
            contact.peaks,
            self.under.spots(self.plate) as f64,
        ]
    }

    /// Place, radius and highest pressure of each peak that touches: x, y, radius, pressure.
    pub fn spots(&self) -> Vec<f32> {
        self.under
            .touching(self.plate)
            .flat_map(|(peak, depth)| {
                let radius = (TIP.area(depth) / std::f64::consts::PI).sqrt();
                [peak.at[0], peak.at[1], radius, TIP.highest_pressure(depth)]
            })
            .map(|v| v as f32)
            .collect()
    }

    /// Heights at the corners of a square grid with `cells` cells along each side.
    pub fn heights(&self, cells: usize, floor: f64) -> Result<Vec<f32>, String> {
        if !(1..=400).contains(&cells) {
            return Err("a picture has 1 to 400 cells along each side".into());
        }
        let step = SIDE / cells as f64;
        self.picture(
            floor,
            &Grid {
                start: [0.0; 2],
                step: [step; 2],
                size: [cells + 1; 2],
            },
            false,
        )
    }

    /// Heights along a cut at a place `y`, at `cells` + 1 points. `free` shows the surface without
    /// the plate.
    pub fn cut(&self, y: f64, cells: usize, floor: f64, free: bool) -> Result<Vec<f32>, String> {
        let y = within(y, 0.0, SIDE, "the place of the cut")?;
        self.picture(floor, &line(y, cells)?, free)
    }

    /// Pressure along the same cut.
    #[wasm_bindgen(js_name = cutPressure)]
    pub fn cut_pressure(&self, y: f64, cells: usize) -> Result<Vec<f32>, String> {
        let grid = line(y, cells)?;
        Ok((0..grid.size[0])
            .map(|i| {
                self.under
                    .pressure(self.plate, [i as f64 * grid.step[0], y]) as f32
            })
            .collect())
    }

    /// The place `y` of the highest peak, where a cut shows the most.
    #[wasm_bindgen(js_name = bestCut)]
    pub fn best_cut(&self) -> f64 {
        self.under.peaks()[0].at[1]
    }

    fn picture(&self, floor: f64, grid: &Grid, free: bool) -> Result<Vec<f32>, String> {
        let floor = within(floor, -100.0, 100.0, "the floor")?;
        let plate = if free { f64::MAX } else { self.plate };
        let mut heights = self.under.heights(plate, floor, grid);
        // No plate presses the other peaks.
        if let Some(beside) = &self.beside {
            for (height, other) in heights
                .iter_mut()
                .zip(beside.heights(f64::MAX, floor, grid))
            {
                *height = height.max(other);
            }
        }
        Ok(heights.into_iter().map(|v| v as f32).collect())
    }
}

/// A grid with one row.
fn line(y: f64, cells: usize) -> Result<Grid, String> {
    if !(1..=2000).contains(&cells) {
        return Err("a cut has 1 to 2000 cells".into());
    }
    Ok(Grid {
        start: [0.0, y],
        step: [SIDE / cells as f64, 1.0],
        size: [cells + 1, 1],
    })
}

/// How the area grows with the load: for the surface of the page, for the theory, and for one smooth
/// ball of the same rubber.
#[wasm_bindgen]
pub struct RoughGrowth {
    surface: RoughSurface,
    theory: Theory,
    /// The ball touches as much as the surface under this load.
    ball: Tip,
    most: f64,
}

#[wasm_bindgen]
impl RoughGrowth {
    #[wasm_bindgen(constructor)]
    pub fn new(spread: f64, most: f64) -> Result<Self, String> {
        let most = within(most, 1.0, 1e4, "the load")?;
        let surface = surface(spread)?;
        let area = surface.contact(surface.press(most)).area;
        // By Hertz, the radius of the contact is (3 F R / 4 E)^(1/3).
        let edge = (area / std::f64::consts::PI).sqrt();
        let radius = edge.powi(3) * TIP.modulus / (0.75 * most);
        Ok(Self {
            surface,
            theory: Theory {
                tip: TIP,
                density: 1.0 / (SPACING * SPACING),
                spread,
            },
            ball: Tip { radius, ..TIP },
            most,
        })
    }

    /// Areas under a load: surface, theory and ball.
    pub fn areas(&self, load: f64) -> Result<Vec<f64>, String> {
        let load = within(load, 0.0, 2.0 * self.most, "the load")?;
        let visible = SIDE * SIDE;
        Ok(vec![
            self.surface.contact(self.surface.press(load)).area,
            visible * self.theory.contact(self.theory.press(load / visible)).area,
            self.ball.area(self.ball.depth(load)),
        ])
    }

    /// Radius of the smooth ball.
    #[wasm_bindgen(getter, js_name = ballRadius)]
    pub fn ball_radius(&self) -> f64 {
        self.ball.radius
    }

    /// Height of the plate under a load, and the number of peaks that it touches.
    pub fn plate(&self, load: f64) -> Result<Vec<f64>, String> {
        let plate = self
            .surface
            .press(within(load, 0.0, 2.0 * self.most, "the load")?);
        Ok(vec![plate, self.surface.contact(plate).peaks])
    }

    /// How many peaks the bell curve expects in a part of the heights around `height`.
    pub fn expected(&self, height: f64, part: f64) -> f64 {
        let spread = self.theory.spread;
        let all = self.surface.peaks().len() as f64;
        all * part / spread * normal_density(height / spread)
    }

    /// Heights of all peaks, from the highest to the lowest.
    #[wasm_bindgen(js_name = peakHeights)]
    pub fn peak_heights(&self) -> Vec<f64> {
        self.surface.peaks().iter().map(|p| p.height).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_shows_what_it_says() {
        for spread in [0.2, 0.5, 0.8] {
            for share in [1.0, 0.5, 0.25] {
                for load in [0.0, 100.0, 400.0, 3000.0] {
                    let press = RoughPress::new(spread, share, load).unwrap();
                    let numbers = press.numbers();
                    assert!((numbers[2] - load).abs() < 1e-6);
                    assert_eq!(press.spots().len(), 4 * numbers[4] as usize);
                    // The spots cover only a part of the plate.
                    assert!(numbers[1] < 0.5 * numbers[0]);
                    // Hardly any peak that touches hides under a higher neighbor.
                    let peaks = press.under.peaks();
                    let hidden = press.under.touching(press.plate).filter(|(peak, _)| {
                        peaks.iter().any(|other| {
                            let away = (peak.at[0] - other.at[0]).hypot(peak.at[1] - other.at[1]);
                            other.height - away * away / (2.0 * TIP.radius) > peak.height
                        })
                    });
                    assert!(hidden.count() as f64 <= 0.04 * numbers[4]);
                }
            }
        }
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(RoughPress::new(f64::NAN, 1.0, 1.0).is_err());
        assert!(RoughPress::new(0.5, 0.0, 1.0).is_err());
        assert!(RoughPress::new(0.5, 1.0, -1.0).is_err());
        let press = RoughPress::new(0.5, 1.0, 1.0).unwrap();
        assert!(press.heights(0, 0.0).is_err());
        assert!(press.cut(1.0, 0, 0.0, false).is_err());
        assert!(press.cut(-1.0, 10, 0.0, false).is_err());
        assert!(RoughGrowth::new(0.5, 0.0).is_err());
        assert!(RoughGrowth::new(0.5, 10.0).unwrap().areas(50.0).is_err());
    }

    #[test]
    fn equal_peaks_behave_like_one_ball() {
        let growth = |spread: f64| {
            let growth = RoughGrowth::new(spread, 1000.0).unwrap();
            let [once, twice] = [500.0, 1000.0].map(|load| growth.areas(load).unwrap());
            [0, 1, 2].map(|i| twice[i] / once[i])
        };
        let ball = 2f64.powf(2.0 / 3.0);
        for factor in growth(0.0) {
            assert!((factor - ball).abs() < 1e-6);
        }
        let [surface, theory, one] = growth(0.5);
        assert!(surface > 1.8 && theory > 1.8);
        assert!((one - ball).abs() < 1e-9);
    }
}
