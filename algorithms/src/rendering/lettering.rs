//! Text without a font file: letters as strokes of a pen.
//!
//! A letter is the path that the pen takes. A pixel gets ink if it is closer to the path than half of
//! the pen's width. So one drawing is enough for every size and for thin and bold letters, and all
//! ends and corners are round.
//!
//! The path has two kinds of points, as in TrueType fonts. The pen goes through the plain ones. A
//! control point only pulls the path toward itself, which makes a quadratic Bézier curve. Between two
//! control points in a row, there is a plain point exactly in the middle.
//!
//! The distance to the path is smooth, so a graphics card can read it from a small picture and mix the
//! values in between. That is what an [`Atlas`] is for: all letters in one texture.
//!
//! Green, *Improved Alpha-Tested Magnification for Vector Textures and Special Effects*, 2007.

mod letters;

use std::collections::HashMap;

/// Height of a capital letter. All lengths here have this unit, and the letters stand on 0.
pub const CAPITAL: f64 = 7.0;
/// Height of a line.
pub const LINE: f64 = 11.0;
/// The part of a line below the 0, with room for letters like g and for the pen.
pub const DESCENT: f64 = 2.5;
/// Space between the paths of two letters.
pub const GAP: f64 = 1.8;
/// Half of the width of a normal pen.
pub const PEN: f64 = 0.45;

/// Straight pieces for each curve.
const PIECES: usize = 8;

/// A letter as the path of a pen.
#[derive(Debug, Clone, PartialEq)]
pub struct Letter {
    /// From the first to the last point of the path, without space around it.
    pub width: f64,
    /// Each stroke is a row of points with straight lines in between.
    pub strokes: Vec<Vec<[f64; 2]>>,
}

/// The letter for a character. Those that nobody has drawn yet give an empty box.
#[must_use]
pub fn letter(character: char) -> Letter {
    let (width, drawing) = letters::drawing(character).unwrap_or(letters::MISSING);
    let strokes = drawing.split('|').map(stroke).collect();
    Letter { width, strokes }
}

/// The points of a stroke, as they are drawn. `true` stands for a control point.
#[must_use]
pub fn control_points(character: char) -> Vec<Vec<([f64; 2], bool)>> {
    let (_, drawing) = letters::drawing(character).unwrap_or(letters::MISSING);
    drawing.split('|').map(points).collect()
}

fn points(stroke: &str) -> Vec<([f64; 2], bool)> {
    let point = |word: &str| {
        let plain = word.trim_start_matches('~');
        let (x, y) = plain.split_once(',')?;
        Some(([x.parse().ok()?, y.parse().ok()?], plain != word))
    };
    stroke.split_whitespace().filter_map(point).collect()
}

fn stroke(drawing: &str) -> Vec<[f64; 2]> {
    let points = points(drawing);
    let mut path: Vec<[f64; 2]> = Vec::new();
    for (i, &(point, control)) in points.iter().enumerate() {
        if !control {
            path.push(point);
            continue;
        }
        let (Some(&start), Some(&(next, next_control))) = (path.last(), points.get(i + 1)) else {
            continue;
        };
        let end = if next_control {
            mix(point, next, 0.5)
        } else {
            next
        };
        // A plain point after the curve adds itself.
        let last = if next_control { PIECES } else { PIECES - 1 };
        path.extend((1..=last).map(|k| {
            let t = k as f64 / PIECES as f64;
            mix(mix(start, point, t), mix(point, end, t), t)
        }));
    }
    path
}

fn mix(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

impl Letter {
    /// Distance from a point to the path. A space has no path, so everything is far away.
    #[must_use]
    pub fn distance(&self, point: [f64; 2]) -> f64 {
        let pieces = self.strokes.iter().flat_map(|stroke| {
            let ends = stroke.iter().skip(1).chain(stroke.last());
            stroke.iter().zip(ends)
        });
        pieces
            .map(|(&a, &b)| {
                let (side, way) = (
                    [b[0] - a[0], b[1] - a[1]],
                    [point[0] - a[0], point[1] - a[1]],
                );
                let length = side[0] * side[0] + side[1] * side[1];
                let along = (way[0] * side[0] + way[1] * side[1]) / length.max(1e-12);
                let near = mix(a, b, along.clamp(0.0, 1.0));
                (point[0] - near[0]).hypot(point[1] - near[1])
            })
            .fold(f64::INFINITY, f64::min)
    }
}

/// How much of a pixel is covered with ink, from 0 to 1.
///
/// Within half a pixel of the border, the ink fades out. This hides the steps of the pixels. `scale`
/// is the number of pixels for one unit.
#[must_use]
pub fn ink(distance: f64, pen: f64, scale: f64) -> f64 {
    ((pen - distance) * scale + 0.5).clamp(0.0, 1.0)
}

/// Where each letter of a line starts, and its width.
pub fn line(text: &str) -> impl Iterator<Item = (char, f64, f64)> {
    let mut x = 0.0;
    text.chars().map(move |character| {
        let width = letters::drawing(character).unwrap_or(letters::MISSING).0;
        let start = x;
        x += width + GAP;
        (character, start, width)
    })
}

/// The width of a line.
#[must_use]
pub fn width(text: &str) -> f64 {
    line(text)
        .last()
        .map_or(0.0, |(_, start, width)| start + width)
}

/// Draws a line into a picture, row by row from the top, with a value from 0 to 1 for each pixel.
///
/// Returns the width of the picture and its pixels. `scale` is the number of pixels for one unit.
///
/// # Examples
///
/// ```
/// use algorithms::rendering::lettering::{PEN, draw};
///
/// let (width, ink) = draw("T", 1.0, PEN);
/// let rows: Vec<String> = ink
///     .chunks(width)
///     .map(|row| row.iter().map(|&ink| if ink > 0.5 { '#' } else { '.' }).collect())
///     .collect();
/// assert_eq!(rows[..4], [".......", ".#####.", "...#...", "...#..."]);
/// assert_eq!(rows[8..], ["...#...", ".......", "......."]);
/// ```
#[must_use]
pub fn draw(text: &str, scale: f64, pen: f64) -> (usize, Vec<f64>) {
    let margin = (pen * scale + 0.5).ceil();
    let columns = (width(text) * scale + 2.0 * margin).ceil() as usize;
    let rows = (LINE * scale).round() as usize;
    let mut picture = vec![0.0; columns * rows];
    for (character, start, width) in line(text) {
        let letter = letter(character);
        let first = (start * scale) as usize;
        let last = ((start + width) * scale + 2.0 * margin).ceil() as usize;
        for row in 0..rows {
            let y = LINE - DESCENT - (row as f64 + 0.5) / scale;
            for column in first..last.min(columns) {
                let x = (column as f64 + 0.5 - margin) / scale - start;
                let pixel = &mut picture[row * columns + column];
                *pixel = ink(letter.distance([x, y]), pen, scale).max(*pixel);
            }
        }
    }
    (columns, picture)
}

/// All letters in one picture, which holds distances instead of colors.
#[derive(Debug, Clone)]
pub struct Atlas {
    /// Width of the picture.
    pub columns: usize,
    /// Height of the picture.
    pub rows: usize,
    /// 255 is on the path. It gets less with the distance, down to 0 at [`Atlas::MARGIN`].
    pub distances: Vec<u8>,
    places: HashMap<char, [f64; 4]>,
}

/// A letter of a line as a rectangle, with its place in the picture of an [`Atlas`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// Left, bottom, right and top in the unit of the letters. The line starts at 0 and stands on 0.
    pub area: [f64; 4],
    /// The same sides in the picture, from 0 to 1. The first row of the picture is at 0.
    pub picture: [f64; 4],
}

