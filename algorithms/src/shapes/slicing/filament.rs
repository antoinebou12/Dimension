//! The slicer of a filament printer (FDM): from the outline of each layer to the path of a nozzle.
//!
//! The nozzle lays down lines of molten plastic, so every layer turns into lines:
//!
//! 1. *Walls* follow the outline. Each one is the outline, moved inward by a few line widths.
//! 2. *Infill* is a loose pattern inside of the walls. Its lines are cut off at the border.
//! 3. *Overhangs* are the places that stick out too far over the layer below. *Supports* are thin
//!    walls below them that are broken off later.
//! 4. The lines are put in an *order* with short ways in between, and each one gets the amount of
//!    plastic that fills it.
//!
//! What is left out: solid top and bottom layers, narrower lines where two walls do not quite fit,
//! pulling the plastic back before a long way, cooling, and the time to speed up and slow down.

use super::regions::{self, Loop, Points, between, chains, distance, grow, spans_inside};
use super::{Mesh, SliceError, outlines};
use crate::fields::lines::contour;
use std::f64::consts::{PI, TAU};

/// Thickness of the plastic thread that goes into the printer, in millimeters.
pub const FILAMENT: f64 = 1.75;
/// Length of the lines in a cut through the gyroid, for each square of one period. This is the mean
/// over all heights, found by adding up the lines of 256 cuts.
const GYROID_LINES: f64 = 2.46;
/// Distance between the walls of the supports, in line widths.
const SUPPORT_SPACING: f64 = 3.0;

/// How the inside of a part is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    /// Parallel lines that turn by 90 degrees from layer to layer.
    Lines,
    /// Two directions in each layer, so there are thin walls from the bottom to the top.
    Grid,
    /// Three directions in each layer.
    Triangles,
    /// Curves that change from layer to layer and form one smooth surface in space, where
    /// sin x cos y + sin y cos z + sin z cos x = 0.
    Gyroid,
}

/// How to print a part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Thickness of a layer in millimeters.
    pub layer: f64,
    /// Width of a line of plastic in millimeters.
    pub width: f64,
    /// Lines next to each other along the outline.
    pub walls: usize,
    /// Pattern on the inside.
    pub pattern: Pattern,
    /// Share of the inside that is filled, from 0 to 1.
    pub density: f64,
    /// How far a wall may lean before it needs support, in degrees from upright.
    pub steepest: f64,
    /// Whether to print supports.
    pub supports: bool,
    /// Whether the nozzle always goes on with the nearest line, instead of the next one it finds.
    pub nearest: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            layer: 0.6,
            width: 0.8,
            walls: 2,
            pattern: Pattern::Grid,
            density: 0.15,
            steepest: 45.0,
            supports: true,
            nearest: true,
        }
    }
}

/// Everything that is printed in one layer, and what it was made from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layer {
    /// Height of the upper side in millimeters. That is where the nozzle moves.
    pub top: f64,
    /// Border of the part as it was cut. Loops of separate bodies can overlap.
    pub outline: Vec<Loop>,
    /// The same without overlaps.
    pub solid: Vec<Loop>,
    /// The middles of the wall lines, from the outside to the inside.
    pub walls: Vec<Vec<Loop>>,
    /// What the walls leave free.
    pub inner: Vec<Loop>,
    /// Lines on the inside.
    pub infill: Vec<Vec<[f64; 2]>>,
    /// How far this layer may reach without support. Empty for the first one, which has the plate.
    pub carried: Vec<Loop>,
    /// What is outside of that.
    pub overhangs: Vec<Loop>,
    /// Lines that carry an overhang further up.
    pub supports: Vec<[[f64; 2]; 2]>,
}

/// Computes all layers of a part that stands on z = 0.
///
/// # Errors
///
/// If a setting makes no sense, or if the surface has a hole.
///
/// # Examples
///
/// ```
/// use algorithms::shapes::slicing::filament::{Settings, program, slice};
/// use algorithms::shapes::slicing::parts::Part;
///
/// let settings = Settings::default();
/// let layers = slice(&Part::Arch.mesh(), &settings).unwrap();
/// let program = program(&layers, &settings);
/// assert_eq!(layers.len(), 50);
/// assert!(program.line(1).starts_with("G0 X"));
/// ```
pub fn slice(mesh: &Mesh, settings: &Settings) -> Result<Vec<Layer>, SliceError> {
    if !(settings.width > 0.0 && (0.0..=1.0).contains(&settings.density)) {
        return Err(SliceError::Settings(
            "a line needs a width, and the inside at most 100 %",
        ));
    }
    if !(0.0..90.0).contains(&settings.steepest) {
        return Err(SliceError::Settings("walls lean by less than 90 degrees"));
    }
    let reach = settings.layer * settings.steepest.to_radians().tan();
    let mut layers: Vec<Layer> = Vec::new();
    for (k, outline) in outlines(mesh, settings.layer)?.into_iter().enumerate() {
        let solid = regions::covered(&outline);
        let inward = |lines: f64| grow(&solid, -lines * settings.width);
        let walls = (0..settings.walls)
            .map(|i| inward(i as f64 + 0.5))
            .collect();
        let inner = inward(settings.walls as f64);
        let infill = infill(&inner, settings, k);
        let (mut carried, mut overhangs) = (Vec::new(), Vec::new());
        if let Some(below) = layers.last() {
            carried = grow(&below.solid, reach);
            overhangs = regions::minus(&solid, &carried);
        }
        layers.push(Layer {
            top: (k + 1) as f64 * settings.layer,
            outline,
            solid,
            walls,
            inner,
            infill,
            carried,
            overhangs,
            supports: Vec::new(),
        });
    }
    if settings.supports {
        add_supports(&mut layers, settings);
    }
    Ok(layers)
}

