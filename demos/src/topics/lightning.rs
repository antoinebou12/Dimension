//! Bindings of `algorithms::fields::lightning` for its page.

use super::fields::colored;
use algorithms::fields::lightning::{Bolt, Hit, effect};
use algorithms::statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// How far the drawn points are from the middle of their cells, so that no grid shows.
const LOOSE: f32 = 0.7;

/// One bolt of lightning. All places are in cells, with the first row on the ground.
#[wasm_bindgen]
pub struct BoltLab {
    bolt: Bolt,
    size: [usize; 3],
    grounded: bool,
    /// Voltage of each cell of the first layer, and how many pieces are in it.
    voltage: Vec<f32>,
    known: usize,
}

#[wasm_bindgen]
impl BoltLab {
    /// Calm air. A depth of 1 makes it flat.
    #[wasm_bindgen(constructor)]
    pub fn new(
        columns: usize,
        rows: usize,
        depth: usize,
        picky: i32,
        seed: u32,
    ) -> Result<BoltLab, String> {
        let size = [columns, rows, depth];
        if size.iter().any(|n| !(1..=300).contains(n)) || columns * rows * depth > 4_000_000 {
            return Err(format!("{columns} × {rows} × {depth} cells are too many"));
        }
        Ok(Self {
            bolt: Bolt::new(size, picky.clamp(0, 30), u64::from(seed)),
            size,
            grounded: false,
            voltage: vec![0.0; columns * rows],
            known: 0,
        })
    }

    /// Puts a ground below the cells, and a storm above.
    #[wasm_bindgen(js_name = setGround)]
    pub fn set_ground(&mut self, storm: f32) {
        self.bolt.set_ground(storm);
        self.grounded = true;
        let columns = self.size[0];
        for (i, voltage) in self.voltage.iter_mut().enumerate() {
            *voltage = storm * ((i / columns) as f32 + 0.5);
        }
    }

    /// Puts a rod of metal on the ground.
    #[wasm_bindgen(js_name = addMetal)]
    pub fn add_metal(&mut self, x: i32, z: i32, tall: usize) {
        self.bolt.add_metal([x, 0, z], tall);
    }

    /// Lets the bolt begin.
    pub fn start(&mut self, x: i32, y: i32, z: i32) {
        self.bolt.start([x, y, z]);
    }

    /// Grows by some pieces: 0 for nothing hit, 1 for the ground and 2 for metal.
    pub fn grow(&mut self, count: usize) -> u32 {
        match self.bolt.grow(count) {
            None => 0,
            Some(Hit::Ground) => 1,
            Some(Hit::Metal) => 2,
        }
    }

    /// How many pieces there are.
    pub fn count(&self) -> usize {
        self.bolt.pieces().len()
    }

    /// For each piece: its place, the piece before it, and how many pieces it feeds.
    pub fn pieces(&self) -> Vec<f32> {
        let feeds = self.bolt.feeds();
        let all = self.bolt.pieces().iter().enumerate();
        all.flat_map(|(i, piece)| {
            let mut random = Pcg32::new(i as u64);
            let [x, y, z] = std::array::from_fn(|k| {
                let loose = if self.size[k] > 1 { LOOSE } else { 0.0 };
                piece.cell[k] as f32 + loose * (random.unit_f32() - 0.5)
            });
            [x, y, z, piece.from as f32, feeds[i] as f32]
        })
        .collect()
    }

    /// The last piece, and all before it up to the first.
    pub fn way(&self) -> Vec<usize> {
        self.bolt.way(self.count().saturating_sub(1))
    }

    /// Cell of the last piece.
    pub fn end(&self) -> Vec<i32> {
        let last = self.bolt.pieces().last();
        last.map_or(Vec::new(), |piece| piece.cell.to_vec())
    }

    /// For each place where the bolt could grow: the place and its chance.
    pub fn spots(&self) -> Vec<f32> {
        let all = self.bolt.spots();
        all.flat_map(|([x, y, z], chance)| [x as f32, y as f32, z as f32, chance])
            .collect()
    }

    /// How branched it is: 1 for a line and 2 for a disc. It is not a number for a short bolt.
    pub fn dimension(&self) -> f64 {
        self.bolt.dimension().unwrap_or(f64::NAN)
    }

    /// The voltage as a picture, from the top row on. A table gives 256 colors.
    pub fn picture(&mut self, table: &[u8]) -> Result<Vec<u8>, String> {
        let [columns, rows, _] = self.size;
        for piece in &self.bolt.pieces()[self.known..] {
            for (i, voltage) in self.voltage.iter_mut().enumerate() {
                let place = [(i % columns) as f32, (i / columns) as f32, 0.0];
                *voltage += effect(piece.cell, place, self.grounded);
            }
        }
        self.known = self.count();
        let most = self.voltage.iter().fold(1e-6_f32, |m, v| m.max(*v));
        let from_top = (0..rows)
            .rev()
            .flat_map(|row| &self.voltage[row * columns..][..columns]);
        colored(from_top.map(|v| f64::from(2.0 * v / most - 1.0)), table)
    }
}
