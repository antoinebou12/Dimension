//! Paint that wears off a body, in the space of its texture.
//!
//! The surface is a grid of heights with paint on top. Each contact presses a small round part of it
//! on the other body, and only the highest cells there touch and wear, see
//! `algorithms::mechanics::micro_wear`.
//!
//! Everything is in SI units: meters, newtons, and pascals for the hardness.

use algorithms::images::noise::{layers, ridges};
use algorithms::mechanics::micro_wear::{Rub, Skin};
use algorithms::mechanics::wear::Material;
use exchange::stage::Texture;

/// Roughness of polished metal, as in the green channel of a material texture.
const POLISHED: f32 = 0.25;
/// Share of the paint that has to be gone before the material under it shines through.
const THIN: f32 = 0.6;
/// How much of the older contacts stays in [`WearMap::contact_ratio`] with each new one.
const MEMORY: f64 = 0.95;

/// Wear of one body.
#[derive(Clone, Debug)]
pub struct WearMap {
    size: usize,
    /// Edge of a cell.
    cell: f64,
    /// Heights of the body under the paint.
    fresh: Vec<f32>,
    /// Depth that is gone, of paint and of the body.
    worn: Vec<f64>,
    roughness: f64,
    paint: f64,
    bare: usize,
    volume: f64,
    /// Areas of the last contacts: what touched, and what one sees.
    touched: f64,
    seen: f64,
    revision: u64,
    patch: Patch,
}

/// The cells under one contact. Kept, so that a contact needs no new memory.
#[derive(Clone, Debug, Default)]
struct Patch {
    places: Vec<usize>,
    fresh: Vec<f64>,
    worn: Vec<f64>,
    pressure: Vec<f64>,
}

impl WearMap {
    /// A new surface with `size` cells along each side. `roughness` is the standard deviation of its
    /// heights and `paint` the thickness of the paint, both in meters.
    ///
    /// One side of the texture counts as one meter. Use [`WearMap::with_side`] for another size.
    #[must_use]
    pub fn new(size: u32, seed: u32, roughness: f32, paint: f32) -> Self {
        let size = size.max(1) as usize;
        let height = |i: usize| {
            let [x, y] = [i % size, i / size].map(|k| (k as f64 + 0.5) / size as f64);
            // Grains, and the ridges that a file or a roller left.
            layers(20.0 * x, 20.0 * y, seed, 3, 0.6)
                + 0.7 * ridges(9.0 * x, 9.0 * y, seed ^ 0x5bd1, 3, 0.5)
        };
        let raw: Vec<f64> = (0..size * size).map(height).collect();
        let count = raw.len() as f64;
        let mean = raw.iter().sum::<f64>() / count;
        let spread = (raw.iter().map(|h| (h - mean).powi(2)).sum::<f64>() / count).sqrt();
        let roughness = f64::from(roughness).max(0.0);
        let scale = if spread > 0.0 {
            roughness / spread
        } else {
            0.0
        };
        Self {
            size,
            cell: 1.0 / size as f64,
            fresh: raw.iter().map(|h| ((h - mean) * scale) as f32).collect(),
            worn: vec![0.0; size * size],
            roughness,
            paint: f64::from(paint).max(0.0),
            bare: 0,
            volume: 0.0,
            touched: 0.0,
            seen: 0.0,
            revision: 0,
            patch: Patch::default(),
        }
    }

    /// Sets how many meters of the body one side of the texture covers. It decides how deep a volume
    /// goes, so call it before the first contact.
    #[must_use]
    pub fn with_side(mut self, meters: f32) -> Self {
        if meters.is_finite() && meters > 0.0 {
            self.cell = f64::from(meters) / self.size as f64;
        }
        self
    }

