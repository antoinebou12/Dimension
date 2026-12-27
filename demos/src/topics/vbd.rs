//! Bindings of `algorithms::mechanics::vbd`.

use algorithms::mechanics::vbd::Net;
use wasm_bindgen::prelude::*;

const FRAME: f64 = 1.0 / 60.0;

/// A hanging net that a step at a time or a point at a time moves.
#[wasm_bindgen]
pub struct VbdNet {
    net: Net,
    columns: usize,
}

#[wasm_bindgen]
impl VbdNet {
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize, spacing: f64, stiffness: f64) -> Result<Self, String> {
        if !(2..=60).contains(&columns) || !(2..=60).contains(&rows) || spacing <= 0.0 {
            return Err(format!("no net with {columns} × {rows} points"));
        }
        let mut net = Net::new(columns, rows, spacing);
        net.stiffness = stiffness.clamp(1.0, 1e9);
        Ok(Self { net, columns })
    }

    #[wasm_bindgen(setter)]
    pub fn set_stiffness(&mut self, stiffness: f64) {
        self.net.stiffness = stiffness.clamp(1.0, 1e9);
    }

    pub fn points(&self) -> Vec<f64> {
        self.net.points().as_flattened().to_vec()
    }

    /// Two numbers of points for each spring.
    pub fn springs(&self) -> Vec<u32> {
        self.net
            .springs()
            .iter()
            .flat_map(|s| s.ends)
            .map(|i| i as u32)
            .collect()
    }

    /// Group of each point.
    pub fn colors(&self) -> Vec<u8> {
        self.net.colors().iter().map(|&c| c as u8).collect()
    }

    /// Whether each point is held.
    pub fn held(&self) -> Vec<u8> {
        (0..self.net.points().len())
            .map(|i| u8::from(self.net.is_fixed(i)))
            .collect()
    }

    /// Puts a point somewhere.
    pub fn place(&mut self, point: usize, x: f64, y: f64) {
        if point < self.net.points().len() && x.is_finite() && y.is_finite() {
            self.net.place(point, [x, y]);
        }
    }

    /// Holds a point, or lets it go. The two upper corners always stay.
    pub fn hold(&mut self, point: usize, held: bool) {
        if point < self.net.points().len() && point != 0 && point != self.columns - 1 {
            self.net.hold(point, held);
        }
    }

    /// Solves one step of time and tells about each move: the point, where it was, where it goes,
    /// and the energy of the net after the move. The net itself stays as it is.
    pub fn watch(&self, rounds: usize) -> Vec<f64> {
        let mut net = self.net.clone();
        net.begin(FRAME);
        let mut points = net.points().to_vec();
        let order = net.order().to_vec();
        let mut out = vec![net.energy()];
        for &point in order.iter().cycle().take(rounds.min(100) * order.len()) {
            net.solve_point(point);
            let (from, to) = (points[point], net.points()[point]);
            out.extend([point as f64, from[0], from[1], to[0], to[1], net.energy()]);
            points[point] = to;
        }
        out
    }

    /// Moves the net by one picture.
    pub fn step(&mut self, rounds: usize) {
        self.net.step(FRAME, rounds.min(200));
    }

    /// How much longer the longest spring is than without a force, as a share.
    #[wasm_bindgen(getter)]
    pub fn stretch(&self) -> f64 {
        self.net.stretch()
    }
}
