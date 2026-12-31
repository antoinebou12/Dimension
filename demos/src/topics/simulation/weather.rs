//! A slice of the sky, and one bubble of air that rises.

use super::check;
use algorithms::simulation::weather::{Climate, Sky};
use wasm_bindgen::prelude::*;

const COLUMNS: usize = 240;
const ROWS: usize = 120;

/// Weather above some land.
#[wasm_bindgen]
pub struct WeatherLab {
    sky: Sky,
}

#[wasm_bindgen]
impl WeatherLab {
    /// `land` is `"flat"`, `"mountain"` or `"valley"`, and `cell` is the size of a cell in meters. The
    /// air has a temperature in °C and a humidity from 0 to 1 at the ground, gets colder by `drop`
    /// degrees for each kilometer up to the height `lid`, and blows to the right with `wind` meters
    /// per second.
    #[wasm_bindgen(constructor)]
    pub fn new(
        land: &str,
        cell: f32,
        celsius: f32,
        humidity: f32,
        drop: f32,
        lid: f32,
        wind: f32,
    ) -> Result<WeatherLab, String> {
        check("the size of a cell", f64::from(cell), 5.0..=500.0)?;
        let wide = COLUMNS as f32 * cell;
        let height: Box<dyn Fn(f32) -> f32> = match land {
            "flat" => Box::new(|_| 0.0),
            "mountain" => {
                Box::new(move |x| 0.1 * wide * (-((x / wide - 0.42) / 0.10).powi(2)).exp())
            }
            "valley" => Box::new(move |x| {
                let x = x / wide;
                wide * (0.054 + 0.046 * (8.0 * x).cos() + 0.008 * (25.0 * x).sin())
            }),
            other => return Err(format!("there is no land with the name {other}")),
        };
        let climate = climate(celsius, humidity, drop, lid);
        Ok(Self {
            sky: Sky::new(COLUMNS, ROWS, cell, climate, wind.clamp(0.0, 25.0), height),
        })
    }

    /// Watts of the sun for each square meter. Below 0, it is night and the ground gets cold.
    #[wasm_bindgen(js_name = setSun)]
    pub fn set_sun(&mut self, watts: f32) {
        self.sky.sun = watts.clamp(-200.0, 1000.0);
    }

    /// Lets some seconds pass.
    pub fn step(&mut self, time: f32) {
        self.sky.step(time);
    }

    /// Warms the air by some kelvins at a place in a picture, from 0 to 1 to the right and down.
    pub fn heat(&mut self, x: f32, y: f32, kelvins: f32) {
        let place = self.sky.place(x, y);
        let radius = 7.0 * self.sky.cell();
        self.sky.heat(place, radius, kelvins, 0.03 * kelvins);
    }

    /// Red, green, blue and opacity of each pixel, from the top row on.
    pub fn picture(&self, width: usize, height: usize, time: f32) -> Vec<u8> {
        self.sky.picture(width, height, time)
    }

    /// Lowest and highest place with a cloud in meters, the fastest wind upwards in meters per
    /// second, the average rain in millimeters, and the temperatures near the ground at the left and
    /// behind the middle.
    pub fn numbers(&self) -> Vec<f32> {
        let sky = &self.sky;
        let (mut low, mut high) = (f32::NAN, f32::NAN);
        for i in (0..sky.cloud.len()).filter(|&i| sky.cloud[i] > 2e-5) {
            let height = (i / COLUMNS) as f32 * sky.cell();
            (low, high) = (low.min(height), high.max(height));
        }
        let up = sky.flow.up.iter().fold(0.0_f32, |most, up| most.max(*up));
        let rain = sky.fallen.iter().sum::<f32>() / COLUMNS as f32;
        let near = |from: usize| {
            let cells = (from..from + 24).map(|column| sky.celsius(3 * COLUMNS + column));
            cells.sum::<f32>() / 24.0
        };
        vec![low, high, up, rain, near(8), near(COLUMNS * 5 / 8)]
    }
}

fn climate(celsius: f32, humidity: f32, drop: f32, lid: f32) -> Climate {
    Climate {
        celsius: celsius.clamp(-30.0, 45.0),
        humidity: humidity.clamp(0.02, 1.0),
        drop: drop.clamp(0.0, 12.0),
        lid: lid.max(100.0),
    }
}

/// A bubble that is warmer than the air at the ground by some kelvins. For every 100 meters of height:
/// the height, the temperature of the bubble and of the air around it in °C, and the grams of droplets
/// in each kilogram of the bubble.
#[wasm_bindgen(js_name = airBubble)]
pub fn air_bubble(celsius: f32, humidity: f32, drop: f32, lid: f32, warmer: f32) -> Vec<f32> {
    let way = climate(celsius, humidity, drop, lid).bubble(warmer.clamp(0.0, 20.0), 50.0);
    let shown = way.into_iter().step_by(2);
    let points = shown.map(|[height, bubble, air, cloud]| {
        [height, bubble - 273.15, air - 273.15, 1000.0 * cloud]
    });
    points.flatten().collect()
}

/// The temperature in °C at which fog forms in this air.
#[wasm_bindgen(js_name = dewPoint)]
pub fn dew_point(celsius: f32, humidity: f32) -> f32 {
    climate(celsius, humidity, 6.5, 1e4).dew_point()
}