/// The pattern inside of an area, for layer number `k`.
#[must_use]
pub fn infill(area: &[Loop], settings: &Settings, k: usize) -> Vec<Vec<[f64; 2]>> {
    if area.is_empty() || settings.density < 0.01 {
        return Vec::new();
    }
    let angles: &[f64] = match settings.pattern {
        Pattern::Lines if k.is_multiple_of(2) => &[45.0],
        Pattern::Lines => &[-45.0],
        Pattern::Grid => &[45.0, -45.0],
        Pattern::Triangles => &[0.0, 60.0, 120.0],
        Pattern::Gyroid => return gyroid(area, settings, (k as f64 + 0.5) * settings.layer),
    };
    // With two directions, each one gets half of the lines.
    let spacing = settings.width / settings.density * angles.len() as f64;
    angles
        .iter()
        .flat_map(|&angle| hatch(area, angle, spacing))
        .filter(|[a, b]| distance(*a, *b) > 0.5 * settings.width)
        .map(Vec::from)
        .collect()
}

/// Parallel lines inside of an area. One of them always goes through the origin, so the lines of
/// all layers lie on top of each other.
fn hatch(area: &[Loop], degrees: f64, spacing: f64) -> Vec<[[f64; 2]; 2]> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let range = |direction: [f64; 2]| {
        let places = area
            .iter()
            .flatten()
            .map(|p| p[0] * direction[0] + p[1] * direction[1]);
        places.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], x| {
            [low.min(x), high.max(x)]
        })
    };
    let [first, last] = range([-sin, cos]).map(|x| x / spacing);
    let [from, to] = range([cos, sin]);
    let mut lines = Vec::new();
    for i in first.ceil() as i64..=last.floor() as i64 {
        let side = i as f64 * spacing;
        let at = |along: f64| [along * cos - side * sin, along * sin + side * cos];
        let (a, b) = (at(from - 1.0), at(to + 1.0));
        let spans = spans_inside(a, b, area);
        lines.extend(spans.iter().map(|span| span.map(|t| between(a, b, t))));
    }
    lines
}

/// The cut through a gyroid at height `z`: the lines where its formula changes its sign.
fn gyroid(area: &[Loop], settings: &Settings, z: f64) -> Vec<Vec<[f64; 2]>> {
    let period = GYROID_LINES * settings.width / settings.density;
    let cell = period / 16.0;
    let formula = |[x, y]: [f64; 2]| {
        let [x, y, z] = [x, y, z].map(|v| TAU * v / period);
        x.sin() * y.cos() + y.sin() * z.cos() + z.sin() * x.cos()
    };
    let corners = || area.iter().flatten();
    let low = [0, 1].map(|k| corners().map(|p| p[k]).fold(f64::INFINITY, f64::min) - cell);
    let high = [0, 1].map(|k| corners().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max) + cell);
    let size = [0, 1].map(|k| ((high[k] - low[k]) / cell).ceil() as usize + 1);
    let at = |x: f64, y: f64| [low[0] + x * cell, low[1] + y * cell];
    let values: Vec<f64> = (0..size[0] * size[1])
        .map(|i| formula(at((i % size[0]) as f64, (i / size[0]) as f64)))
        .collect();

    // Turn all pieces so that the formula is positive on their left. Then they follow each other.
    let mut points = Points::default();
    let pieces: Vec<[usize; 2]> = contour(&values, size[0], 0.0)
        .into_iter()
        .map(|[x0, y0, x1, y1]| {
            let (a, b) = (at(x0, y0), at(x1, y1));
            let left = [
                0.5 * (a[0] + b[0] - b[1] + a[1]),
                0.5 * (a[1] + b[1] + b[0] - a[0]),
            ];
            let ends = [points.number(a), points.number(b)];
            if formula(left) > 0.0 {
                ends
            } else {
                [ends[1], ends[0]]
            }
        })
        .filter(|[a, b]| a != b)
        .collect();
    let mut lines = Vec::new();
    for chain in chains(&pieces) {
        let last = chain.lines[chain.lines.len() - 1];
        let numbers = chain
            .lines
            .iter()
            .map(|&i| pieces[i][0])
            .chain([pieces[last][1]]);
        let line: Vec<_> = numbers.map(|i| points.list[i]).collect();
        lines.extend(clip(&line, area));
    }
    lines.retain(|line| length(line) > settings.width);
    lines
}

