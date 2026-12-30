//! The slicer of a resin printer (MSLA): from the outline of each layer to a picture of light.
//!
//! The part hangs upside down from a plate, in a shallow vat of liquid resin. The floor of the vat
//! is a clear film with a screen below. The screen shows a picture of the layer, and the resin
//! gets hard where light comes through. Then the plate moves up, which pulls the new layer off the
//! film, and fresh resin flows in.
//!
//! There is no path to plan. The work is to make the pictures, and to find the places where the
//! print would fail:
//!
//! 1. [`light`] fills the outline with pixels, row by row. Pixels at the border get a gray.
//! 2. An *island* is a piece of a layer with nothing below. It would stay on the film.
//! 3. A *sealed* space holds resin that cannot flow away. When the plate moves up, it sucks like
//!    a rubber cup.
//!
//! [`inspect`] finds both by looking for connected pixels. "Below" always means the layer before,
//! which is nearer to the plate.
//!
//! What is left out: large overhangs that are no islands but still bend, how deep the light goes
//! into the resin, and how much the resin shrinks.

use super::regions::{Loop, between, crossings, distance};
use super::{Mesh, SliceError, outlines};
use crate::graphs::spanning_tree::Groups;
use std::collections::BTreeMap;

/// From this brightness on, the resin gets hard.
pub const HARD: u8 = 128;
/// Rows of samples in a pixel when the edges are smoothed.
const FINE: usize = 4;
/// Most pixels of a picture.
const MOST_PIXELS: usize = 1 << 20;

/// Which places are inside if loops lie within each other or overlap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Inside starts at each odd crossing and ends at each even one, whatever the direction is.
    EvenOdd,
    /// Inside is where the loops go around at least once, with the direction counted.
    Winding,
}

/// How to print a part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Thickness of a layer in millimeters.
    pub layer: f64,
    /// Width of a pixel in millimeters.
    pub pixel: f64,
    /// Whether pixels at the border get a gray.
    pub smooth: bool,
    /// What counts as inside.
    pub rule: Rule,
    /// Whether to put a thin column below each island.
    pub supports: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            layer: 1.0,
            pixel: 0.5,
            smooth: true,
            rule: Rule::Winding,
            supports: false,
        }
    }
}

/// Where the pixels are. Row 0 has the smallest y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// The corner with the smallest x and y.
    pub low: [f64; 2],
    /// Width of a pixel in millimeters.
    pub pixel: f64,
    /// Pixels in a row.
    pub width: usize,
    /// Number of rows.
    pub height: usize,
}

impl Screen {
    /// A screen with some dark pixels around the part.
    ///
    /// # Errors
    ///
    /// If the pixels have no size or are too many.
    pub fn around(mesh: &Mesh, pixel: f64) -> Result<Self, SliceError> {
        let [low, high] = mesh.bounds();
        let size = [0, 1].map(|k| ((high[k] - low[k]) / pixel).ceil() + 4.0);
        if !(pixel > 0.0 && size[0] * size[1] <= MOST_PIXELS as f64) {
            return Err(SliceError::Settings("pixels of this size do not work"));
        }
        let middle = [0, 1].map(|k| 0.5 * (low[k] + high[k]));
        Ok(Self {
            low: [0, 1].map(|k| middle[k] - 0.5 * size[k] * pixel),
            pixel,
            width: size[0] as usize,
            height: size[1] as usize,
        })
    }

    /// The middle of a pixel in millimeters.
    #[must_use]
    pub fn middle(&self, i: usize) -> [f64; 2] {
        let [column, row] = [i % self.width, i / self.width];
        [
            self.low[0] + (column as f64 + 0.5) * self.pixel,
            self.low[1] + (row as f64 + 0.5) * self.pixel,
        ]
    }

    /// The pixel at a place.
    #[must_use]
    pub fn at(&self, place: [f64; 2]) -> Option<usize> {
        let [column, row] = [0, 1].map(|k| ((place[k] - self.low[k]) / self.pixel).floor());
        let inside = column >= 0.0 && row >= 0.0;
        let (column, row) = (column as usize, row as usize);
        (inside && column < self.width && row < self.height).then(|| row * self.width + column)
    }

    /// Area of a pixel in square millimeters.
    #[must_use]
    pub fn pixel_area(&self) -> f64 {
        self.pixel * self.pixel
    }
}

