//! Bindings of `geometry::decal` and `algorithms::mechanics::micro_wear` for the page about decals and
//! their wear.
//!
//! Lengths are in millimeters, forces in newtons and hardnesses in N/mm².

use crate::vector;
use algorithms::images::noise::layers;
use algorithms::mechanics::micro_wear::{MicroWear, Rub, Skin};
use algorithms::mechanics::rough_contact::{Grid, RoughSurface, Tip};
use algorithms::mechanics::wear::{Material, archard};
use algorithms::statistic::Pcg32;
use geometry::decal::{DecalMesh, Projector, project_decal};
use geometry::wasm::WasmTriMesh;
use wasm_bindgen::prelude::*;

/// The pieces of a model that a decal lies on.
#[wasm_bindgen]
pub struct DecalWearPieces {
    decal: DecalMesh,
}

/// Throws a decal onto a model. `half` is half of its width, height and depth.
#[wasm_bindgen(js_name = decalWearProject)]
pub fn decal_wear_project(
    mesh: &WasmTriMesh,
    center: &[f32],
    normal: &[f32],
    up: &[f32],
    half: &[f32],
    max_angle: f32,
) -> Result<DecalWearPieces, JsError> {
    let projector = Projector {
        center: vector("center", center)?,
        normal: vector("normal", normal)?,
        up: vector("up", up)?,
        half: vector("half", half)?,
        max_angle: max_angle.to_radians(),
    };
    let decal = project_decal(mesh.mesh(), &projector);
    let decal = decal.map_err(|e| JsError::new(&e.to_string()))?;
    Ok(DecalWearPieces { decal })
}

#[wasm_bindgen]
impl DecalWearPieces {
    /// Three numbers for each corner.
    pub fn positions(&self) -> Vec<f32> {
        self.decal.positions.iter().flatten().copied().collect()
    }

    /// Two numbers for each corner.
    pub fn uvs(&self) -> Vec<f32> {
        self.decal.uvs.iter().flatten().copied().collect()
    }

    /// Three corners for each triangle.
    pub fn triangles(&self) -> Vec<u32> {
        self.decal.triangles.iter().flatten().copied().collect()
    }

    /// Triangles of the model that the pieces come from.
    #[wasm_bindgen(getter)]
    pub fn sources(&self) -> usize {
        let mut all = self.decal.source.clone();
        all.dedup();
        all.len()
    }
}

/// Aluminum, and the paint on it.
const METAL: Material = Material {
    hardness: 1000.0,
    coefficient: 1e-3,
    sticks: 0.0,
};
const PAINT: Material = Material {
    hardness: 200.0,
    coefficient: 1e-3,
    sticks: 0.0,
};
/// Edge of a cell: 20 µm. The decal is 4.8 mm wide and 3.0 mm high.
const CELL: f64 = 0.02;
const SIZE: [usize; 2] = [240, 150];
/// Cells along each side of the block.
const BLOCK: usize = 60;

fn within(value: f64, low: f64, high: f64, name: &str) -> Result<f64, String> {
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(format!("{name} must be from {low} to {high}, not {value}"))
    }
}

/// A painted plate under a small block that rubs on it.
#[wasm_bindgen]
pub struct DecalWearPlate {
    skin: Skin,
    fresh: Vec<f64>,
    worn: Vec<f64>,
    /// The cells that the plate under the block has been down to.
    touched: Vec<bool>,
    corner: [usize; 2],
    load: f64,
    /// Passes that one pass stands for.
    hurry: f64,
    work: f64,
    way: f64,
    plate: f64,
    pressure: Vec<f64>,
}

