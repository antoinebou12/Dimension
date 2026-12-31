//! Rooms with lamps, from formulas.

use super::presets::{Scene, dice, layers, smooth, toward};
use crate::rendering::float3::{F3, f3};

/// Soft lamps above a sheet of gray paper without corners, as photographers use them for products.
pub(super) fn studio() -> Scene {
    #[derive(Clone, Copy)]
    struct Softbox {
        center: F3,
        right: F3,
        up: F3,
        half: [f32; 2],
        color: F3,
    }
    let softbox = |right: f32, up: f32, half: [f32; 2], color: F3| {
        let center = toward(right, up);
        let across = f3(-center.z, 0.0, center.x).unit();
        Softbox {
            center,
            right: across,
            up: across.cross(center),
            half,
            color,
        }
    };
    let boxes = [
        softbox(-52.0, 38.0, [0.50, 0.34], f3(1.0, 0.95, 0.88) * 14.0),
        softbox(68.0, 38.0, [0.17, 0.42], f3(0.86, 0.94, 1.0) * 6.5),
        softbox(158.0, 36.0, [0.70, 0.11], f3(0.95, 0.97, 1.0) * 8.0),
        softbox(-140.0, 40.0, [0.12, 0.40], f3(1.0, 0.93, 0.86) * 4.5),
        softbox(0.0, 87.0, [0.30, 0.46], f3(1.0, 0.99, 0.97) * 5.0),
    ];
    let light = move |d: F3| {
        let far = f3(0.42, 0.43, 0.45);
        let above = f3(0.075, 0.08, 0.09);
        let below = f3(0.24, 0.24, 0.245);
        let mut light = if d.y > 0.0 {
            far.mix(above, smooth(-0.05, 0.62, d.y))
        } else {
            far.mix(below, smooth(0.05, -0.8, d.y))
        };
        for lamp in &boxes {
            let ahead = d.dot(lamp.center);
            if ahead <= 0.05 {
                continue;
            }
            let x = (d.dot(lamp.right) / ahead / lamp.half[0]).abs();
            let y = (d.dot(lamp.up) / ahead / lamp.half[1]).abs();
            let soft = |v: f32, half: f32| smooth(1.0 + 0.012 / half, 1.0 - 0.02 / half, v);
            let inside = soft(x, lamp.half[0]) * soft(y, lamp.half[1]);
            // The cloth is brightest in front of its bulb.
            let cloth = 0.55 + 0.6 * (-1.3 * (x * x + y * y)).exp();
            let glow = 0.012 * (-1.5 * (x.max(1.0) - 1.0 + y.max(1.0) - 1.0)).exp();
            light += lamp.color * (inside * cloth + glow);
        }
        light
    };
    Scene::new(light, 0.9)
}

/// A room around the eye: where a ray meets its walls, and the side that it meets.
fn wall_of(low: F3, high: F3, d: F3) -> (F3, usize) {
    let reach = |low: f32, high: f32, d: f32| {
        if d.abs() < 1e-9 {
            f32::INFINITY
        } else {
            (if d > 0.0 { high } else { low }) / d
        }
    };
    let ways = [
        reach(low.x, high.x, d.x),
        reach(low.y, high.y, d.y),
        reach(low.z, high.z, d.z),
    ];
    let axis = (0..3)
        .min_by(|a, b| ways[*a].total_cmp(&ways[*b]))
        .unwrap_or(0);
    let side = 2 * axis + usize::from([d.x, d.y, d.z][axis] > 0.0);
    (d * ways[axis], side)
}

/// 1 within `half` of the closest multiple of `step`, with a soft border.
fn bars(x: f32, step: f32, half: f32, soft: f32) -> f32 {
    let away = (x - step * (x / step).round()).abs();
    smooth(half + soft, half - soft, away)
}