impl Atlas {
    /// Space around each letter. The pen has to be thinner than this.
    pub const MARGIN: f64 = 1.5;
    /// Width of the picture in the unit of the letters.
    const WIDTH: f64 = 200.0;
    /// Top of the highest path.
    const HIGH: f64 = 8.0;
    /// Bottom of the lowest path.
    const LOW: f64 = -2.0;

    /// Draws all letters with `detail` pixels for one unit. 5 is enough even for headlines.
    #[must_use]
    pub fn new(detail: f64) -> Self {
        let columns = (Self::WIDTH * detail).ceil() as usize;
        let height = ((Self::HIGH - Self::LOW + 2.0 * Self::MARGIN) * detail).ceil() as usize;
        let mut places = HashMap::new();
        let mut distances = Vec::new();
        let mut left = columns;
        for character in letters::all() {
            let letter = letter(character);
            let width = ((letter.width + 2.0 * Self::MARGIN) * detail).ceil() as usize;
            if left + width > columns {
                left = 0;
                distances.resize(distances.len() + columns * height, 0);
            }
            let top = distances.len() / columns - height;
            for row in 0..height {
                for column in 0..width {
                    let x = (column as f64 + 0.5) / detail - Self::MARGIN;
                    let y = Self::HIGH + Self::MARGIN - (row as f64 + 0.5) / detail;
                    let near = 1.0 - letter.distance([x, y]) / Self::MARGIN;
                    distances[(top + row) * columns + left + column] = (near * 255.0).round() as u8;
                }
            }
            places.insert(
                character,
                [left, top + height, left + width, top].map(|v| v as f64),
            );
            left += width;
        }
        let rows = distances.len() / columns;
        for [left, bottom, right, top] in places.values_mut() {
            *left /= columns as f64;
            *right /= columns as f64;
            *bottom /= rows as f64;
            *top /= rows as f64;
        }
        Self {
            columns,
            rows,
            distances,
            places,
        }
    }

    /// The distance to the path at a place in the picture, given as in [`Placed::picture`].
    ///
    /// It mixes the four closest pixels, as a graphics card does.
    #[must_use]
    pub fn distance(&self, place: [f64; 2]) -> f64 {
        let along = |place: f64, count: usize| {
            let position = (place * count as f64 - 0.5).clamp(0.0, count as f64 - 1.0);
            let first = position as usize;
            (first, (first + 1).min(count - 1), position.fract())
        };
        let (left, right, x) = along(place[0], self.columns);
        let (top, bottom, y) = along(place[1], self.rows);
        let row = |row: usize| {
            let at = |column| f64::from(self.distances[row * self.columns + column]);
            at(left) + (at(right) - at(left)) * x
        };
        let near = row(top) + (row(bottom) - row(top)) * y;
        (1.0 - near / 255.0) * Self::MARGIN
    }

    /// The rectangles for a line of text. A space has none.
    pub fn place(&self, text: &str) -> impl Iterator<Item = Placed> {
        // The size of the whole picture in the unit of the letters.
        let detail = self.columns as f64 / Self::WIDTH;
        let whole = [self.columns, self.rows].map(|side| side as f64 / detail);
        line(text).filter_map(move |(character, start, _)| {
            if character.is_whitespace() {
                return None;
            }
            let place = self.places.get(&character);
            let picture = *place.or_else(|| self.places.get(&letters::BOX))?;
            let [left, top] = [start - Self::MARGIN, Self::HIGH + Self::MARGIN];
            let right = left + (picture[2] - picture[0]) * whole[0];
            let bottom = top - (picture[1] - picture[3]) * whole[1];
            Some(Placed {
                area: [left, bottom, right, top],
                picture,
            })
        })
    }
}