#[wasm_bindgen]
impl DecalWearPlate {
    /// `roughness` is the standard deviation of the heights and `paint` the thickness of the paint,
    /// both in µm.
    #[wasm_bindgen(constructor)]
    pub fn new(roughness: f64, paint: f64, hurry: f64) -> Result<Self, String> {
        let spread = 1e-3 * within(roughness, 0.1, 10.0, "the roughness")?;
        let thickness = 1e-3 * within(paint, 0.0, 20.0, "the paint")?;
        let height = |i: usize| {
            let [x, y] = [i % SIZE[0], i / SIZE[0]].map(|v| v as f64 / 9.0);
            layers(x, y, 5, 3, 0.5)
        };
        let raw: Vec<f64> = (0..SIZE[0] * SIZE[1]).map(height).collect();
        let count = raw.len() as f64;
        let mean = raw.iter().sum::<f64>() / count;
        let real = (raw.iter().map(|h| (h - mean).powi(2)).sum::<f64>() / count).sqrt();
        let mut plate = Self {
            skin: Skin {
                body: METAL,
                paint: PAINT,
                thickness,
                stiffness: METAL.hardness / (0.02 * spread),
            },
            fresh: raw.iter().map(|h| (h - mean) * spread / real).collect(),
            worn: vec![0.0; raw.len()],
            touched: vec![false; raw.len()],
            corner: [0, (SIZE[1] - BLOCK) / 2],
            load: 1.0,
            hurry: within(hurry, 1.0, 1000.0, "the hurry")?,
            work: 0.0,
            way: 0.0,
            plate: 0.0,
            pressure: Vec::new(),
        };
        plate.rest();
        Ok(plate)
    }

    /// Cells along x and y of the plate, and along a side of the block.
    pub fn size() -> Vec<usize> {
        vec![SIZE[0], SIZE[1], BLOCK]
    }

    /// Edge of a cell.
    pub fn cell() -> f64 {
        CELL
    }

    /// Sets the load on the block.
    #[wasm_bindgen(js_name = setLoad)]
    pub fn set_load(&mut self, load: f64) -> Result<(), String> {
        self.load = within(load, 0.1, 200.0, "the load")?;
        self.rest();
        Ok(())
    }

    /// Puts the block at another place, without rubbing.
    pub fn lift(&mut self, column: usize, row: usize) {
        self.corner = self.inside([column, row]);
        self.rest();
    }

    /// Slides the block in a straight line, cell by cell.
    #[wasm_bindgen(js_name = slideTo)]
    pub fn slide_to(&mut self, column: usize, row: usize) {
        let from = self.corner.map(|v| v as f64);
        let to = self.inside([column, row]).map(|v| v as f64);
        let far = (to[0] - from[0]).hypot(to[1] - from[1]);
        let steps = (to[0] - from[0]).abs().max((to[1] - from[1]).abs());
        for i in 1..=steps as usize {
            let t = i as f64 / steps;
            self.corner = [0, 1].map(|k| (from[k] + t * (to[k] - from[k])).round() as usize);
            self.rub(far / steps * CELL);
        }
        self.rest();
    }

    /// Place of the block: its first column and row.
    pub fn corner(&self) -> Vec<usize> {
        self.corner.to_vec()
    }

    /// Height of the metal in each cell, in µm.
    pub fn metal(&self) -> Vec<f32> {
        self.heights(|fresh, worn, coat| fresh - (worn - coat).max(0.0))
    }

    /// Height of the surface in each cell with its paint, in µm.
    pub fn top(&self) -> Vec<f32> {
        self.heights(|fresh, worn, coat| fresh + coat - worn)
    }

    /// Share of the paint that is left in each cell.
    pub fn paint(&self) -> Vec<f32> {
        let coat = self.skin.thickness;
        let left = |worn: &f64| ((coat - worn) / coat).clamp(0.0, 1.0) as f32;
        self.worn.iter().map(left).collect()
    }

    /// Pressure in each cell under the block.
    pub fn pressure(&self) -> Vec<f32> {
        self.pressure.iter().map(|p| *p as f32).collect()
    }

    /// Height of the block in µm, share of its underside that really touches, share of the cells
    /// without paint, lost paint, lost metal, the lost volume that Archard's law asks for by load and
    /// way, the way, and cells that lost something although nothing touched them.
    pub fn numbers(&self) -> Vec<f64> {
        let coat = self.skin.thickness;
        let area = CELL * CELL;
        let paint: f64 = self.worn.iter().map(|w| w.min(coat)).sum::<f64>() * area;
        let metal: f64 = self.worn.iter().map(|w| (w - coat).max(0.0)).sum::<f64>() * area;
        let bare = self.worn.iter().filter(|w| **w >= coat).count();
        let touching = self.pressure.iter().filter(|p| **p > 0.0).count();
        let odd = self.worn.iter().zip(&self.touched);
        // The paint took a part of the work, and the rest is left for the metal.
        let left = self.work - paint * PAINT.hardness / PAINT.coefficient;
        let law = paint + archard(METAL.coefficient, left, 1.0, METAL.hardness);
        vec![
            1e3 * self.plate,
            touching as f64 / self.pressure.len() as f64,
            bare as f64 / self.worn.len() as f64,
            paint,
            metal,
            law,
            self.way,
            odd.filter(|(worn, touched)| **worn > 0.0 && !**touched)
                .count() as f64,
        ]
    }
}

