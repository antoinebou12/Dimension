//! Browser bindings for falling sand and Conway's Game of Life cellular automata.

use super::check;
use algorithms::simulation::cellular::{Element, FallingSand, GameOfLife, LifeRule};
use wasm_bindgen::prelude::*;

/// Interactive falling sand cellular automaton for the browser.
#[wasm_bindgen]
pub struct FallingSandLab {
    world: FallingSand,
}

#[wasm_bindgen]
impl FallingSandLab {
    /// Builds an empty falling sand world of `width` by `height` cells.
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize, seed: u32) -> Result<FallingSandLab, String> {
        check("the width", width as f64, 16.0..=512.0)?;
        check("the height", height as f64, 16.0..=512.0)?;
        Ok(Self {
            world: FallingSand::new(width, height, u64::from(seed)),
        })
    }

    /// Clears the grid and builds a preset (`"hourglass"`, `"waterfall"`, or `"sandpile"`).
    #[wasm_bindgen(js_name = loadPreset)]
    pub fn load_preset(&mut self, name: &str) {
        self.world.load_preset(name);
    }

    /// Paints a filled disk of `element` centered at `(center_x, center_y)`.
    pub fn paint(&mut self, center_x: i32, center_y: i32, radius: i32, element: u8) {
        self.world.paint(
            center_x,
            center_y,
            radius.clamp(0, 24),
            Element::from_u8(element),
        );
    }

    /// Clears every cell to empty air.
    pub fn clear(&mut self) {
        self.world.clear();
    }

    /// Advances the automaton by `steps` ticks (clamped to avoid freezing the tab).
    pub fn step(&mut self, steps: u32) {
        for _ in 0..steps.min(16) {
            self.world.step();
        }
    }

    /// Returns tightly packed RGBA pixels (4 bytes per cell).
    pub fn rgba(&self, dark: bool) -> Vec<u8> {
        self.world.rgba(dark)
    }

    /// Returns cell counts for `[Empty, Sand, Water, Stone, Wood, Fire, Steam]`.
    pub fn counts(&self) -> Vec<u32> {
        self.world.counts().to_vec()
    }
}

/// Interactive Conway's Game of Life (and HighLife / Seeds) automaton for the browser.
#[wasm_bindgen]
pub struct GameOfLifeLab {
    life: GameOfLife,
}

#[wasm_bindgen]
impl GameOfLifeLab {
    /// Builds an empty Game of Life grid of `width` by `height` cells.
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize) -> Result<GameOfLifeLab, String> {
        check("the width", width as f64, 5.0..=512.0)?;
        check("the height", height as f64, 5.0..=512.0)?;
        Ok(Self {
            life: GameOfLife::new(width, height),
        })
    }

    /// Selects `"conway"`, `"highlife"`, or `"seeds"`.
    #[wasm_bindgen(js_name = setRule)]
    pub fn set_rule(&mut self, rule: &str) {
        self.life.set_rule(LifeRule::from_name(rule));
    }

    /// Enables or disables toroidal wrapping around the borders.
    #[wasm_bindgen(js_name = setWrap)]
    pub fn set_wrap(&mut self, wrap: bool) {
        self.life.set_wrap(wrap);
    }

    /// Stamps a named pattern (`"gun"`, `"pulsar"`, `"r-pentomino"`, `"glider"`, `"blinker"`, or `"random"`).
    pub fn stamp(&mut self, pattern: &str, center_x: usize, center_y: usize, seed: u32) {
        self.life
            .stamp(pattern, center_x, center_y, u64::from(seed));
    }

    /// Sets one cell alive or dead.
    #[wasm_bindgen(js_name = setCell)]
    pub fn set_cell(&mut self, col: usize, row: usize, alive: bool) {
        self.life.set(col, row, alive);
    }

    /// Clears all living cells and resets the generation counter.
    pub fn clear(&mut self) {
        self.life.clear();
    }

    /// Advances the grid by `steps` synchronous generations.
    pub fn step(&mut self, steps: u32) {
        for _ in 0..steps.min(16) {
            self.life.step();
        }
    }

    /// Age of each cell in generations, row by row, and 0 for a dead one.
    pub fn cells(&self) -> Vec<u8> {
        self.life.cells().to_vec()
    }

    /// Number of living neighbors of each cell.
    pub fn neighbors(&self) -> Vec<u8> {
        (0..self.life.width() * self.life.height())
            .map(|i| {
                self.life
                    .neighbors(i % self.life.width(), i / self.life.width())
            })
            .collect()
    }

    /// Returns tightly packed RGBA pixels (4 bytes per cell).
    pub fn rgba(&self, dark: bool) -> Vec<u8> {
        self.life.rgba(dark)
    }

    /// Number of generations stepped so far.
    pub fn generation(&self) -> u32 {
        self.life.generation().min(u32::MAX as u64) as u32
    }

    /// Number of currently living cells.
    pub fn alive(&self) -> u32 {
        self.life.alive_count() as u32
    }
}