/// A hall with windows on one side and lamps in rows.
pub(super) fn hall() -> Scene {
    let (low, high) = (f3(-9.0, -1.6, -19.0), f3(8.0, 6.0, 13.0));
    let lamps = move |p: F3| {
        bars(p.x + 0.3, 4.6, 0.28, 0.02)
            * bars(p.z - 1.0, 4.0, 1.25, 0.03)
            * f32::from(p.x.abs() < 7.0)
    };
    let panes = move |p: F3| {
        let glass =
            bars(p.z + 1.0, 5.0, 1.9, 0.02) * smooth(1.18, 1.22, p.y) * smooth(4.62, 4.58, p.y);
        glass
            * (1.0 - bars(p.z + 1.0 - 0.63, 1.26, 0.04, 0.01))
            * (1.0 - bars(p.y - 1.2, 0.85, 0.035, 0.01))
    };
    let daylight = move |p: F3| f3(0.78, 0.92, 1.12) * (4.2 + 1.1 * (p.y - 1.2));
    // Light that arrives at a point: from the lamps above, the windows, and from all walls.
    let arriving = move |p: F3, n: F3| {
        let window = (p.x - low.x).max(0.4);
        let from_left = (1.2 + n.x).clamp(0.2, 2.2) * 1.5 / (2.2 + window);
        let from_top = (0.75 + 0.6 * n.y).max(0.12) * (0.75 + 0.03 * p.y);
        let corner = |a: f32| 1.0 - 0.45 * (-1.5 * a).exp();
        let corners = corner((p.x - low.x).min(high.x - p.x) + n.x.abs() * 9.0)
            * corner((p.y - low.y).min(high.y - p.y) + n.y.abs() * 9.0)
            * corner((p.z - low.z).min(high.z - p.z) + n.z.abs() * 9.0);
        (f3(0.8, 0.95, 1.12) * from_left + f3(1.0, 0.93, 0.8) * from_top + F3::ONE * 0.12) * corners
    };
    let surface = move |p: F3, side: usize| -> F3 {
        match side {
            2 => {
                let stains = layers(0.7 * p.x, 0.7 * p.z, 13, 5);
                let joints =
                    bars(p.x + 1.3, 3.0, 0.015, 0.01).max(bars(p.z + 1.7, 3.0, 0.015, 0.01));
                let concrete = f3(0.36, 0.35, 0.335) * (1.0 + 0.45 * stains) * (1.0 - 0.5 * joints);
                let paint =
                    bars(p.x - 2.6, 100.0, 0.06, 0.01).max(bars(p.x + 2.9, 100.0, 0.06, 0.01));
                concrete.mix(f3(0.75, 0.48, 0.05), 0.85 * paint) * arriving(p, f3(0.0, 1.0, 0.0))
            }
            3 => {
                let lamp = lamps(p);
                let beam = bars(p.z + 1.0, 4.0, 0.16, 0.02).max(bars(p.x - 2.0, 4.6, 0.10, 0.02));
                let roof = f3(0.30, 0.31, 0.33).mix(f3(0.10, 0.11, 0.12), beam);
                roof * arriving(p, f3(0.0, -1.0, 0.0)) + f3(1.0, 0.94, 0.82) * (24.0 * lamp)
            }
            0 => {
                let row = ((p.y - low.y) / 0.16) as i32;
                let along = p.z + 0.18 * (row % 2) as f32;
                let gap =
                    bars(p.y - low.y, 0.16, 0.008, 0.008).max(bars(along, 0.36, 0.008, 0.008));
                let tone = 0.8 + 0.4 * dice((along / 0.36 + 100.0) as i32, row, 3);
                let brick = (f3(0.34, 0.15, 0.095) * tone).mix(f3(0.33, 0.30, 0.27), gap);
                let light = arriving(p, f3(1.0, 0.0, 0.0));
                (brick * light).mix(daylight(p), panes(p))
            }
            1 => {
                // Shelves with boxes.
                let shelf = bars(p.y - low.y, 1.1, 0.045, 0.01).max(bars(p.z, 2.4, 0.05, 0.01));
                let cell = [((p.z + 40.0) / 0.6) as i32, ((p.y - low.y) / 1.1) as i32];
                let hue = dice(cell[0], cell[1], 44);
                let full = dice(cell[0], cell[1], 45) > 0.3;
                let top = 0.35 + 0.55 * dice(cell[0], cell[1], 46);
                let in_box = full && ((p.y - low.y) / 1.1).fract() < top && p.y < 3.8;
                let color = [
                    f3(0.42, 0.29, 0.16),
                    f3(0.10, 0.22, 0.38),
                    f3(0.50, 0.13, 0.08),
                    f3(0.55, 0.40, 0.08),
                    f3(0.18, 0.20, 0.21),
                ][((hue * 5.0) as usize).min(4)];
                let back = if p.y < 3.8 {
                    f3(0.09, 0.09, 0.10)
                } else {
                    f3(0.42, 0.42, 0.40)
                };
                let shelf = if p.y < 3.8 { shelf } else { 0.0 };
                let color = if in_box { color } else { back };
                color.mix(f3(0.13, 0.17, 0.22), shelf) * arriving(p, f3(-1.0, 0.0, 0.0))
            }
            _ => {
                let gate = side == 4 && p.x.abs() < 2.6 && p.y < 3.0;
                let ribs = 1.0 - 0.35 * bars(p.y, 0.4, 0.03, 0.02);
                let color = if gate {
                    f3(0.12, 0.24, 0.30) * ribs
                } else {
                    f3(0.44, 0.43, 0.40)
                };
                let n = f3(0.0, 0.0, if side == 4 { 1.0 } else { -1.0 });
                color * (1.0 + 0.15 * layers(p.x, p.y, 23, 4)) * arriving(p, n)
            }
        }
    };
    let light = move |d: F3| {
        let (p, side) = wall_of(low, high, d);
        let mut light = surface(p, side);
        if side == 2 {
            // The painted floor mirrors a little.
            let up = f3(d.x, -d.y, d.z);
            let (q, over) = wall_of(low - p, high - p, up);
            let part = 0.035 + 0.6 * (1.0 + d.y).powi(5);
            light = light.mix(surface(p + q, over), part);
        }
        light
    };
    Scene::new(light, 0.85)
}