impl DecalWearPlate {
    fn inside(&self, place: [usize; 2]) -> [usize; 2] {
        [0, 1].map(|k| place[k].min(SIZE[k] - BLOCK))
    }

    fn heights(&self, of: impl Fn(f64, f64, f64) -> f64) -> Vec<f32> {
        let coat = self.skin.thickness;
        let cells = self.fresh.iter().zip(&self.worn);
        cells
            .map(|(f, w)| (1e3 * of(*f, *w, coat)) as f32)
            .collect()
    }

    fn under_block(&self) -> impl Iterator<Item = usize> + use<> {
        let [x, y] = self.corner;
        (y..y + BLOCK).flat_map(move |row| row * SIZE[0] + x..row * SIZE[0] + x + BLOCK)
    }

    fn window(&self) -> [Vec<f64>; 2] {
        [&self.fresh, &self.worn].map(|all| self.under_block().map(|i| all[i]).collect())
    }

    fn now(&self, way: f64) -> Rub {
        Rub {
            load: self.load,
            way,
            cell: CELL * CELL,
        }
    }

    fn rub(&mut self, way: f64) {
        let [fresh, mut worn] = self.window();
        let rub = self.now(way * self.hurry);
        let plate = self.skin.rub(&fresh, &mut worn, &rub, &mut self.pressure);
        for ((i, fresh), worn) in self.under_block().zip(fresh).zip(worn) {
            // Whether the block was here is known from the heights alone.
            self.touched[i] |= fresh + self.skin.thickness - self.worn[i] > plate;
            self.worn[i] = worn;
        }
        self.work += self.load * rub.way;
        self.way += rub.way;
    }

    fn rest(&mut self) {
        let [fresh, worn] = self.window();
        self.plate = self
            .skin
            .press(&fresh, &worn, &self.now(0.0), &mut self.pressure);
    }
}

/// Peaks 20 µm apart whose heights spread by 0.5 µm, on cells of 2.5 µm.
const SPACING: f64 = 0.02;
const FINE: f64 = SPACING / 8.0;
const FLOOR: f64 = -4e-3;

/// A rough piece of bare metal that wears on a plate, and what the law and the heights say about it.
///
/// The control wears by the same law, but as if the whole visible area would touch everywhere with
/// the same pressure.
#[wasm_bindgen]
pub struct DecalWearProof {
    body: MicroWear,
    /// What each cell of the control has lost.
    even: Option<Vec<f64>>,
}

#[wasm_bindgen]
impl DecalWearProof {
    /// A square with `peaks` peaks along each side. Another `seed` gives other peaks.
    #[wasm_bindgen(constructor)]
    pub fn new(peaks: usize, seed: u32, load: f64, control: bool) -> Result<Self, String> {
        if !(2..=60).contains(&peaks) {
            return Err("a side has 2 to 60 peaks".into());
        }
        let tip = Tip {
            radius: 0.03,
            modulus: 1.0,
        };
        let random = &mut Pcg32::new(u64::from(seed));
        let surface = RoughSurface::random(tip, [peaks; 2], SPACING, 5e-4, random);
        let grid = Grid {
            start: [0.5 * FINE; 2],
            step: [FINE; 2],
            size: [8 * peaks; 2],
        };
        let surface = surface.map_err(|e| e.to_string())?;
        let body = MicroWear::from_peaks(&surface, FLOOR, &grid, METAL);
        let mut body = body.map_err(|e| e.to_string())?;
        body.set_load(load).map_err(|e| e.to_string())?;
        let even = control.then(|| vec![0.0; body.worn().len()]);
        Ok(Self { body, even })
    }

    /// Slides the body by a way.
    pub fn rub(&mut self, way: f64) {
        self.body.rub(way);
        let depth = archard(
            METAL.coefficient,
            self.body.load() / self.body.visible_area(),
            way,
            METAL.hardness,
        );
        for worn in self.even.iter_mut().flatten() {
            *worn += depth;
        }
    }

