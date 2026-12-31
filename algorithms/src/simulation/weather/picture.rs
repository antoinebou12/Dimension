//! A picture of the sky: light from the sun goes through each cloud once, from its upper left side to
//! its lower right one, so clouds are white on top and dark below.

use super::Sky;

type Color = [f32; 3];

/// So many rows of ground are below the sky.
const SOIL: f32 = 4.0;

/// How far the light moves to the right on its way down by one row.
const SLANT: f32 = 0.6;

impl Sky {
    /// Red, green, blue and opacity for each pixel, from the top row on. `time` lets the rain fall.
    #[must_use]
    pub fn picture(&self, width: usize, height: usize, time: f32) -> Vec<u8> {
        let [columns, rows] = self.size();
        let light = self.light();
        let gray: f32 = self.cloud.iter().sum::<f32>() / self.cloud.len() as f32;
        let gray = (gray / 2.5e-4).min(1.0);
        // Without sun, it is evening.
        let dusk = (-self.sun / 80.0).clamp(0.0, 0.8);
        let mut bytes = Vec::with_capacity(4 * width * height);
        let grid = [
            (columns - 2) as f32 / width as f32,
            (rows as f32 - 2.0 + SOIL) / height as f32,
        ];
        for line in 0..height {
            let y = (height as f32 - line as f32 - 0.5) * grid[1] + 0.5 - SOIL;
            let high = (y / rows as f32).max(0.0);
            let blue = mix([0.62, 0.77, 0.93], [0.13, 0.33, 0.68], high.powf(0.7));
            let night = mix(
                [0.93, 0.66, 0.48],
                [0.12, 0.16, 0.36],
                (2.2 * high).min(1.0),
            );
            let air = mix(mix(blue, [0.50, 0.55, 0.62], 0.55 * gray), night, dusk);
            for pixel in 0..width {
                let x = (pixel as f32 + 0.5) * grid[0] + 0.5;
                let column = (x as usize).min(columns - 1);
                let floor = self.floor_at(x);
                if y < floor {
                    let land = mix(self.land(column, y, floor), [0.05, 0.06, 0.13], 0.75 * dusk);
                    bytes.extend(shown(land));
                    continue;
                }
                // Small billows that the grid cannot hold.
                let puff = |x: f32, y: f32| {
                    ripple(0.9 * x, 0.9 * y - 0.6 * time) + 0.5 * ripple(2.1 * x, 2.1 * y + time)
                };
                let (dx, dy) = (puff(x, y), puff(y + 40.0, x + 9.0));
                let near = Near::new(columns, rows, x + 0.9 * dx, y + 0.9 * dy);
                let mut color = air;
                let rain = near.of(&self.rain);
                if rain > 2e-6 {
                    // Streaks of rain, a bit slanted.
                    let streak = ripple(1.9 * x + 0.45 * y, 0.12 * y + 9.0 * time);
                    let thick = (1.0 - (-900.0 * rain).exp()) * (0.7 + 0.45 * streak);
                    color = mix(color, [0.36, 0.41, 0.50], thick.clamp(0.0, 0.9));
                }
                let cloud = near.of(&self.cloud);
                if cloud > 1e-6 {
                    let bright = near.of(&light);
                    let white = mix([0.33, 0.37, 0.46], [1.0, 0.985, 0.955], bright);
                    let white = mix(white, [0.80, 0.78, 0.86], dusk);
                    color = mix(color, white, 1.0 - (-5200.0 * cloud).exp());
                }
                bytes.extend(shown(color));
            }
        }
        bytes
    }

    /// Place in meters that a picture shows, from 0 to 1 to the right and down.
    #[must_use]
    pub fn place(&self, x: f32, y: f32) -> [f32; 2] {
        let [columns, rows] = self.size().map(|count| count as f32);
        let up = (1.0 - y) * (rows - 2.0 + SOIL) - SOIL;
        [x * (columns - 2.0), up].map(|cells| cells * self.cell())
    }

