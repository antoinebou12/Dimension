//! Noise and cells that repeat without a seam, with another period in each direction, and colors.

/// Red, green and blue from 0 to 255, as they are stored.
pub type Rgb = [f32; 3];

pub fn color(text: &str) -> Option<Rgb> {
    let hex = text.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let number = u32::from_str_radix(hex, 16).ok()?;
    Some([16, 8, 0].map(|shift| ((number >> shift) & 255) as f32))
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

/// Darker below 1, brighter above.
pub fn shade(color: Rgb, factor: f32) -> Rgb {
    color.map(|c| c * factor)
}

/// From 0 at `low` to 1 at `high`, smooth at both ends. `low` may be the larger one.
pub fn ramp(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Rounds down. `f32::floor` is a slow call on some machines.
pub fn floor(x: f32) -> i32 {
    let i = x as i32;
    i - i32::from(x < i as f32)
}

/// Whole and broken part.
pub fn split(x: f32) -> (i32, f32) {
    let i = floor(x);
    (i, x - i as f32)
}

pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h = h.wrapping_add(seed.wrapping_mul(0xc2b2_ae3d));
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

/// From 0 to 1.
pub fn random(x: i32, y: i32, seed: u32) -> f32 {
    (hash(x, y, seed) >> 8) as f32 / (1 << 24) as f32
}

fn wrap(i: i32, period: i32) -> i32 {
    if (0..period).contains(&i) {
        i
    } else {
        i.rem_euclid(period)
    }
}

/// A picture of noise with several layers, each twice as fine as the one before.
pub struct Layers {
    size: usize,
    values: Vec<f32>,
}

impl Layers {
    /// From 0 to 1 and mostly around ½, at a place from 0 to 1. Places outside repeat.
    pub fn at(&self, u: f32, v: f32) -> f32 {
        (0.5 + 0.5 * self.around(u, v)).clamp(0.0, 1.0)
    }

    /// The same around 0.
    pub fn around(&self, u: f32, v: f32) -> f32 {
        let size = self.size as i32;
        let ((i, x), (j, y)) = (split(u * size as f32 - 0.5), split(v * size as f32 - 0.5));
        let row = |j: i32| {
            let row = &self.values[wrap(j, size) as usize * self.size..][..self.size];
            mix(
                row[wrap(i, size) as usize],
                row[wrap(i + 1, size) as usize],
                x,
            )
        };
        mix(row(j), row(j + 1), y)
    }

    /// Adds noise from random slopes on a grid of `period` squares, from about −1 to 1.
    fn add(&mut self, period: [i32; 2], seed: u32, shift: f32, strength: f32) {
        const WAYS: [[f32; 2]; 8] = [
            [1.0, 0.4],
            [0.4, 1.0],
            [-0.4, 1.0],
            [-1.0, 0.4],
            [-1.0, -0.4],
            [-0.4, -1.0],
            [0.4, -1.0],
            [1.0, -0.4],
        ];
        let place = |pixel: usize, period: i32| {
            let (i, t) = split((pixel as f32 + 0.5) / self.size as f32 * period as f32 + shift);
            (i, t, t * t * t * (t * (t * 6.0 - 15.0) + 10.0))
        };
        let columns: Vec<_> = (0..self.size).map(|x| place(x, period[0])).collect();
        // Height and slope of the row at each line of the grid. They repeat after the last one.
        let mut lines = vec![[0.0; 2]; period[0] as usize + 2];
        for (y, row) in self.values.chunks_exact_mut(self.size).enumerate() {
            let (j, dy, t) = place(y, period[1]);
            let [above, below] = [j, j + 1].map(|j| wrap(j, period[1]));
            for (i, line) in lines.iter_mut().enumerate() {
                let way = |j: i32| WAYS[(hash(wrap(i as i32, period[0]), j, seed) >> 29) as usize];
                let (a, b) = (way(above), way(below));
                *line = [mix(a[1] * dy, b[1] * (dy - 1.0), t), mix(a[0], b[0], t)];
            }
            for (value, &(i, dx, t)) in row.iter_mut().zip(&columns) {
                let [left, right] = [lines[i as usize], lines[i as usize + 1]];
                let height = mix(left[0] + left[1] * dx, right[0] + right[1] * (dx - 1.0), t);
                *value += strength * height;
            }
        }
    }
}

/// Seed and pixels of a picture.
#[derive(Clone, Copy)]
pub struct Grain {
    pub seed: u32,
    pub size: u32,
}

impl Grain {
    /// `slot` keeps the noises of one picture apart. Layers finer than the pixels are left out.
    pub fn layers(&self, period: [i32; 2], count: u32, gain: f32, slot: u32) -> Layers {
        let period = period.map(|p| p.max(1));
        let finest = period[0].max(period[1]);
        let fits = (0..count).take_while(|&layer| (finest << layer) <= self.size as i32 / 2);
        let count = (fits.count() as u32).max(1);
        let power: f32 = (0..count).map(|layer| gain.powi(2 * layer as i32)).sum();
        let size = self.size as usize;
        let values = vec![0.0; size * size];
        let mut layers = Layers { size, values };
        for layer in 0..count {
            // Without the shift, all layers are 0 at the corners of the first one.
            let (seed, shift) = (
                self.seed_of(slot) + layer * 7919,
                (0.37 * layer as f32).fract(),
            );
            let strength = 1.43 * gain.powi(layer as i32) / power.sqrt();
            layers.add(period.map(|p| p << layer), seed, shift, strength);
        }
        layers
    }

    pub fn seed_of(&self, slot: u32) -> u32 {
        self.seed.wrapping_mul(31).wrapping_add(slot * 1_000_003) % (1 << 30)
    }

    pub fn cells(&self, period: i32, slot: u32) -> Cells {
        let seed = self.seed_of(slot);
        let point = |i: i32| {
            let id = hash(i % period, i / period, seed);
            let place = [id & 0xffff, id >> 16].map(|part| 0.1 + 0.8 * part as f32 / 65536.0);
            (place, id)
        };
        Cells {
            period,
            points: (0..period * period).map(point).collect(),
        }
    }

    /// 1 inside of round dots, and 0 outside. `share` of the squares of a grid have one, and
    /// `radius` gives its size from a random number.
    pub fn dots(
        self,
        period: i32,
        slot: u32,
        share: f32,
        radius: fn(f32) -> f32,
    ) -> impl Fn(f32, f32) -> f32 {
        let seed = self.seed_of(slot);
        move |u, v| {
            let ((i, x), (j, y)) = (split(u * period as f32), split(v * period as f32));
            let own = |slot| random(wrap(i, period), wrap(j, period) * 8 + slot, seed);
            if own(0) >= share {
                return 0.0;
            }
            // The dot stays inside of its square.
            let radius = radius(own(1)).clamp(0.01, 0.45);
            let place = |slot| mix(radius, 1.0 - radius, own(slot));
            let (dx, dy) = (x - place(2), y - place(3));
            ramp(radius, 0.55 * radius, (dx * dx + dy * dy).sqrt())
        }
    }

    /// Width of a pixel.
    pub fn pixel(&self) -> f32 {
        1.0 / self.size as f32
    }

    /// 1 inside of a shape and 0 outside, from the signed distance to its border.
    pub fn inside(&self, distance: f32) -> f32 {
        (0.5 - distance * self.size as f32).clamp(0.0, 1.0)
    }
}

/// One random point in each square of a grid, which repeats. Each place belongs to the closest one.
pub struct Cells {
    period: i32,
    /// The place in the square, and a random number.
    points: Vec<([f32; 2], u32)>,
}

/// The cell around a point.
#[derive(Clone, Copy)]
pub struct Cell {
    pub id: u32,
    /// Distance to the point, in squares.
    pub distance: f32,
    /// Distance to the closest border, in squares.
    pub border: f32,
}

impl Cell {
    /// From 0 to 1, the same in the whole cell.
    pub fn random(&self, slot: i32) -> f32 {
        random(self.id as i32, slot, 5)
    }
}

impl Cells {
    /// At a place from 0 to 1. Places outside repeat.
    pub fn at(&self, u: f32, v: f32) -> Cell {
        let n = self.period;
        let ((i, x), (j, y)) = (split(u * n as f32), split(v * n as f32));
        let mut points = [([0.0; 2], 0); 25];
        let (mut nearest, mut own) = (f32::INFINITY, 0);
        for (row, b) in (-2..=2).enumerate() {
            let start = wrap(j + b, n) * n;
            for (column, a) in (-2..=2).enumerate() {
                let ([px, py], id) = self.points[(start + wrap(i + a, n)) as usize];
                let (dx, dy) = (px + a as f32 - x, py + b as f32 - y);
                points[5 * row + column] = ([dx, dy], id);
                let square = dx * dx + dy * dy;
                if square < nearest {
                    (nearest, own) = (square, 5 * row + column);
                }
            }
        }
        let ([ax, ay], id) = points[own];
        // Squares of distances, because a root takes long.
        let mut border = f32::INFINITY;
        for (k, ([bx, by], _)) in points.into_iter().enumerate() {
            let (dx, dy) = (bx - ax, by - ay);
            let middle = 0.5 * ((ax + bx) * dx + (ay + by) * dy);
            let length = dx * dx + dy * dy;
            if k != own && middle * middle < border * length {
                border = middle * middle / length;
            }
        }
        Cell {
            id,
            distance: nearest.sqrt(),
            border: border.sqrt(),
        }
    }
}