    /// Volume that the cells have lost together, the volume of Archard's law, the area that touches,
    /// load divided by hardness, the visible area, the share of cells that lost something, the share
    /// that the plate has reached, and the number of cells that lost something without being reached.
    pub fn numbers(&self) -> Vec<f64> {
        let body = &self.body;
        let worn = self.worn_cells();
        let count = worn.len() as f64;
        let lost = worn.iter().sum::<f64>() * FINE * FINE;
        let reached = |fresh: &f64| *fresh > body.lowest();
        let odd = worn.iter().zip(body.fresh());
        let area = match self.even {
            Some(_) => body.visible_area(),
            None => body.contact().area,
        };
        vec![
            lost,
            archard(METAL.coefficient, body.load(), body.way(), METAL.hardness),
            area,
            body.load() / METAL.hardness,
            body.visible_area(),
            worn.iter().filter(|w| **w > 0.0).count() as f64 / count,
            body.fresh().iter().filter(|f| reached(f)).count() as f64 / count,
            odd.filter(|(worn, fresh)| **worn > 0.0 && !reached(fresh))
                .count() as f64,
        ]
    }

    /// Cells along each side.
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> usize {
        self.body.width()
    }

    /// Heights of the new body in µm.
    pub fn fresh(&self) -> Vec<f32> {
        self.body.fresh().iter().map(|h| (1e3 * h) as f32).collect()
    }

    /// Depth that is gone in each cell, in µm.
    pub fn worn(&self) -> Vec<f32> {
        self.worn_cells().iter().map(|w| (1e3 * w) as f32).collect()
    }

    /// The lowest height of the plate so far, in µm.
    #[wasm_bindgen(getter)]
    pub fn lowest(&self) -> f64 {
        1e3 * self.body.lowest()
    }

    /// Mean depth that is gone by the height of the new body, in µm, for `count` classes with the
    /// same number of cells, from the lowest to the highest.
    #[wasm_bindgen(js_name = byHeight)]
    pub fn by_height(&self, count: usize) -> Vec<f64> {
        let mut cells: Vec<(f64, f64)> = self
            .body
            .fresh()
            .iter()
            .copied()
            .zip(self.worn_cells().iter().copied())
            .collect();
        cells.sort_by(|a, b| a.0.total_cmp(&b.0));
        let size = cells.len().div_ceil(count.max(1));
        let mean = |cells: &[(f64, f64)]| {
            1e3 * cells.iter().map(|c| c.1).sum::<f64>() / cells.len() as f64
        };
        cells.chunks(size).map(mean).collect()
    }
}

impl DecalWearProof {
    fn worn_cells(&self) -> &[f64] {
        self.even.as_deref().unwrap_or(self.body.worn())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_takes_paint_only_where_it_touches() {
        let mut plate = DecalWearPlate::new(2.0, 5.0, 5.0).unwrap();
        plate.set_load(20.0).unwrap();
        for i in 0..12 {
            plate.slide_to(if i % 2 == 0 { SIZE[0] } else { 0 }, 45);
        }
        let [_, share, bare, paint, metal, law, way, odd] = plate.numbers()[..] else {
            panic!("eight numbers");
        };
        assert!((0.005..0.3).contains(&share), "{share}");
        assert!((0.001..0.4).contains(&bare), "{bare}");
        assert!(((paint + metal) / law - 1.0).abs() < 1e-9);
        assert!((way - 12.0 * 5.0 * 180.0 * CELL).abs() < 1e-9);
        assert_eq!(odd, 0.0);
        // Outside of the track, all paint is there.
        assert!(plate.paint()[..45 * SIZE[0]].iter().all(|p| *p == 1.0));
        assert!(DecalWearPlate::new(f64::NAN, 5.0, 5.0).is_err());
    }

    #[test]
    fn the_control_fails_two_of_the_three_checks() {
        for control in [false, true] {
            let numbers = |peaks: usize| {
                let mut proof = DecalWearProof::new(peaks, 1, 4.0, control).unwrap();
                let fresh = proof.numbers();
                (0..5).for_each(|_| proof.rub(0.5));
                (fresh, proof.numbers())
            };
            let [(small, worn), (large, _)] = [20, 40].map(numbers);
            assert!((worn[0] / worn[1] - 1.0).abs() < 1e-9);
            assert_eq!(worn[7] > 0.0, control);
            let near = |n: &[f64]| (0.9..1.3).contains(&(n[2] / n[3]));
            assert_eq!(near(&small) && near(&large), !control);
        }
    }
}
