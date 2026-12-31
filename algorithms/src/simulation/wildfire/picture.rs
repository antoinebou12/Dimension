//! A picture of the mountain at dusk. Each column of pixels looks along the ground from near to far
//! and paints only what rises above everything before it, as the first 3D games did.

use super::Forest;

/// Direction to the low sun: right, up, front.
const SUN: [f32; 3] = [-0.62, 0.5, -0.6];

const HAZE: Color = [0.27, 0.22, 0.27];

type Color = [f32; 3];

/// Where the picture is taken from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Turn around the middle of the land, in radians.
    pub turn: f32,
    /// How far it looks down, in radians. Up to 0.8 looks right.
    pub tilt: f32,
    /// Meters from the middle of the land.
    pub away: f32,
}

/// The camera, ready for a picture of some size.
struct Eye {
    place: [f32; 3],
    ahead: [f32; 2],
    side: [f32; 2],
    /// Pixels for one meter at a distance of one meter.
    zoom: f32,
    middle: f32,
    horizon: f32,
    reach: [f32; 2],
}

impl Eye {
    fn new(forest: &Forest, camera: Camera, width: usize, height: usize) -> Self {
        let [columns, rows] = forest.size();
        let half = [columns, rows].map(|n| 0.5 * n as f32 * forest.cell);
        let ahead = [camera.turn.sin(), camera.turn.cos()];
        let flat = camera.away * camera.tilt.cos();
        let tall = forest.ground.iter().fold(0.0_f32, |m, h| m.max(*h));
        let zoom = 1.25 * height as f32;
        let round = half[0].hypot(half[1]);
        Self {
            place: [
                half[0] - flat * ahead[0],
                0.35 * tall + camera.away * camera.tilt.sin(),
                half[1] - flat * ahead[1],
            ],
            ahead,
            side: [ahead[1], -ahead[0]],
            zoom,
            middle: 0.5 * width as f32,
            horizon: 0.5 * height as f32 - zoom * camera.tilt.tan(),
            reach: [(flat - round).max(20.0), flat + round],
        }
    }

    /// Place on the map at a distance, for a column of pixels.
    fn at(&self, column: f32, distance: f32) -> [f32; 2] {
        let side = (column + 0.5 - self.middle) / self.zoom * distance;
        [0, 1].map(|k| self.place[2 * k] + distance * self.ahead[k] + side * self.side[k])
    }

    /// Row of pixels where a height shows up at a distance.
    fn row(&self, height: f32, distance: f32) -> f32 {
        self.horizon + (self.place[1] - height) * self.zoom / distance
    }
}

/// What stands at one place of the map.
struct Sample {
    cell: usize,
    ground: f32,
    /// Height of the tree here, and how close to its trunk this is, from 0 at the edge to 1.
    tree: f32,
    inner: f32,
    /// Direction from the trunk to this place.
    out: [f32; 2],
}

impl Forest {
    /// Red, green, blue and opacity for each pixel, from the top row on. `time` makes the flames
    /// flicker.
    #[must_use]
    pub fn picture(&self, camera: Camera, width: usize, height: usize, time: f32) -> Vec<u8> {
        let eye = Eye::new(self, camera, width, height);
        let mut colors = vec![[0.0_f32; 3]; width * height];
        let mut depths = vec![f32::INFINITY; width * height];
        for (row, line) in colors.chunks_mut(width).enumerate() {
            let t = row as f32 / height as f32;
            line.fill(mix([0.10, 0.12, 0.22], [0.36, 0.24, 0.24], t));
        }
        for column in 0..width {
            self.paint_column(
                &eye,
                column,
                [width, height],
                time,
                &mut colors,
                &mut depths,
            );
        }
        self.paint_smoke(&eye, [width, height], &mut colors, &depths);
        // Bright flames must not become flat white, so the light is squeezed. A table is faster.
        let shown: [u8; 1024] = std::array::from_fn(|k| {
            let light = k as f32 / 255.0;
            (255.0 * (1.0 - (-1.6 * light).exp()).powf(0.8)) as u8
        });
        let mut bytes = vec![255; 4 * colors.len()];
        for (pixel, color) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(&colors) {
            for k in 0..3 {
                pixel[k] = shown[((255.0 * color[k]) as usize).min(1023)];
            }
        }
        bytes
    }

    /// The place on the map, in meters, that shows up at a pixel of such a picture.
    #[must_use]
    pub fn pick(
        &self,
        camera: Camera,
        width: usize,
        height: usize,
        pixel: [f32; 2],
    ) -> Option<[f32; 2]> {
        let eye = Eye::new(self, camera, width, height);
        let mut distance = eye.reach[0];
        while distance < eye.reach[1] {
            let place = eye.at(pixel[0], distance);
            if let Some(here) = self.look(place)
                && eye.row(here.ground, distance) <= pixel[1]
            {
                return Some(place);
            }
            distance += 2.0;
        }
        None
    }