/// The parts of a row at height `y` that are inside, as pairs of x.
///
/// The loops cross the row at some places. Between them, nothing changes, so it is enough to know
/// which gaps are inside.
#[must_use]
pub fn row(loops: &[Loop], y: f64, rule: Rule) -> Vec<[f64; 2]> {
    let found = crossings([0.0, y], [1.0, 0.0], loops);
    let gaps = found.windows(2).enumerate();
    gaps.filter(|(i, gap)| match rule {
        Rule::EvenOdd => i.is_multiple_of(2),
        Rule::Winding => gap[0].winding > 0,
    })
    .map(|(_, gap)| [gap[0].at, gap[1].at])
    .collect()
}

/// The picture of a layer, row by row: 0 is dark and 255 is bright.
///
/// Without smoothing, a pixel is bright if its middle is inside. With it, the brightness says how
/// much of the pixel is inside. For that, each pixel gets four thin rows, and in each of them the
/// covered length counts exactly.
#[must_use]
pub fn light(loops: &[Loop], screen: &Screen, rule: Rule, smooth: bool) -> Vec<u8> {
    let mut picture = Vec::with_capacity(screen.width * screen.height);
    let fine = if smooth { FINE } else { 1 };
    for j in 0..screen.height {
        let mut covered = vec![0.0; screen.width];
        for k in 0..fine {
            let share = (k as f64 + 0.5) / fine as f64;
            let y = screen.low[1] + (j as f64 + share) * screen.pixel;
            for span in row(loops, y, rule) {
                let span = span.map(|x| (x - screen.low[0]) / screen.pixel);
                cover(&mut covered, span, smooth);
            }
        }
        let gray = |c: f64| (255.0 * c / fine as f64).round() as u8;
        picture.extend(covered.into_iter().map(gray));
    }
    picture
}

/// Adds a span to a row of pixels: the length that it covers, or 1 if it covers the middle.
fn cover(row: &mut [f64], [from, to]: [f64; 2], smooth: bool) {
    let last = (to.ceil().max(0.0) as usize).min(row.len());
    for (x, pixel) in row
        .iter_mut()
        .enumerate()
        .take(last)
        .skip(from.max(0.0) as usize)
    {
        let x = x as f64;
        *pixel += if smooth {
            (to.min(x + 1.0) - from.max(x)).max(0.0)
        } else {
            f64::from(u8::from((from..to).contains(&(x + 0.5))))
        };
    }
}

/// What is at a pixel of a layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    /// Liquid resin that can flow away.
    Open,
    /// Liquid resin with no way out, except through the film.
    Sealed,
    /// Hard resin that hangs from the plate.
    Attached,
    /// Hard resin that hangs from nothing.
    Loose,
}

/// What [`inspect`] finds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// What is at each pixel of each layer, at the time when that layer is printed.
    pub cells: Vec<Vec<Cell>>,
    /// Pieces with nothing below: the number of their layer, and their pixels.
    pub islands: Vec<(usize, Vec<usize>)>,
    /// Pixels in all layers with resin that is still locked in at the end.
    pub locked: usize,
}

/// Looks for islands and sealed spaces in the pictures of all layers, from the plate on.
///
/// In each layer, pixels of the same kind that touch along a side form a piece. Pieces of the same
/// kind that lie on each other are in one group. The open vat is a group too, with all liquid
/// pieces at the border of the screen, and so is the plate, with the hard pieces of the first
/// layer. A new layer only joins groups and never separates them, so [`Groups`] is all it takes.
///
/// # Panics
///
/// If the pictures do not all have the same size, or if a row is not complete.
#[must_use]
pub fn inspect(hard: &[Vec<bool>], width: usize) -> Report {
    const VAT: usize = 0;
    const PLATE: usize = 1;
    let mut count = 2;
    let names: Vec<_> = hard
        .iter()
        .map(|picture| pieces(picture, width, &mut count))
        .collect();
    let mut groups = Groups::new(count);
    let mut stands = vec![false; count];
    let mut out = Report::default();
    for (k, (picture, here)) in hard.iter().zip(&names).enumerate() {
        let last_row = picture.len() - width;
        for (i, &name) in here.iter().enumerate() {
            let border = i < width || i >= last_row || i % width == 0 || i % width + 1 == width;
            if border && !picture[i] {
                groups.join(name, VAT);
            }
            let below = match k.checked_sub(1) {
                Some(b) if hard[b][i] == picture[i] => names[b][i],
                None if picture[i] => PLATE,
                _ => continue,
            };
            groups.join(name, below);
            stands[name] = true;
        }
        let (vat, plate) = (groups.find(VAT), groups.find(PLATE));
        let cells = here.iter().zip(picture).map(|(&name, &hard)| {
            let group = groups.find(name);
            match hard {
                true if group == plate => Cell::Attached,
                true => Cell::Loose,
                false if group == vat => Cell::Open,
                false => Cell::Sealed,
            }
        });
        out.cells.push(cells.collect());
        let mut islands: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, &name) in here.iter().enumerate() {
            if picture[i] && !stands[name] {
                islands.entry(name).or_default().push(i);
            }
        }
        out.islands.extend(islands.into_values().map(|i| (k, i)));
    }
    let liquid = |k: usize| (0..hard[k].len()).filter(move |&i| !hard[k][i]);
    // The resin below the last layer is open.
    if let Some(last) = hard.len().checked_sub(1) {
        liquid(last).for_each(|i| _ = groups.join(names[last][i], VAT));
    }
    let vat = groups.find(VAT);
    out.locked = (0..hard.len())
        .flat_map(|k| liquid(k).map(move |i| (k, i)))
        .filter(|&(k, i)| groups.find(names[k][i]) != vat)
        .count();
    out
}