    /// A contact at `uv` with a load in N that slid `way` meters, with the radius of the contact in
    /// texture space. The hardness is in Pa, and the coefficient is that of Archard's law. Real ones
    /// are so small that wear takes hours, so multiply it to see something sooner.
    ///
    /// Contacts without a load or a way change nothing.
    pub fn rub(
        &mut self,
        uv: [f32; 2],
        load: f32,
        way: f32,
        radius: f32,
        hardness: f32,
        coefficient: f32,
    ) {
        let numbers = [uv[0], uv[1], load, way, radius, hardness, coefficient];
        if !numbers.iter().all(|v| v.is_finite()) || load <= 0.0 || way <= 0.0 || hardness <= 0.0 {
            return;
        }
        self.collect(uv, radius);
        let material = Material {
            hardness: f64::from(hardness),
            coefficient: f64::from(coefficient).max(0.0),
            sticks: 0.0,
        };
        let skin = Skin {
            body: material,
            paint: material,
            thickness: self.paint,
            stiffness: material.hardness / (0.02 * self.roughness).max(1e-9),
        };
        let area = self.cell * self.cell;
        let rub = Rub {
            load: f64::from(load),
            way: f64::from(way),
            cell: area,
        };
        let Patch {
            places,
            fresh,
            worn,
            pressure,
        } = &mut self.patch;
        skin.rub(fresh, worn, &rub, pressure);

        let mut touching = 0.0;
        for ((place, after), pressure) in places.iter().zip(&*worn).zip(&*pressure) {
            if *pressure <= 0.0 {
                continue;
            }
            touching += area;
            let before = std::mem::replace(&mut self.worn[*place], *after);
            self.volume += (after - before) * area;
            self.bare += usize::from(before < self.paint && *after >= self.paint);
        }
        self.touched = MEMORY * self.touched + touching;
        self.seen = MEMORY * self.seen + places.len() as f64 * area;
        self.revision += 1;
    }

    /// Collects the cells of a round contact. Its middle is a little closer to the other body than
    /// its rim, because no body is perfectly flat.
    fn collect(&mut self, uv: [f32; 2], radius: f32) {
        let patch = &mut self.patch;
        patch.places.clear();
        patch.fresh.clear();
        patch.worn.clear();
        let size = self.size as f64;
        let [x, y] = uv.map(|v| f64::from(v.clamp(0.0, 1.0)) * size - 0.5);
        // At least the cell in the middle.
        let reach = (f64::from(radius) * size).clamp(0.75, size);
        let range = |at: f64| {
            let last = self.size - 1;
            (at - reach).ceil().max(0.0) as usize
                ..=((at + reach).floor().max(0.0) as usize).min(last)
        };
        for j in range(y) {
            for i in range(x) {
                let far = ((i as f64 - x).powi(2) + (j as f64 - y).powi(2)) / (reach * reach);
                if far <= 1.0 {
                    let place = j * self.size + i;
                    patch.places.push(place);
                    let height = f64::from(self.fresh[place]);
                    patch.fresh.push(height - 2.0 * self.roughness * far);
                    patch.worn.push(self.worn[place]);
                }
            }
        }
    }

    /// Grows with every contact that rubbed.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Share of the surface where the paint is gone.
    #[must_use]
    pub fn worn(&self) -> f32 {
        self.bare as f32 / self.worn.len() as f32
    }

    /// Volume that is gone in m³, added up over the cells that touched. It equals Archard's law,
    /// `coefficient · load · way / hardness`, summed over all contacts.
    #[must_use]
    pub fn volume(&self) -> f32 {
        self.volume as f32
    }

    /// Area that really touched in the last contacts, divided by the area of these contacts. The
    /// smallest spot is one cell of the texture.
    #[must_use]
    pub fn contact_ratio(&self) -> f32 {
        if self.seen > 0.0 {
            (self.touched / self.seen) as f32
        } else {
            0.0
        }
    }

    /// Puts the wear into the color and into the texture with occlusion, roughness and metal. Where
    /// the paint is gone, the color is `under`, and the surface is polished metal.
    ///
    /// The results have the size of the texture or of the map, whichever is larger. The factors of
    /// the material multiply them, so metal needs a factor of 1. An empty texture counts as white.
    #[must_use]
    pub fn apply(&self, base: &Texture, orm: &Texture, under: [u8; 3]) -> (Texture, Texture) {
        let metal = [255, (255.0 * POLISHED) as u8, 255];
        (self.blend(base, under), self.blend(orm, metal))
    }

    fn blend(&self, texture: &Texture, worn: [u8; 3]) -> Texture {
        let [width, height] = [texture.width, texture.height].map(|n| (n as usize).max(self.size));
        let filled = texture.rgba.len() == 4 * texture.width as usize * texture.height as usize
            && !texture.rgba.is_empty();
        let mut rgba = Vec::with_capacity(4 * width * height);
        for y in 0..height {
            for x in 0..width {
                let old: [u8; 4] = if filled {
                    let column = x * texture.width as usize / width;
                    let row = y * texture.height as usize / height;
                    let at = 4 * (row * texture.width as usize + column);
                    std::array::from_fn(|k| texture.rgba[at + k])
                } else {
                    [255; 4]
                };
                let through = self.shines_through(
                    (x as f32 + 0.5) / width as f32,
                    (y as f32 + 0.5) / height as f32,
                );
                let mix = |k: usize| {
                    let [a, b] = [old[k], worn[k]].map(f32::from);
                    (a + (b - a) * through).round() as u8
                };
                rgba.extend([mix(0), mix(1), mix(2), old[3]]);
            }
        }
        Texture {
            name: texture.name.clone(),
            width: width as u32,
            height: height as u32,
            rgba,
        }
    }