    fn paint_column(
        &self,
        eye: &Eye,
        column: usize,
        [width, height]: [usize; 2],
        time: f32,
        colors: &mut [Color],
        depths: &mut [f32],
    ) {
        // Everything from this row down is already painted.
        let mut top = height;
        let mut distance = eye.reach[0];
        let mut outside = true;
        while distance < eye.reach[1] && top > 0 {
            let step = (0.0028 * distance).max(0.5);
            let place = eye.at(column as f32, distance);
            let Some(here) = self.look(place) else {
                distance += if outside { 2.0 } else { step };
                continue;
            };
            // Air takes away from the colors of what is far.
            let far = 0.45 * ((distance - eye.reach[0]) / (eye.reach[1] - eye.reach[0])).min(1.0);
            // Paints up to a height, and gives the new first row that is painted.
            let mut paint =
                |colors: &mut [Color], up: f32, color: &dyn Fn() -> Color, top: usize| {
                    let row = eye.row(up, distance).max(0.0) as usize;
                    if row >= top {
                        return top;
                    }
                    let color = mix(color(), HAZE, far);
                    for k in row..top {
                        colors[k * width + column] = color;
                        depths[k * width + column] = distance;
                    }
                    row
                };
            if outside {
                outside = false;
                top = paint(colors, here.ground, &|| [0.13, 0.09, 0.07], top);
            }
            top = paint(colors, here.ground, &|| self.earth(&here), top);
            let tree = &self.trees[here.cell];
            if tree.burns() {
                let flame = self.flame(&here, time);
                let high = here.ground + flame;
                let [first, last] = [high, here.ground].map(|h| eye.row(h, distance));
                let dense = 1.1 * step * here.inner;
                for k in first.max(0.0) as usize..top.min(last.max(0.0) as usize + 1) {
                    let up = ((last - k as f32) / (last - first).max(1.0)).clamp(0.0, 1.0);
                    let bright = dense * (1.0 - up) * (0.35 + up);
                    let color = &mut colors[k * width + column];
                    let hot = mix([1.0, 0.52, 0.13], [1.0, 0.2, 0.03], up);
                    *color = std::array::from_fn(|c| color[c] + bright * hot[c]);
                }
            }
            if here.tree > 0.0 {
                top = paint(colors, here.ground + here.tree, &|| self.leaves(&here), top);
            }
            distance += step;
        }
    }

    /// How much sun the ground of each square gets, and how long its slope is for each meter ahead.
    pub(super) fn sunshine(&self) -> Vec<[f32; 2]> {
        let all = (0..self.ground.len()).map(|i| {
            let [right, front] = self.slope(i);
            let long = (right * right + front * front + 1.0).sqrt();
            let sun = SUN[1] - right * SUN[0] - front * SUN[2];
            [sun.max(0.0) / long, long]
        });
        all.collect()
    }

    fn look(&self, [x, z]: [f32; 2]) -> Option<Sample> {
        let [column, row] = [x / self.cell, z / self.cell];
        let inside = column >= 0.0 && row >= 0.0;
        let (i, k) = (column as usize, row as usize);
        if !inside || i >= self.columns || k >= self.rows {
            return None;
        }
        let cell = k * self.columns + i;
        let tree = &self.trees[cell];
        // No two trees stand in the same spot of their square.
        let loose = [cell * 7919 % 97, cell * 6101 % 89].map(|n| 0.35 + 0.3 * n as f32 / 97.0);
        let out = [
            (column - i as f32 - loose[0]) * self.cell,
            (row - k as f32 - loose[1]) * self.cell,
        ];
        let burnt = tree.warm >= 1.0;
        let left = if tree.full > 0.0 {
            tree.fuel / tree.full
        } else {
            0.0
        };
        let wide = 0.62 * self.cell * (0.6 + 0.4 * tree.tall / 20.0).min(1.0);
        let wide = if burnt {
            wide * (0.22 + 0.78 * left)
        } else {
            wide
        };
        let inner = (1.0 - (out[0] * out[0] + out[1] * out[1]).sqrt() / wide).max(0.0);
        Some(Sample {
            cell,
            ground: self.height_at([column, row]),
            tree: tree.tall
                * if burnt { 0.75 + 0.25 * left } else { 1.0 }
                * inner
                * (1.4 - 0.4 * inner),
            inner,
            out,
        })
    }

    fn height_at(&self, [column, row]: [f32; 2]) -> f32 {
        let (x, y) = ((column - 0.5).max(0.0), (row - 0.5).max(0.0));
        let (i, k) = (x as usize, y as usize);
        let (dx, dy) = (x - i as f32, y - k as f32);
        let (right, front) = ((i + 1).min(self.columns - 1), (k + 1).min(self.rows - 1));
        let at = |i: usize, k: usize| self.ground[k * self.columns + i];
        let back = at(i, k) + dx * (at(right, k) - at(i, k));
        let near = at(i, front) + dx * (at(right, front) - at(i, front));
        back + dy * (near - back)
    }

