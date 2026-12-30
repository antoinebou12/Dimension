//! Bindings of [`algorithms::rendering::lettering`].

use algorithms::rendering::lettering::{self, Atlas, Letter, Placed};
use wasm_bindgen::prelude::*;

/// Draws a line of text. The first number is the width of the picture, and then comes the ink of each
/// pixel, from 0 to 1.
#[wasm_bindgen(js_name = letteringDraw)]
pub fn lettering_draw(text: &str, scale: f64, pen: f64) -> Vec<f32> {
    let (columns, ink) = lettering::draw(text, scale, pen);
    std::iter::once(columns as f64)
        .chain(ink)
        .map(|value| value as f32)
        .collect()
}

/// The path of the pen for a line of text, with three numbers for each point: the stroke, x and y.
#[wasm_bindgen(js_name = letteringPath)]
pub fn lettering_path(text: &str) -> Vec<f32> {
    let mut path = Vec::new();
    let mut stroke = 0.0;
    for (character, start, _) in lettering::line(text) {
        for points in lettering::letter(character).strokes {
            let numbers = |&[x, y]: &[f64; 2]| [stroke, (start + x) as f32, y as f32];
            path.extend(points.iter().flat_map(numbers));
            stroke += 1.0;
        }
    }
    path
}

fn first(text: &str) -> char {
    text.chars().next().unwrap_or(' ')
}

/// The points that a letter is drawn with, with four numbers for each: the stroke, x, y, and 1 for a
/// control point.
#[wasm_bindgen(js_name = letteringPoints)]
pub fn lettering_points(character: &str) -> Vec<f32> {
    let strokes = lettering::control_points(first(character));
    let mut numbers = Vec::new();
    for (i, points) in strokes.into_iter().enumerate() {
        for ([x, y], control) in points {
            numbers.extend([i as f32, x as f32, y as f32, f32::from(u8::from(control))]);
        }
    }
    numbers
}

/// A letter, to ask for distances.
#[wasm_bindgen]
pub struct PenLetter(Letter);

#[wasm_bindgen]
impl PenLetter {
    #[wasm_bindgen(constructor)]
    pub fn new(character: &str) -> Self {
        Self(lettering::letter(first(character)))
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> f64 {
        self.0.width
    }

    /// The distance from a point to the path.
    pub fn distance(&self, x: f64, y: f64) -> f64 {
        self.0.distance([x, y])
    }

    /// The distances for a picture with its upper left corner at (`left`, `top`), row by row.
    pub fn distances(
        &self,
        left: f64,
        top: f64,
        step: f64,
        columns: usize,
        rows: usize,
    ) -> Vec<f32> {
        let point = |i: usize| {
            let (column, row) = ((i % columns) as f64, (i / columns) as f64);
            [left + (column + 0.5) * step, top - (row + 0.5) * step]
        };
        (0..columns * rows)
            .map(|i| self.0.distance(point(i)) as f32)
            .collect()
    }
}

/// All letters in one picture that holds distances.
#[wasm_bindgen]
pub struct LetterAtlas {
    atlas: Atlas,
    /// Pixels for one unit of length.
    detail: f64,
}

#[wasm_bindgen]
impl LetterAtlas {
    /// A capital letter gets `height` pixels.
    #[wasm_bindgen(constructor)]
    pub fn new(height: f64) -> Self {
        let detail = height.clamp(3.0, 60.0) / lettering::CAPITAL;
        Self {
            atlas: Atlas::new(detail),
            detail,
        }
    }

    #[wasm_bindgen(getter)]
    pub fn columns(&self) -> usize {
        self.atlas.columns
    }

    /// The whole picture, from 0 (far away) to 255 (on the path).
    pub fn pixels(&self) -> Vec<u8> {
        self.atlas.distances.clone()
    }

    /// Where a letter is in the picture: left, top, width and height in pixels.
    pub fn place(&self, character: &str) -> Vec<usize> {
        let [left, bottom, right, top] = self.placed(character).picture;
        let (columns, rows) = (self.atlas.columns as f64, self.atlas.rows as f64);
        [
            left * columns,
            top * rows,
            (right - left) * columns,
            (bottom - top) * rows,
        ]
        .map(|value| value.round() as usize)
        .to_vec()
    }

    /// What the same place would look like if the picture held the ink, from 0 to 1.
    pub fn ink(&self, character: &str, pen: f64) -> Vec<f32> {
        let [left, _, _, top] = self.placed(character).area;
        let size = self.place(character);
        PenLetter::new(character)
            .distances(left, top, 1.0 / self.detail, size[2], size[3])
            .into_iter()
            .map(|distance| lettering::ink(distance.into(), pen, self.detail) as f32)
            .collect()
    }

    /// The letter with `zoom` times as many pixels, read from the distances as a graphics card does.
    pub fn enlarged(&self, character: &str, pen: f64, zoom: usize) -> Vec<f32> {
        let [left, bottom, right, top] = self.placed(character).picture;
        let size = self.place(character);
        let (columns, rows) = (size[2] * zoom, size[3] * zoom);
        let scale = self.detail * zoom as f64;
        let ink = |i: usize| {
            let u = left + (right - left) * ((i % columns) as f64 + 0.5) / columns as f64;
            let v = top + (bottom - top) * ((i / columns) as f64 + 0.5) / rows as f64;
            lettering::ink(self.atlas.distance([u, v]), pen, scale) as f32
        };
        (0..columns * rows).map(ink).collect()
    }
}

impl LetterAtlas {
    fn placed(&self, character: &str) -> Placed {
        // A space has no place in the picture, so it shows the empty box.
        let shown = Some(first(character)).filter(|c| !c.is_whitespace());
        let text = shown.unwrap_or('\u{fffd}').to_string();
        let place = self.atlas.place(&text).next();
        place.expect("all other characters have a place")
    }
}
