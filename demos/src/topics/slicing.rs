//! Bindings of `algorithms::shapes::slicing::filament` for the page about the slicer of a
//! filament printer, and what the pages of both slicers share.

use algorithms::shapes::slicing::filament::{
    Kind, Layer, Move, Pattern, Program, Settings, program, slice,
};
use algorithms::shapes::slicing::parts::Part;
use algorithms::shapes::slicing::regions::{area, crossings, winding};
use algorithms::shapes::slicing::{Mesh, cut, join};
use wasm_bindgen::prelude::*;

/// The mesh of a part.
pub(super) fn part_named(name: &str) -> Result<Mesh, String> {
    let part = Part::from_name(name).ok_or_else(|| format!("there is no part {name}"))?;
    Ok(part.mesh())
}

/// Three corners for each triangle, as x, y and z.
pub(super) fn corners(mesh: &Mesh) -> Vec<f32> {
    let points = mesh.triangles.iter().flatten().map(|&i| mesh.points[i]);
    points.flatten().map(|x| x as f32).collect()
}

/// Lines in one list: for each a tag, the number of its points, and then x and y of each point.
pub(super) fn pack<'a>(lines: impl Iterator<Item = (usize, &'a [[f64; 2]])>) -> Vec<f64> {
    let mut out = Vec::new();
    for (tag, points) in lines {
        out.extend([tag as f64, points.len() as f64]);
        out.extend(points.iter().flatten());
    }
    out
}

/// A part with all of its layers, and the way of the nozzle.
#[wasm_bindgen]
pub struct FilamentSlicer {
    mesh: Mesh,
    settings: Settings,
    layers: Vec<Layer>,
    /// The moves in the order of the nearest line, and in the order in which lines are found.
    programs: [Program; 2],
}

impl FilamentSlicer {
    fn layer(&self, number: usize) -> Result<&Layer, String> {
        let layer = self.layers.get(number);
        layer.ok_or_else(|| "there is no such layer".to_owned())
    }

    fn program(&self, nearest: bool) -> &Program {
        &self.programs[usize::from(!nearest)]
    }
}