/// Tubes of pink and blue light in a dark room.
pub(super) fn neon() -> Scene {
    #[derive(Clone, Copy)]
    struct Tube {
        from: F3,
        to: F3,
        color: F3,
    }
    let (low, high) = (f3(-4.5, -1.5, -5.5), f3(4.5, 2.8, 5.5));
    let pink = f3(1.0, 0.06, 0.46);
    let cyan = f3(0.02, 0.68, 1.0);
    let violet = f3(0.42, 0.10, 1.0);
    let tube = |from: F3, to: F3, color: F3| Tube { from, to, color };
    let tubes = [
        tube(f3(-4.4, 1.9, -5.2), f3(-4.4, 1.9, 2.0), pink),
        tube(f3(-4.4, 1.5, -5.2), f3(-4.4, 1.5, 2.0), pink),
        tube(f3(4.4, 0.4, -4.5), f3(4.4, 2.6, -1.0), cyan),
        tube(f3(4.4, 0.4, -3.3), f3(4.4, 2.6, 0.2), cyan),
        tube(f3(4.4, 0.4, -2.1), f3(4.4, 2.6, 1.4), cyan),
        tube(f3(-1.7, 0.1, -5.4), f3(0.0, 2.3, -5.4), cyan),
        tube(f3(0.0, 2.3, -5.4), f3(1.7, 0.1, -5.4), pink),
        tube(f3(1.7, 0.1, -5.4), f3(-1.7, 0.1, -5.4), violet),
        tube(f3(-2.5, 2.7, 4.6), f3(2.5, 2.7, 4.6), violet),
        tube(f3(-4.4, -1.4, 5.3), f3(4.4, -1.4, 5.3), pink),
    ];
    let closest = move |p: F3, t: &Tube| {
        let way = t.to - t.from;
        let along = ((p - t.from).dot(way) / way.dot(way)).clamp(0.0, 1.0);
        t.from + way * along
    };
    let normals = [
        f3(1.0, 0.0, 0.0),
        f3(-1.0, 0.0, 0.0),
        f3(0.0, 1.0, 0.0),
        f3(0.0, -1.0, 0.0),
        f3(0.0, 0.0, 1.0),
        f3(0.0, 0.0, -1.0),
    ];
    let wall = move |p: F3, side: usize| {
        let n = normals[side];
        let mut arriving = f3(0.010, 0.010, 0.018);
        for t in &tubes {
            // A long tube: its light falls with the distance and not with the square.
            let way = closest(p, t) - p;
            let away = way.length().max(0.05);
            let facing = (way.dot(n) / away).max(0.0) + 0.06;
            let long = (t.to - t.from).length();
            arriving += t.color * (0.42 * facing / away * (long / (long + away)));
        }
        let (a, b) = match side / 2 {
            0 => (p.z, p.y),
            1 => (p.x, p.z),
            _ => (p.x, p.y),
        };
        let tiles = 1.0 - 0.6 * bars(a, 0.6, 0.012, 0.008).max(bars(b, 0.6, 0.012, 0.008));
        let grain = 1.0 + 0.3 * layers(1.5 * a, 1.5 * b, 77, 4);
        arriving * f3(0.34, 0.33, 0.36) * (tiles * grain)
    };
    // How close a ray passes to a tube.
    let seen = move |origin: F3, d: F3| {
        let mut light = F3::ZERO;
        for t in &tubes {
            let way = t.to - t.from;
            let (b, c) = (d.dot(way), way.dot(way));
            let start = t.from - origin;
            let (e, f) = (d.dot(start), way.dot(start));
            let below = c - b * b;
            let along = if below > 1e-6 {
                ((b * e - f) / below).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let point = start + way * along;
            let ahead = point.dot(d);
            if ahead <= 0.0 {
                continue;
            }
            let away = (point - d * ahead).length();
            let core = smooth(0.035, 0.022, away);
            let halo = 0.10 * (-9.0 * away).exp();
            light += (t.color * 26.0 + F3::ONE * 6.0) * core + t.color * halo;
        }
        light
    };
    let light = move |d: F3| {
        let (p, side) = wall_of(low, high, d);
        let mut light = wall(p, side) + seen(F3::ZERO, d);
        if side == 2 {
            // Water on the floor.
            let ripple = 0.035 * layers(2.2 * p.x, 2.2 * p.z, 50, 3);
            let up = f3(d.x + ripple, -d.y, d.z + ripple).unit();
            let (q, over) = wall_of(low - p, high - p, up);
            let part = 0.12 + 0.7 * (1.0 + d.y).powi(4);
            light = light * (1.0 - part) + (wall(p + q, over) + seen(p, up)) * part;
        }
        light
    };
    Scene::new(light, 0.45)
}