    fn earth(&self, here: &Sample) -> Color {
        let tree = &self.trees[here.cell];
        let [sun, long] = self.sunny[here.cell];
        let own = match (tree.full > 0.0, tree.warm >= 1.0) {
            (_, true) => [0.075, 0.07, 0.07],
            (true, _) => [0.09, 0.12, 0.06],
            // Bare ground is earth where it is flat, and rock where it is steep.
            _ => mix(
                [0.30, 0.25, 0.17],
                [0.27, 0.27, 0.29],
                (3.0 * (long - 1.0)).min(1.0),
            ),
        };
        self.lit(here.cell, own, sun)
    }

    fn leaves(&self, here: &Sample) -> Color {
        let tree = &self.trees[here.cell];
        let mixed = (here.cell * 5741 % 101) as f32 / 101.0;
        let green = mix([0.07, 0.16, 0.08], [0.14, 0.20, 0.07], mixed);
        // Dry trees turn brown before they burn.
        let dry = if tree.full > 0.0 {
            1.0 - (tree.water / tree.full / 0.5).min(1.0)
        } else {
            0.0
        };
        let mut own = mix(green, [0.26, 0.17, 0.08], 0.7 * dry);
        if tree.warm >= 1.0 {
            own = mix([0.035, 0.03, 0.03], own, tree.fuel / tree.full.max(1e-6));
        }
        let far = (here.out[0].powi(2) + here.out[1].powi(2)).sqrt().max(1e-3);
        let side = (here.out[0] * SUN[0] + here.out[1] * SUN[2]) / far;
        self.lit(here.cell, own, 0.45 + 0.55 * side + 0.25 * here.inner)
    }

    /// Light of the sun, of the sky and of the fires nearby.
    fn lit(&self, cell: usize, own: Color, sun: f32) -> Color {
        let fire = 1.6 * (self.heat[cell] / 1.5e5).min(1.5);
        let sun = sun.max(0.0);
        [
            own[0] * (0.42 + 1.5 * sun + 3.2 * fire),
            own[1] * (0.46 + 1.15 * sun + 1.3 * fire),
            own[2] * (0.68 + 0.85 * sun + 0.35 * fire),
        ]
    }

    /// How high the flames of a tree are here.
    fn flame(&self, here: &Sample, time: f32) -> f32 {
        let tree = &self.trees[here.cell];
        let phase = (here.cell * 3571 % 113) as f32;
        let flicker =
            1.0 + 0.22 * (11.0 * time + phase).sin() + 0.16 * (17.3 * time + 1.7 * phase).sin();
        let left = tree.fuel / tree.full.max(1e-6);
        // It starts at once, and gets small at the end.
        (0.6 + 1.6 * left.min(0.5)) * tree.tall * flicker * here.inner.sqrt()
    }

    fn paint_smoke(
        &self,
        eye: &Eye,
        [width, height]: [usize; 2],
        colors: &mut [Color],
        depths: &[f32],
    ) {
        let mut puffs: Vec<_> = (self.smoke.iter())
            .filter_map(|puff| {
                let away = [puff.place[0] - eye.place[0], puff.place[2] - eye.place[2]];
                let depth = away[0] * eye.ahead[0] + away[1] * eye.ahead[1];
                let side = away[0] * eye.side[0] + away[1] * eye.side[1];
                if depth > 20.0 {
                    Some((depth, eye.middle + side * eye.zoom / depth, puff))
                } else {
                    None
                }
            })
            .collect();
        puffs.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (depth, x, puff) in puffs {
            let radius = puff.size * eye.zoom / depth;
            let y = eye.row(puff.place[1], depth);
            let thick = puff.thick();
            // Fresh smoke has the light of the fire below it, and old smoke that of the sky.
            let color = mix(
                [0.30, 0.27, 0.29],
                [0.95, 0.42, 0.16],
                0.75 * (-puff.age / 2.5).exp(),
            );
            let range = |middle: f32, count: usize| {
                let low = (middle - radius).max(0.0) as usize;
                low.min(count)..((middle + radius + 1.0).max(0.0) as usize).min(count)
            };
            for row in range(y, height) {
                let dy = (row as f32 - y) / radius;
                for column in range(x, width) {
                    let i = row * width + column;
                    let dx = (column as f32 - x) / radius;
                    let inside = 1.0 - dx * dx - dy * dy;
                    if inside <= 0.0 || depths[i] < depth {
                        continue;
                    }
                    let light = 1.0 - 0.35 * dy + 0.2 * SUN[0] * dx;
                    let alpha = thick * inside * inside;
                    let old = colors[i];
                    colors[i] =
                        std::array::from_fn(|c| old[c] + alpha * (light * color[c] - old[c]));
                }
            }
        }
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|k| a[k] + t * (b[k] - a[k]))
}