/// Gives a number to each piece of connected pixels, starting with `count`.
fn pieces(picture: &[bool], width: usize, count: &mut usize) -> Vec<usize> {
    assert!(picture.len().is_multiple_of(width), "a row is not complete");
    let mut names = vec![0; picture.len()];
    let mut waiting = Vec::new();
    for first in 0..picture.len() {
        if names[first] != 0 {
            continue;
        }
        names[first] = *count;
        waiting.push(first);
        while let Some(i) = waiting.pop() {
            let near = [
                (i % width > 0).then(|| i - 1),
                (i % width + 1 < width).then_some(i + 1),
                i.checked_sub(width),
                (i + width < picture.len()).then_some(i + width),
            ];
            for j in near.into_iter().flatten() {
                if names[j] == 0 && picture[j] == picture[i] {
                    names[j] = *count;
                    waiting.push(j);
                }
            }
        }
        *count += 1;
    }
    names
}

/// A thin column that holds an island.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Support {
    /// Its middle in millimeters.
    pub place: [f64; 2],
    /// Its first layer, on the plate or on the part.
    pub from: usize,
    /// The layer of the island.
    pub to: usize,
}

impl Support {
    /// Radius of the column in millimeters.
    pub const RADIUS: f64 = 1.0;
}

/// One layer of a part.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// Border of the part as it was cut. Loops of separate bodies can overlap.
    pub outline: Vec<Loop>,
    /// The picture for the screen.
    pub light: Vec<u8>,
    /// What is at each pixel.
    pub cells: Vec<Cell>,
}

impl Layer {
    /// How many pixels are of a kind.
    #[must_use]
    pub fn count(&self, kind: Cell) -> usize {
        self.cells.iter().filter(|&&cell| cell == kind).count()
    }

    /// What is on the inner side of a loop, next to the middle of its longest side.
    #[must_use]
    pub fn beside(&self, points: &[[f64; 2]], screen: &Screen) -> Cell {
        let next = points.iter().cycle().skip(1);
        let sides = points.iter().zip(next);
        let long = |(a, b): &(&[f64; 2], &[f64; 2])| distance(**a, **b);
        let Some((&a, &b)) = sides.max_by(|s, t| long(s).total_cmp(&long(t))) else {
            return Cell::Open;
        };
        let share = 0.75 * screen.pixel / distance(a, b);
        let [x, y] = between(a, b, 0.5);
        let place = [x - share * (b[1] - a[1]), y + share * (b[0] - a[0])];
        screen.at(place).map_or(Cell::Open, |i| self.cells[i])
    }

    /// Area that the film holds when the plate moves up, in pixels: the hard resin, which sticks
    /// to it, and the sealed resin, which sucks on it. The pull grows with this area.
    #[must_use]
    pub fn held(&self) -> usize {
        self.cells.len() - self.count(Cell::Open)
    }
}

/// All layers of a part, with everything that could go wrong.
#[derive(Debug, Clone, PartialEq)]
pub struct Stack {
    /// Where the pixels are.
    pub screen: Screen,
    /// The layers, from the plate on.
    pub layers: Vec<Layer>,
    /// Number of the layer and pixels of each island.
    pub islands: Vec<(usize, Vec<usize>)>,
    /// Columns that were added.
    pub supports: Vec<Support>,
    /// Volume of the resin that stays inside of the finished part, in cubic millimeters.
    pub locked: f64,
}