/// The parts of a bent line that lie inside of an area.
fn clip(line: &[[f64; 2]], area: &[Loop]) -> Vec<Vec<[f64; 2]>> {
    let mut parts: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut goes_on = false;
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let spans = spans_inside(a, b, area);
        for &[from, to] in &spans {
            if !(goes_on && from == 0.0) {
                parts.push(vec![between(a, b, from)]);
            }
            parts
                .last_mut()
                .into_iter()
                .for_each(|part| part.push(between(a, b, to)));
            goes_on = to == 1.0;
        }
        goes_on &= !spans.is_empty();
    }
    parts
}

fn length(line: &[[f64; 2]]) -> f64 {
    line.windows(2).map(|pair| distance(pair[0], pair[1])).sum()
}

/// Puts thin walls below the overhangs.
///
/// The walls stand on fixed lines along y. From the top layer down, a line needs support where it
/// has an overhang, or where support is needed one layer further up. It ends where the part itself
/// is in the way, or on the plate. On a line, all of this is only about intervals.
fn add_supports(layers: &mut [Layer], settings: &Settings) {
    let spacing = SUPPORT_SPACING * settings.width;
    let corners = || layers.iter().flat_map(|layer| layer.solid.iter().flatten());
    let far = corners()
        .flatten()
        .fold(0.0, |far: f64, x| far.max(x.abs()))
        + 1.0;
    let count = (far / spacing) as i64;
    let line = |i: i64| [[i as f64 * spacing, -far], [i as f64 * spacing, far]];

    let mut needed: Vec<Vec<[f64; 2]>> = vec![Vec::new(); (2 * count + 1) as usize];
    for k in (1..layers.len()).rev() {
        // Leave a gap next to the part, so that the support comes off.
        let part = grow(&layers[k - 1].solid, settings.width);
        for (i, spans) in (-count..=count).zip(&mut needed) {
            let [a, b] = line(i);
            spans.extend(spans_inside(a, b, &layers[k].overhangs));
            *spans = without(&merged(spans), &spans_inside(a, b, &part));
            spans.retain(|[from, to]| (to - from) * 2.0 * far > settings.width);
            let walls = spans.iter().map(|span| span.map(|t| between(a, b, t)));
            layers[k - 1].supports.extend(walls);
        }
    }
}

/// Intervals that overlap become one.
fn merged(spans: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut sorted = spans.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(sorted.len());
    for span in sorted {
        match out.last_mut() {
            Some(last) if span[0] <= last[1] => last[1] = last[1].max(span[1]),
            _ => out.push(span),
        }
    }
    out
}

/// What is left of intervals without some others. Both lists are in order.
fn without(spans: &[[f64; 2]], others: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for &[mut from, to] in spans {
        for &[start, end] in others {
            if end > from && start < to {
                out.push([from, start]);
                from = end;
            }
        }
        out.push([from, to]);
    }
    out.retain(|[from, to]| from < to);
    out
}

/// What the nozzle does on its way to the next place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It moves without plastic.
    Travel,
    /// It prints a line of a support.
    Support,
    /// It prints a wall.
    Wall,
    /// It prints a line on the inside.
    Infill,
}

impl Kind {
    /// Typical speed in millimeters per second. Walls are slower, because you see them.
    #[must_use]
    pub fn speed(self) -> f64 {
        match self {
            Self::Travel => 150.0,
            Self::Wall => 40.0,
            Self::Support | Self::Infill => 60.0,
        }
    }
}

/// A straight way of the nozzle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    /// Where it ends.
    pub to: [f64; 3],
    /// What it is for.
    pub kind: Kind,
    /// Millimeters of filament that go in on the way.
    pub filament: f64,
    /// How long it takes at a constant speed.
    pub seconds: f64,
}

/// Everything that the printer does, in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    /// All ways of the nozzle. The first one starts at the origin.
    pub moves: Vec<Move>,
    /// Number of the first move of each layer. It lifts the nozzle.
    pub starts: Vec<usize>,
}