    /// From 0 with thick paint to 1 without paint, smooth between the cells.
    fn shines_through(&self, u: f32, v: f32) -> f32 {
        let last = self.size - 1;
        let [x, y] = [u, v].map(|c| (c * self.size as f32 - 0.5).clamp(0.0, last as f32));
        let (i, j) = (x as usize, y as usize);
        let at = |i: usize, j: usize| {
            let worn = self.worn[j.min(last) * self.size + i.min(last)];
            let gone = if self.paint > 0.0 {
                (worn / self.paint) as f32
            } else {
                1.0
            };
            ((gone - THIN) / (1.0 - THIN)).clamp(0.0, 1.0)
        };
        let (dx, dy) = (x - i as f32, y - j as f32);
        let row = |j: usize| at(i, j) + (at(i + 1, j) - at(i, j)) * dx;
        row(j) + (row(j + 1) - row(j)) * dy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_that_slides_loses_paint_on_its_peaks_as_archard_says() {
        let mut map = WearMap::new(128, 7, 1e-5, 2e-5);
        let (load, way, hardness, coefficient) = (20.0, 0.01, 1e9, 1.2);
        let contacts = 4000;
        for i in 0..contacts {
            let u = 0.3 + 0.4 * (i % 100) as f32 / 100.0;
            map.rub([u, 0.5], load, way, 0.08, hardness, coefficient);
        }
        let law = f64::from(coefficient * load * way / hardness) * f64::from(contacts);
        assert!((f64::from(map.volume()) / law - 1.0).abs() < 1e-4);
        // The track covers 9 % of the map, and only its peaks are bare.
        assert!(map.worn() > 0.005 && map.worn() < 0.05, "{}", map.worn());
        assert!(map.contact_ratio() > 0.0 && map.contact_ratio() < 1.0);
        assert_eq!(map.revision(), contacts as u64);

        // In the track, bare places were higher than those that kept some paint.
        let mean = |bare: bool| {
            let track = 58 * 128 + 45..70 * 128;
            let own: Vec<f32> = track
                .filter(|i| (45..83).contains(&(i % 128)) && (map.worn[*i] >= map.paint) == bare)
                .map(|i| map.fresh[i])
                .collect();
            own.iter().sum::<f32>() / own.len() as f32
        };
        assert!(mean(true) > mean(false) + 1e-6);

        // Far from the track, the textures stay as they were.
        let gray = Texture {
            width: 1,
            height: 1,
            rgba: vec![90, 90, 90, 200],
            ..Texture::default()
        };
        let (base, orm) = map.apply(&gray, &gray, [200, 180, 160]);
        assert_eq!((base.width, base.rgba.len()), (128, 4 * 128 * 128));
        assert_eq!(base.rgba[..4], [90, 90, 90, 200]);
        let bare = map.worn.iter().position(|w| *w > 2.0 * map.paint).unwrap();
        assert_eq!(base.rgba[4 * bare..4 * bare + 4], [200, 180, 160, 200]);
        assert_eq!(orm.rgba[4 * bare..4 * bare + 3], [255, 63, 255]);
    }

    #[test]
    fn nothing_happens_without_a_load_or_a_way() {
        let mut map = WearMap::new(32, 1, 1e-5, 1e-5);
        map.rub([0.5; 2], 0.0, 1.0, 0.1, 1e9, 1.0);
        map.rub([0.5; 2], 1.0, 0.0, 0.1, 1e9, 1.0);
        map.rub([f32::NAN; 2], 1.0, 1.0, 0.1, 1e9, 1.0);
        assert_eq!((map.revision(), map.volume(), map.worn()), (0, 0.0, 0.0));
        // Outside of the picture, the nearest place counts.
        map.rub([1.5, -0.2], 1.0, 1.0, 0.0, 1e9, 1.0);
        assert!((map.volume() / 1e-9 - 1.0).abs() < 1e-5);
    }
}