/// Computes the pictures of all layers of a part that stands on z = 0, and inspects them.
///
/// # Errors
///
/// If a setting makes no sense, or if the surface has a hole.
///
/// # Examples
///
/// ```
/// use algorithms::shapes::slicing::parts::Part;
/// use algorithms::shapes::slicing::resin::{Settings, slice};
///
/// // The block in the middle of the arch starts in the air.
/// let settings = Settings::default();
/// let arch = slice(&Part::Arch.mesh(), &settings).unwrap();
/// assert_eq!(arch.islands.len(), 1);
/// // A column from the plate holds it.
/// let held = Settings { supports: true, ..settings };
/// assert!(slice(&Part::Arch.mesh(), &held).unwrap().islands.is_empty());
/// ```
pub fn slice(mesh: &Mesh, settings: &Settings) -> Result<Stack, SliceError> {
    let screen = Screen::around(mesh, settings.pixel)?;
    let outlines = outlines(mesh, settings.layer)?;
    let mut pictures: Vec<Vec<u8>> = outlines
        .iter()
        .map(|loops| light(loops, &screen, settings.rule, settings.smooth))
        .collect();
    let look = |pictures: &[Vec<u8>]| {
        let hard = |picture: &Vec<u8>| picture.iter().map(|&p| p >= HARD).collect();
        inspect(&pictures.iter().map(hard).collect::<Vec<_>>(), screen.width)
    };
    let mut report = look(&pictures);
    let mut supports = Vec::new();
    if settings.supports {
        for (layer, pixels) in &report.islands {
            supports.push(add_support(&mut pictures, &screen, *layer, pixels));
        }
        report = look(&pictures);
    }
    let layers = outlines.into_iter().zip(pictures).zip(report.cells);
    Ok(Stack {
        screen,
        layers: layers
            .map(|((outline, light), cells)| Layer {
                outline,
                light,
                cells,
            })
            .collect(),
        islands: report.islands,
        supports,
        locked: report.locked as f64 * screen.pixel_area() * settings.layer,
    })
}

/// Draws a column into the pictures, from an island down to the part or to the plate.
fn add_support(
    pictures: &mut [Vec<u8>],
    screen: &Screen,
    layer: usize,
    pixels: &[usize],
) -> Support {
    // The middle of a ring is not on the ring, so take the pixel that is nearest to it.
    let share = 1.0 / pixels.len() as f64;
    let middle = pixels.iter().map(|&i| screen.middle(i));
    let middle = middle.fold([0.0; 2], |sum, p| {
        [sum[0] + share * p[0], sum[1] + share * p[1]]
    });
    let away = |i: usize, p: [f64; 2]| distance(screen.middle(i), p);
    let nearest = pixels
        .iter()
        .copied()
        .min_by(|&a, &b| away(a, middle).total_cmp(&away(b, middle)));
    let foot = nearest.unwrap_or(0);
    let place = screen.middle(foot);
    let free = pictures[..layer]
        .iter()
        .rev()
        .take_while(|p| p[foot] < HARD);
    let from = layer - free.count();
    // The layer before the first one is hard here, so the column stands on the part.
    let radius = Support::RADIUS.max(0.6 * screen.pixel);
    for picture in &mut pictures[from..layer] {
        for (i, pixel) in picture.iter_mut().enumerate() {
            if away(i, place) <= radius {
                *pixel = 255;
            }
        }
    }
    Support {
        place,
        from,
        to: layer,
    }
}

/// How long the steps of a layer take, in seconds. These are common values for small printers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timing {
    /// Light for a layer.
    pub light: f64,
    /// Light for one of the first layers, which have to hold on to the plate.
    pub first_light: f64,
    /// Number of the first layers.
    pub first: usize,
    /// Up, down, and a short wait until the resin is calm.
    pub moving: f64,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            light: 2.5,
            first_light: 30.0,
            first: 4,
            moving: 6.0,
        }
    }
}

impl Timing {
    /// Seconds for one layer. What the layer looks like does not matter.
    #[must_use]
    pub fn of_layer(&self, layer: usize) -> f64 {
        let light = if layer < self.first {
            self.first_light
        } else {
            self.light
        };
        light + self.moving
    }

    /// Seconds for a part with this many layers.
    #[must_use]
    pub fn of_part(&self, layers: usize) -> f64 {
        (0..layers).map(|k| self.of_layer(k)).sum()
    }
}