/// Millimeters of filament for a line. Its volume is the same before and after the nozzle: a thin
/// round thread goes in, and a flat line comes out.
#[must_use]
pub fn filament_for(length: f64, settings: &Settings) -> f64 {
    let thread = 0.25 * PI * FILAMENT * FILAMENT;
    length * settings.width * settings.layer / thread
}

/// Puts the lines of all layers in order and turns them into moves.
#[must_use]
pub fn program(layers: &[Layer], settings: &Settings) -> Program {
    let mut out = Program::default();
    let mut at = [0.0, 0.0];
    for layer in layers {
        out.starts.push(out.moves.len());
        out.add([at[0], at[1], layer.top], Kind::Travel, settings);
        let closed = |points: &Loop| {
            let mut line = points.clone();
            line.extend(points.first());
            line
        };
        let groups = [
            (
                Kind::Support,
                layer.supports.iter().map(|line| line.to_vec()).collect(),
            ),
            (
                Kind::Wall,
                layer.walls.iter().flatten().map(closed).collect(),
            ),
            (Kind::Infill, layer.infill.clone()),
        ];
        for (kind, lines) in groups {
            for line in in_order(lines, at, settings.nearest) {
                if distance(at, line[0]) > 1e-6 {
                    out.add([line[0][0], line[0][1], layer.top], Kind::Travel, settings);
                }
                for &[x, y] in &line[1..] {
                    out.add([x, y, layer.top], kind, settings);
                }
                at = line[line.len() - 1];
            }
        }
    }
    out
}

/// Always goes on with the line that starts nearest to the end of the last one.
///
/// This is simple and good, but not the best order. That would be the problem of the traveling
/// salesman.
fn in_order(mut lines: Vec<Vec<[f64; 2]>>, mut at: [f64; 2], nearest: bool) -> Vec<Vec<[f64; 2]>> {
    lines.retain(|line| line.len() >= 2);
    if !nearest {
        return lines;
    }
    let mut out = Vec::with_capacity(lines.len());
    loop {
        let starts = lines.iter().enumerate().flat_map(|(i, line)| {
            let last = line.len() - 1;
            // A loop can start at each corner, and an open line at both of its ends.
            let loops = line[0] == line[last];
            let corners = (0..=last).filter(move |&k| loops || k == 0 || k == last);
            corners.map(move |k| (distance(at, line[k]), i, k))
        });
        let Some((_, i, k)) = starts.min_by(|a, b| a.0.total_cmp(&b.0)) else {
            return out;
        };
        let mut line = lines.swap_remove(i);
        if line[0] == line[line.len() - 1] {
            line.pop();
            let corners = line.len();
            line.rotate_left(k % corners);
            line.push(line[0]);
        } else if k > 0 {
            line.reverse();
        }
        at = line[line.len() - 1];
        out.push(line);
    }
}

impl Program {
    fn add(&mut self, to: [f64; 3], kind: Kind, settings: &Settings) {
        let from = self.place(self.moves.len());
        let way = (0..3)
            .map(|k| (to[k] - from[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        let prints = kind != Kind::Travel;
        self.moves.push(Move {
            to,
            kind,
            filament: if prints {
                filament_for(way, settings)
            } else {
                0.0
            },
            seconds: way / kind.speed(),
        });
    }

    /// Where move number `i` starts.
    #[must_use]
    pub fn place(&self, i: usize) -> [f64; 3] {
        i.checked_sub(1)
            .map_or([0.0; 3], |before| self.moves[before].to)
    }

    /// Length of all moves of a kind in millimeters.
    #[must_use]
    pub fn length(&self, kind: Kind) -> f64 {
        let ways = self.moves.iter().filter(|m| m.kind == kind);
        ways.map(|m| m.seconds * kind.speed()).sum()
    }

    /// Move number `i` as a line of G-code, the language of most printers.
    ///
    /// `G0` moves, and `G1` moves and prints. X, Y and Z are the place, E is the filament for this
    /// line in millimeters, and F a new speed in millimeters per minute.
    ///
    /// # Panics
    ///
    /// If there is no such move.
    #[must_use]
    pub fn line(&self, i: usize) -> String {
        let Move {
            to, kind, filament, ..
        } = self.moves[i];
        let mut text = if kind == Kind::Travel {
            if to[2] != self.place(i)[2] {
                return format!("G0 Z{:.2} F{:.0}", to[2], 60.0 * kind.speed());
            }
            format!("G0 X{:.2} Y{:.2}", to[0], to[1])
        } else {
            format!("G1 X{:.2} Y{:.2} E{filament:.4}", to[0], to[1])
        };
        let before = i.checked_sub(1).map(|before| self.moves[before].kind);
        if before != Some(kind) {
            text += &format!(" F{:.0}", 60.0 * kind.speed());
        }
        text
    }
}