#[wasm_bindgen]
impl FilamentSlicer {
    /// `tilt` and `steepest` are in degrees, `pattern` is `lines`, `grid`, `triangles` or `gyroid`.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        part: &str,
        tilt: f64,
        walls: usize,
        pattern: &str,
        density: f64,
        steepest: f64,
        supports: bool,
    ) -> Result<Self, String> {
        let pattern = match pattern {
            "lines" => Pattern::Lines,
            "grid" => Pattern::Grid,
            "triangles" => Pattern::Triangles,
            "gyroid" => Pattern::Gyroid,
            _ => return Err(format!("there is no pattern {pattern}")),
        };
        let mesh = part_named(part)?.tilted(tilt);
        let settings = Settings {
            walls: walls.min(8),
            pattern,
            density: density.min(0.8),
            steepest,
            supports,
            ..Settings::default()
        };
        let layers = slice(&mesh, &settings).map_err(|e| e.to_string())?;
        let programs = [true, false].map(|nearest| {
            let settings = Settings {
                nearest,
                ..settings
            };
            program(&layers, &settings)
        });
        Ok(Self {
            mesh,
            settings,
            layers,
            programs,
        })
    }

    /// Number of layers.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.layers.len()
    }

    /// Thickness of a layer in millimeters.
    #[wasm_bindgen(getter)]
    pub fn thickness(&self) -> f64 {
        self.settings.layer
    }

    /// Width of a line of plastic in millimeters.
    #[wasm_bindgen(getter, js_name = lineWidth)]
    pub fn line_width(&self) -> f64 {
        self.settings.width
    }

    /// Height at which a layer is cut.
    pub fn height(&self, layer: usize) -> f64 {
        (layer as f64 + 0.5) * self.settings.layer
    }

    /// Three corners for each triangle, as x, y and z.
    pub fn triangles(&self) -> Vec<f32> {
        corners(&self.mesh)
    }

    /// The cuts of a layer in the order of their loops: number of the triangle, number of the
    /// loop, 1 if it is closed, and x and y of both ends. The triangle `missing` is left out.
    pub fn cuts(&self, layer: usize, missing: Option<usize>) -> Vec<f64> {
        let mut cuts = cut(&self.mesh, self.height(layer));
        cuts.retain(|cut| Some(cut.triangle) != missing);
        let mut out = Vec::with_capacity(7 * cuts.len());
        for (number, chain) in join(&cuts).into_iter().enumerate() {
            let closed = f64::from(u8::from(chain.closed));
            for i in chain.lines {
                out.extend([cuts[i].triangle as f64, number as f64, closed]);
                out.extend(cuts[i].ends.iter().flatten());
            }
        }
        out
    }

    /// Lines of a layer. Each one is a tag, the number of its points, and then x and y of each.
    ///
    /// `what` is `outline`, `solid`, `walls` (the tag counts from outside), `inner`, `infill`,
    /// `carried`, `overhangs` or `supports`.
    pub fn lines(&self, layer: usize, what: &str) -> Result<Vec<f64>, String> {
        let layer = self.layer(layer)?;
        let loops = match what {
            "outline" => &layer.outline,
            "solid" => &layer.solid,
            "inner" => &layer.inner,
            "infill" => &layer.infill,
            "carried" => &layer.carried,
            "overhangs" => &layer.overhangs,
            "walls" => {
                let rings = layer.walls.iter().enumerate();
                let loops = rings.flat_map(|(i, ring)| ring.iter().map(move |l| (i, &l[..])));
                return Ok(pack(loops));
            }
            "supports" => return Ok(pack(layer.supports.iter().map(|l| (0, &l[..])))),
            _ => return Err(format!("there are no lines {what}")),
        };
        Ok(pack(loops.iter().map(|points| (0, &points[..]))))
    }

    /// Area of the part in a layer and of its overhangs, in square millimeters.
    pub fn areas(&self, layer: usize) -> Result<Vec<f64>, String> {
        let layer = self.layer(layer)?;
        Ok(vec![area(&layer.solid), area(&layer.overhangs)])
    }

    /// How many times the outline goes around a place.
    pub fn winding(&self, layer: usize, x: f64, y: f64) -> Result<i32, String> {
        Ok(winding(&self.layer(layer)?.outline, [x, y]))
    }

    /// Where a view from a place to the right meets the outline. For each meeting, x, and 1 if the
    /// side goes up or −1 if it goes down.
    pub fn view(&self, layer: usize, x: f64, y: f64) -> Result<Vec<f64>, String> {
        let mut before = 0;
        let mut out = Vec::new();
        for crossing in crossings([x, y], [1.0, 0.0], &self.layer(layer)?.outline) {
            if crossing.at > 0.0 {
                out.extend([x + crossing.at, f64::from(before - crossing.winding)]);
            }
            before = crossing.winding;
        }
        Ok(out)
    }

    /// All moves of the nozzle: x, y, z, kind, filament in millimeters and seconds. The kind is
    /// 0 for travel, 1 for supports, 2 for walls and 3 for infill. The nozzle goes on with the
    /// nearest line, or else with the next one that was found.
    pub fn moves(&self, nearest: bool) -> Vec<f64> {
        let numbers = |m: &Move| {
            let kind = match m.kind {
                Kind::Travel => 0.0,
                Kind::Support => 1.0,
                Kind::Wall => 2.0,
                Kind::Infill => 3.0,
            };
            [m.to[0], m.to[1], m.to[2], kind, m.filament, m.seconds]
        };
        self.program(nearest)
            .moves
            .iter()
            .flat_map(numbers)
            .collect()
    }

    /// Number of the first move of each layer.
    pub fn starts(&self, nearest: bool) -> Vec<u32> {
        self.program(nearest)
            .starts
            .iter()
            .map(|&i| i as u32)
            .collect()
    }

    /// A move as a line of G-code. Empty if there is no such move.
    pub fn line(&self, nearest: bool, number: usize) -> String {
        let program = self.program(nearest);
        if number < program.moves.len() {
            program.line(number)
        } else {
            String::new()
        }
    }
}