    /// How much sunlight gets to each cell, from 0 to 1.
    fn light(&self) -> Vec<f32> {
        let [columns, rows] = self.size();
        let mut light = vec![1.0_f32; columns * rows];
        for row in (0..rows - 1).rev() {
            for column in 0..columns {
                let left = column.saturating_sub(1);
                let above = (row + 1) * columns;
                let from =
                    light[above + column] + SLANT * (light[above + left] - light[above + column]);
                let i = row * columns + column;
                // Droplets scatter the light, so a part of it still gets through thick clouds.
                light[i] = from * (-0.010 * self.cell / 90.0 * 1e4 * self.cloud[i].min(2e-3)).exp();
                light[i] += 0.02 * (1.0 - light[i]);
            }
        }
        light
    }

    /// Height of the ground in rows.
    fn floor_at(&self, x: f32) -> f32 {
        let last = self.slope.len() - 1;
        let k = ((x - 0.5).max(0.0) as usize).min(last);
        let share = (x - 0.5 - k as f32).clamp(0.0, 1.0);
        let [a, b] = [k, (k + 1).min(last)].map(|k| self.slope[k]);
        a + share * (b - a)
    }

    fn land(&self, column: usize, y: f32, floor: f32) -> Color {
        let wet = (self.fallen[column] / 6.0).min(1.0);
        let warm = self.warm[column].clamp(0.3, 1.8);
        let green = mix([0.20, 0.38, 0.16], [0.62, 0.56, 0.26], (warm - 0.5) / 1.3);
        let green = mix(green, [0.12, 0.30, 0.15], 0.75 * wet);
        // Rock and snow on high ground.
        let green = mix(
            green,
            [0.55, 0.55, 0.57],
            ((floor - 16.0) / 10.0).clamp(0.0, 1.0),
        );
        mix(
            green,
            [0.16, 0.13, 0.10],
            ((floor - y) / 3.0).clamp(0.0, 1.0) * 0.6,
        )
    }
}

/// The four cells around a place, with their shares.
struct Near {
    cells: [usize; 4],
    shares: [f32; 4],
}

impl Near {
    fn new(columns: usize, rows: usize, x: f32, y: f32) -> Self {
        let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
        let (i, k) = ((x as usize).min(columns - 2), (y as usize).min(rows - 2));
        // Smooth steps hide the grid.
        let [a, b] = [x - i as f32, y - k as f32].map(|t| {
            let t = t.min(1.0);
            t * t * (3.0 - 2.0 * t)
        });
        let first = k * columns + i;
        Self {
            cells: [first, first + 1, first + columns, first + columns + 1],
            shares: [(1.0 - a) * (1.0 - b), a * (1.0 - b), (1.0 - a) * b, a * b],
        }
    }

    fn of(&self, values: &[f32]) -> f32 {
        (0..4).map(|k| self.shares[k] * values[self.cells[k]]).sum()
    }
}

/// Smooth noise from −0.5 to 0.5.
fn ripple(x: f32, y: f32) -> f32 {
    let (i, k) = (x.floor(), y.floor());
    let [a, b] = [x - i, y - k].map(|t| t * t * (3.0 - 2.0 * t));
    let value = |di: i32, dk: i32| {
        let [i, k] = [i as i32 + di, k as i32 + dk];
        let mixed = i.wrapping_mul(374_761_393) ^ k.wrapping_mul(668_265_263);
        let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
        ((mixed >> 8) & 0xffff) as f32 / 65535.0 - 0.5
    };
    let low = value(0, 0) + a * (value(1, 0) - value(0, 0));
    let high = value(0, 1) + a * (value(1, 1) - value(0, 1));
    low + b * (high - low)
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|k| a[k] + t * (b[k] - a[k]))
}

fn shown([r, g, b]: Color) -> [u8; 4] {
    [(255.0 * r) as u8, (255.0 * g) as u8, (255.0 * b) as u8, 255]
}
