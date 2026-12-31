//! Surfaces of the shapes in the catalog, closed and centered, with the convex parts that the hollow
//! ones collide as. Texture coordinates are in meters, so a pattern has the same size everywhere.

use super::document::Kind;
use super::shape::{Surface, Uvs, bounds_of};
use crate::viewport::math::{Vec3, cross, dot, scale, sub};
use algorithms::rendering::lettering::{CAPITAL, DESCENT, letter, line, width};
use algorithms::shapes::fast_voxels::{FastVoxelGrid, VoxelOp};
use geometry::{TriMesh, csg_union, isosurface};
use std::f32::consts::{PI, TAU};

type Corner = (Vec3, [f32; 2]);

/// The surface of a kind that has one. `Kind::Mesh` brings its own.
pub fn surface(kind: &Kind) -> Option<Surface> {
    Some(match kind {
        Kind::Box { size } => cuboid(*size),
        Kind::Sphere { radius } => ball(*radius, 0.0),
        Kind::Capsule { radius, height } => ball(*radius, *height),
        Kind::Cylinder { radius, height } => {
            let (r, h) = (*radius, 0.5 * height);
            lathe(&[[0.0, -h], [r, -h], [r, h], [0.0, h]], sides(r))
        }
        Kind::Cone { radius, height } => {
            let (r, h) = (*radius, *height);
            lathe(
                &[[0.0, -0.25 * h], [r, -0.25 * h], [0.0, 0.75 * h]],
                sides(r),
            )
        }
        Kind::Torus { radius, tube } => torus(*radius, *tube),
        Kind::Ramp { size } => {
            let [x, y, z] = size.map(|v| 0.5 * v);
            extrude(&[[-x, -y], [x, -y], [x, y]], z, &[])
        }
        Kind::Stairs { size, steps } => stairs(*size, *steps),
        Kind::Arch { size, thickness } => arch(*size, *thickness),
        Kind::Gear {
            radius,
            hole,
            thickness,
            teeth,
        } => gear(*radius, *hole, *thickness, *teeth),
        Kind::Table { size, top, leg } => table(*size, *top, *leg),
        Kind::Bracket { size, thickness } => bracket(*size, *thickness),
        Kind::Prism {
            radius,
            top,
            height,
            sides,
        } => {
            let (r, h) = (*radius, 0.5 * height);
            let mut profile = vec![[0.0, -h], [r, -h], [top.min(20.0 * r), h]];
            if *top > 0.0 {
                profile.push([0.0, h]);
            }
            lathe(&profile, (*sides).clamp(3, 64))
        }
        Kind::Tube {
            radius,
            hole,
            height,
        } => tube(*radius, *hole, *height),
        Kind::Rounded { size, corner } => rounded(*size, *corner),
        Kind::Superquad { size, up, around } => superquad(*size, *up, *around),
        Kind::Platonic { radius, faces } => platonic(*radius, faces),
        Kind::Helix {
            radius,
            tube,
            height,
            turns,
        } => helix(*radius, *tube, *height, *turns),
        Kind::Knot { radius, tube, p, q } => knot(*radius, *tube, *p, *q),
        Kind::Text {
            text,
            height,
            depth,
            bold,
        } => letters(text, *height, *depth, *bold),
        Kind::Voxel {
            op,
            a,
            b,
            smooth,
            cell,
        } => voxels(op, a, b, *smooth, *cell),
        _ => return None,
    })
}

fn sides(radius: f32) -> u32 {
    (24.0 + 16.0 * radius.sqrt()).clamp(24.0, 64.0) as u32
}

#[derive(Default)]
struct Build(Surface);

impl Build {
    fn triangle(&mut self, corners: [Corner; 3]) {
        let first = self.0.points.len() as u32;
        self.0.points.extend(corners.map(|c| c.0));
        self.0.triangles.push([first, first + 1, first + 2]);
        self.0.uvs.push(corners.map(|c| c.1));
    }

    /// Four corners, counterclockwise from outside.
    fn quad(&mut self, [a, b, c, d]: [Corner; 4]) {
        self.triangle([a, b, c]);
        self.triangle([a, c, d]);
    }

    fn done(mut self) -> Surface {
        let [low, high] = bounds_of(&self.0.points);
        let size = sub(high, low).iter().fold(0.0, |a: f32, b| a.max(*b));
        self.0.weld(2e-6 * size);
        self.0
    }
}

pub fn cuboid(size: Vec3) -> Surface {
    let mut build = Build::default();
    let half = scale(size, 0.5);
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for sign in [-1.0, 1.0] {
            let corner = |a: f32, b: f32| {
                let mut p = [0.0; 3];
                p[axis] = sign * half[axis];
                p[u] = a * half[u];
                p[v] = b * sign * half[v];
                p
            };
            let corners = [
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ];
            let [a, b, c] = super::shape::box_uvs([corners[0], corners[1], corners[2]]);
            let d = super::shape::box_uvs([corners[0], corners[2], corners[3]])[2];
            let uvs = [a, b, c, d];
            build.quad([0, 1, 2, 3].map(|k| (corners[k], uvs[k])));
        }
    }
    build.done()
}

/// A ball, or a capsule if the straight part has a height.
fn ball(radius: f32, height: f32) -> Surface {
    let rings = (sides(radius) / 4).max(6);
    let half = 0.5 * height;
    let mut profile = Vec::new();
    for (middle, from) in [(-half, -0.5 * PI), (half, 0.0)] {
        for k in 0..=rings {
            let angle = from + 0.5 * PI * k as f32 / rings as f32;
            let r = if angle.abs() > 0.499_99 * PI {
                0.0
            } else {
                radius * angle.cos()
            };
            profile.push([r, middle + radius * angle.sin()]);
        }
    }
    profile.dedup_by(|a, b| (a[1] - b[1]).abs() < 1e-7);
    lathe(&profile, 2 * sides(radius).div_ceil(2))
}

/// Turns a line of `[radius, height]` about the Y axis, from the bottom to the top.
fn lathe(profile: &[[f32; 2]], sides: u32) -> Surface {
    let mut build = Build::default();
    let widest = profile.iter().fold(0.0_f32, |w, p| w.max(p[0]));
    let repeats = (TAU * widest).round().max(1.0);
    let at = |[r, y]: [f32; 2], k: u32| {
        let angle = TAU * (k % sides) as f32 / sides as f32;
        [r * angle.sin(), y, r * angle.cos()]
    };
    let mut way = 0.0;
    for ends in profile.windows(2) {
        let (low, high) = (ends[0], ends[1]);
        let next = way - (high[0] - low[0]).hypot(high[1] - low[1]);
        let flat = low[1] == high[1];
        for k in 0..sides {
            let corner = |end: [f32; 2], k: u32, v: f32| {
                let p = at(end, k);
                let around = [repeats * k as f32 / sides as f32, v];
                (p, if flat { [p[0], p[2]] } else { around })
            };
            let [a, b] = [corner(low, k, way), corner(low, k + 1, way)];
            let [c, d] = [corner(high, k + 1, next), corner(high, k, next)];
            if low[0] == 0.0 {
                build.triangle([a, c, d]);
            } else if high[0] == 0.0 {
                build.triangle([a, b, d]);
            } else {
                build.quad([a, b, c, d]);
            }
        }
        way = next;
    }
    build.done()
}

fn tube(radius: f32, hole: f32, height: f32) -> Surface {
    const PARTS: u32 = 16;
    let (hole, h) = (hole.clamp(0.01 * radius, 0.98 * radius), 0.5 * height);
    // Up on the outside, and down through the hole.
    let profile = [[hole, -h], [radius, -h], [radius, h], [hole, h], [hole, -h]];
    let mut surface = lathe(&profile, sides(radius).div_ceil(PARTS) * PARTS);
    let part = |k: u32| {
        let corner = |i: u32| {
            let angle = TAU * (k + (i & 1)) as f32 / PARTS as f32;
            let r = if i & 2 == 0 { hole } else { radius };
            let y = if i & 4 == 0 { -h } else { h };
            [r * angle.sin(), y, r * angle.cos()]
        };
        (0..8).map(corner).collect()
    };
    surface.parts = (0..PARTS).map(part).collect();
    surface
}

/// A surface over a grid of `around` × `up` squares, from the bottom to the top. The first and the
/// last row are single points.
fn globe(around: u32, up: u32, at: impl Fn(u32, u32) -> Vec3) -> Surface {
    let mut build = Build::default();
    for j in 0..up {
        for i in 0..around {
            let corner = |i: u32, j: u32| {
                let p = at(i % around, j);
                (p, [0.0; 2])
            };
            let [a, b] = [corner(i, j), corner(i + 1, j)];
            let [c, d] = [corner(i + 1, j + 1), corner(i, j + 1)];
            if j == 0 {
                build.triangle([a, c, d]);
            } else if j == up - 1 {
                build.triangle([a, b, d]);
            } else {
                build.quad([a, b, c, d]);
            }
        }
    }
    let mut surface = build.done();
    surface.uvs.clear();
    surface.fill_uvs();
    surface
}

/// A box with round corners and edges.
fn rounded(size: Vec3, corner: f32) -> Surface {
    const STEPS: u32 = 5;
    let half = scale(size, 0.5);
    let least = half[0].min(half[1]).min(half[2]);
    let corner = corner.clamp(0.01 * least, 0.999 * least);
    let inner = half.map(|v| v - corner);
    // A ball that is cut into eight parts and pulled apart.
    let angle = |k: u32, start: f32| start + 0.5 * PI * k as f32 / STEPS as f32;
    let row = STEPS + 1;
    globe(4 * row, 2 * row + 1, |i, j| {
        let quarter = i / row;
        let turn = angle(i % row, 0.5 * PI * quarter as f32);
        let (upper, k) = if j <= row {
            (-1.0, j.saturating_sub(1))
        } else {
            (1.0, j - row - 1)
        };
        if j == 0 || j == 2 * row + 1 {
            return [0.0, if j == 0 { -half[1] } else { half[1] }, 0.0];
        }
        let tilt = angle(k, if upper < 0.0 { -0.5 * PI } else { 0.0 });
        let (sx, sz) = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)][quarter as usize];
        let flat = if k == if upper < 0.0 { 0 } else { STEPS } {
            0.0
        } else {
            corner * tilt.cos()
        };
        [
            sx * inner[0] + flat * turn.sin(),
            upper * inner[1] + corner * tilt.sin(),
            sz * inner[2] + flat * turn.cos(),
        ]
    })
}

/// A. Barr, *Superquadrics and Angle-Preserving Transformations*, 1981. With both numbers at 1 it is
/// an ellipsoid, near 0 a box or a cylinder, and at 2 a double pyramid.
fn superquad(size: Vec3, up: f32, around: f32) -> Surface {
    let half = scale(size, 0.5);
    let power = |v: f32, e: f32| {
        if v.abs() < 1e-6 {
            0.0
        } else {
            v.signum() * v.abs().powf(e)
        }
    };
    let (up, around) = (up.clamp(0.1, 2.0), around.clamp(0.1, 2.0));
    globe(48, 24, |i, j| {
        let turn = TAU * i as f32 / 48.0;
        let tilt = PI * (j as f32 / 24.0 - 0.5);
        let r = if j == 0 || j == 24 {
            0.0
        } else {
            power(tilt.cos(), up)
        };
        [
            half[0] * r * power(turn.sin(), around),
            half[1] * power(tilt.sin(), up),
            half[2] * r * power(turn.cos(), around),
        ]
    })
}

/// The hull of the corners of one of the five Platonic solids.
fn platonic(radius: f32, faces: &str) -> Surface {
    const GOLD: f32 = 1.618_034;
    let signs = |n: usize| {
        (0..1 << n).map(move |k: usize| [0, 1, 2].map(|i| if k >> i & 1 == 0 { 1.0 } else { -1.0 }))
    };
    let turns = |[x, y, z]: Vec3| [[x, y, z], [y, z, x], [z, x, y]];
    let cube = || signs(3);
    let mut corners: Vec<Vec3> = match faces {
        "4" => cube().filter(|[x, y, z]| x * y * z > 0.0).collect(),
        "6" => cube().collect(),
        "8" => signs(1).flat_map(|s| turns([0.0, s[0], 0.0])).collect(),
        "12" => {
            let others = signs(2).flat_map(|s| turns([0.0, s[0] / GOLD, s[1] * GOLD]));
            cube().chain(others).collect()
        }
        _ => signs(2)
            .flat_map(|s| turns([0.0, s[0], s[1] * GOLD]))
            .collect(),
    };
    for p in &mut corners {
        let length = p.iter().map(|v| v * v).sum::<f32>().sqrt();
        *p = scale(*p, radius / length);
    }
    hull(&corners)
}

/// The triangles of all planes that have every point on one side.
fn hull(points: &[Vec3]) -> Surface {
    let count = points.len();
    let size = bounds_of(points)[1].iter().fold(0.0_f32, |a, b| a.max(*b));
    let mut build = Build::default();
    let mut seen: Vec<Vec3> = Vec::new();
    for i in 0..count {
        for j in i + 1..count {
            for k in j + 1..count {
                let (a, b, c) = (points[i], points[j], points[k]);
                let normal = cross(sub(b, a), sub(c, a));
                let length = dot(normal, normal).sqrt();
                if length < 1e-6 * size * size {
                    continue;
                }
                let normal = scale(normal, dot(normal, a).signum() / length);
                let height = dot(normal, a);
                let near = 1e-4 * size;
                if points.iter().any(|p| dot(normal, *p) > height + near)
                    || seen.iter().any(|n| dot(*n, normal) > 0.9999)
                {
                    continue;
                }
                seen.push(normal);
                // All corners of this face, in their order around its middle.
                let mut face: Vec<Vec3> = points
                    .iter()
                    .copied()
                    .filter(|p| dot(normal, *p) > height - near)
                    .collect();
                let middle = scale(normal, height);
                let x = sub(face[0], middle);
                let y = cross(normal, x);
                let turn = |p: &Vec3| {
                    let d = sub(*p, middle);
                    dot(d, y).atan2(dot(d, x))
                };
                face.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
                let across = length_of(x);
                let uv = |p: Vec3| {
                    let d = sub(p, middle);
                    (p, [dot(d, x) / across, -dot(d, y) / across])
                };
                for n in 1..face.len() - 1 {
                    build.triangle([uv(face[0]), uv(face[n]), uv(face[n + 1])]);
                }
            }
        }
    }
    build.done()
}

fn length_of(v: Vec3) -> f32 {
    dot(v, v).sqrt().max(1e-12)
}

/// A round tube along a line. Its frame turns as little as possible from one place to the next:
/// W. Wang and others, *Computation of Rotation Minimizing Frames*, 2008.
fn sweep(line: &[Vec3], radius: f32, closed: bool) -> Surface {
    const SIDES: usize = 14;
    let count = line.len();
    let ahead = |i: usize| {
        let (a, b) = if closed {
            (line[(i + count - 1) % count], line[(i + 1) % count])
        } else {
            (line[i.saturating_sub(1)], line[(i + 1).min(count - 1)])
        };
        let d = sub(b, a);
        scale(d, 1.0 / length_of(d))
    };
    let square = |v: Vec3, t: Vec3| {
        let flat = sub(v, scale(t, dot(v, t)));
        scale(flat, 1.0 / length_of(flat))
    };
    let first = ahead(0);
    let least = (0..3)
        .min_by(|a, b| first[*a].abs().total_cmp(&first[*b].abs()))
        .unwrap_or(0);
    let mut axis = [0.0; 3];
    axis[least] = 1.0;
    let mut across = vec![square(axis, first)];
    for i in 1..=count {
        let t = ahead(i % count);
        let next = square(across[i - 1], t);
        across.push(next);
    }
    // The last frame of a closed line has to fit the first one.
    let twist = if closed {
        let (a, b) = (across[0], across[count]);
        dot(cross(b, a), first).atan2(dot(a, b))
    } else {
        0.0
    };
    let ring = |i: usize| -> Vec<Vec3> {
        let k = i % count;
        let (t, x) = (ahead(k), across[k]);
        let y = cross(t, x);
        let extra = twist * k as f32 / count as f32;
        (0..SIDES)
            .map(|n| {
                let (sin, cos) = (extra + TAU * n as f32 / SIDES as f32).sin_cos();
                [0, 1, 2].map(|c| line[k][c] + radius * (cos * x[c] + sin * y[c]))
            })
            .collect()
    };
    let rings: Vec<_> = (0..count).map(ring).collect();
    let round = (TAU * radius).max(1e-6);
    let mut build = Build::default();
    let mut way = 0.0;
    let pieces = if closed { count } else { count - 1 };
    for i in 0..pieces {
        let next = (i + 1) % count;
        let end = way + length_of(sub(line[next], line[i]));
        for n in 0..SIDES {
            let corner = |k: usize, n: usize, way: f32| {
                let around = round * n as f32 / SIDES as f32;
                (rings[k][n % SIDES], [way, -around])
            };
            build.quad([
                corner(i, n, way),
                corner(i, n + 1, way),
                corner(next, n + 1, end),
                corner(next, n, end),
            ]);
        }
        way = end;
    }
    if !closed {
        for (k, flip) in [(0, true), (count - 1, false)] {
            for n in 0..SIDES {
                let corner = |n: usize| {
                    let (sin, cos) = (TAU * n as f32 / SIDES as f32).sin_cos();
                    (rings[k][n % SIDES], [radius * cos, radius * sin])
                };
                let middle = (line[k], [0.0; 2]);
                let (a, b) = (corner(n), corner(n + 1));
                build.triangle(if flip { [middle, b, a] } else { [middle, a, b] });
            }
        }
    }
    let mut surface = build.done();
    surface.face_outward();
    const EACH: usize = 4;
    // A part has fewer corners and is straight. A bit wider, it takes as much room as the tube.
    const WIDER: f32 = 1.08;
    let end_of_part = |k: usize| {
        let corners = rings[k].iter().step_by(2);
        corners.map(move |p| [0, 1, 2].map(|c| line[k][c] + WIDER * (p[c] - line[k][c])))
    };
    surface.parts = (0..pieces)
        .step_by(EACH)
        .map(|i| {
            let end = (i + EACH).min(pieces) % count;
            end_of_part(i).chain(end_of_part(end)).collect()
        })
        .collect();
    surface
}

fn helix(radius: f32, tube: f32, height: f32, turns: f32) -> Surface {
    let turns = turns.clamp(0.25, 40.0);
    let count = ((32.0 * turns).ceil() as usize).max(8);
    let place = |i: usize| {
        let part = i as f32 / count as f32;
        let (sin, cos) = (TAU * turns * part).sin_cos();
        [radius * cos, (part - 0.5) * height, radius * sin]
    };
    let line: Vec<_> = (0..=count).map(place).collect();
    sweep(&line, tube, false)
}

fn knot(radius: f32, tube: f32, p: u32, q: u32) -> Surface {
    let (p, q) = (p.clamp(1, 12), q.clamp(1, 12));
    let count = 48 * p.max(q) as usize;
    let place = |i: usize| {
        let turn = TAU * i as f32 / count as f32;
        let (around, through) = (p as f32 * turn, q as f32 * turn);
        let r = radius * (1.0 + 0.42 * through.cos());
        [
            r * around.sin(),
            0.42 * radius * through.sin(),
            r * around.cos(),
        ]
    };
    let line: Vec<_> = (0..count).map(place).collect();
    sweep(&line, tube, true)
}

/// The border of everything that is closer to the path of a pen than half of its width.
fn letters(text: &str, height: f32, depth: f32, bold: f32) -> Surface {
    // Everything up to the last step has the units of the letters.
    let unit = height / CAPITAL as f32;
    let (pen, half) = (0.5 * bold * CAPITAL as f32, 0.5 * depth / unit);
    let row: Vec<_> = line(text).map(|(c, x, w)| (letter(c), x, w)).collect();
    let middle = [0.5 * width(text) as f32, 0.5 * CAPITAL as f32];
    let round = 0.35 * pen.min(half);
    let flat = (0.45 * pen).max(0.14);
    let step = [flat, flat, flat.min(0.8 * half)];
    let edge = pen + 1.5 * flat;
    let high = [middle[0] + edge, middle[1] + edge, half + 1.5 * step[2]];
    let low = [-high[0], -high[1] - DESCENT as f32, -high[2]];
    let mut cells = [0, 1, 2].map(|k| ((high[k] - low[k]) / step[k]).ceil() as usize);
    cells[2] = cells[2].min(40);
    let size = [0, 1].map(|k| (high[k] - low[k]) / cells[k] as f32);
    // The distance to the strokes is the same in every layer.
    let columns = cells[0] + 1;
    let away = |i: usize| {
        let x = f64::from(low[0] + (i % columns) as f32 * size[0] + middle[0]);
        let y = f64::from(low[1] + (i / columns) as f32 * size[1] + middle[1]);
        let near = |(_, start, width): &&(_, f64, f64)| x > start - 2.0 && x < start + width + 2.0;
        let all = row.iter().filter(near);
        let all = all.map(|(letter, start, _)| letter.distance([x - start, y]));
        all.fold(9.0, f64::min) as f32
    };
    let layer: Vec<f32> = (0..columns * (cells[1] + 1)).map(away).collect();
    let field = |p: Vec3| {
        let [i, j] = [0, 1].map(|k| ((p[k] - low[k]) / size[k]).round() as usize);
        let side = layer[j * columns + i] - pen + round;
        let front = p[2].abs() - half + round;
        side.max(front).min(0.0) + side.max(0.0).hypot(front.max(0.0)) - round
    };
    let mesh = isosurface(&collision::Aabb::new(low, high), cells, field);

    let mut parts = Vec::new();
    for (letter, start, _) in &row {
        for stroke in letter.strokes.iter().filter(|s| !s.is_empty()) {
            let place = |[x, y]: [f64; 2]| {
                let x = (x + start) as f32 - middle[0];
                scale([x, y as f32 - middle[1], 0.0], unit)
            };
            let path: Vec<Vec3> = stroke.iter().map(|p| place(*p)).collect();
            for [a, b] in straight_parts(&path) {
                let way = sub(b, a);
                let length = length_of(way);
                let along = if length > 0.0 {
                    scale(way, pen * unit / length)
                } else {
                    [pen * unit, 0.0, 0.0]
                };
                let across = [-along[1], along[0], 0.0];
                let corner = |k: usize| {
                    let sign = |bit: usize| if k >> bit & 1 == 0 { 1.0 } else { -1.0 };
                    let end = if k & 1 == 0 { b } else { a };
                    [0, 1, 2].map(|c| {
                        end[c]
                            + sign(0) * along[c]
                            + sign(1) * across[c]
                            + if c == 2 { sign(2) * 0.5 * depth } else { 0.0 }
                    })
                };
                parts.push((0..8).map(corner).collect());
            }
        }
    }
    Surface {
        points: mesh.positions.iter().map(|p| scale(*p, unit)).collect(),
        triangles: mesh.indices,
        parts,
        ..Surface::default()
    }
}

/// A few straight lines for a curve. A new one starts where the curve has turned by 40 degrees.
fn straight_parts(path: &[Vec3]) -> Vec<[Vec3; 2]> {
    if path.len() < 2 {
        return path.iter().map(|p| [*p, *p]).collect();
    }
    let mut lines = Vec::new();
    let mut first = 0;
    for i in 1..path.len() {
        let turned = path.get(i + 1).is_some_and(|next| {
            let (a, b) = (sub(path[first + 1], path[first]), sub(*next, path[i]));
            dot(a, b) < 0.77 * length_of(a) * length_of(b)
        });
        if turned || i + 1 == path.len() {
            lines.push([path[first], path[i]]);
            first = i;
        }
    }
    lines
}

fn torus(radius: f32, tube: f32) -> Surface {
    const AROUND: u32 = 48;
    const TUBE: u32 = 20;
    const PARTS: u32 = 16;
    let place = |around: u32, of: u32, turn: u32, turns: u32| {
        let a = TAU * (around % of) as f32 / of as f32;
        let b = TAU * (turn % turns) as f32 / turns as f32;
        let r = radius + tube * b.cos();
        [r * a.sin(), tube * b.sin(), r * a.cos()]
    };
    let repeats = [TAU * radius, TAU * tube].map(|way| way.round().max(1.0));
    let mut build = Build::default();
    for i in 0..AROUND {
        for j in 0..TUBE {
            let corner = |i: u32, j: u32| {
                let uv = [
                    repeats[0] * i as f32 / AROUND as f32,
                    -repeats[1] * j as f32 / TUBE as f32,
                ];
                (place(i, AROUND, j, TUBE), uv)
            };
            build.quad([
                corner(i, j),
                corner(i + 1, j),
                corner(i + 1, j + 1),
                corner(i, j + 1),
            ]);
        }
    }
    let mut surface = build.done();
    let part = |i: u32| (0..16).map(|k| place(i + k / 8, PARTS, k % 8, 8)).collect();
    surface.parts = (0..PARTS).map(part).collect();
    surface
}

/// Pushes an outline in the XY plane from `-half` to `half` along Z. `parts` are convex outlines.
fn extrude(outline: &[[f32; 2]], half: f32, parts: &[Vec<[f32; 2]>]) -> Surface {
    let mut build = Build::default();
    let mut way = 0.0;
    for (k, a) in outline.iter().enumerate() {
        let b = outline[(k + 1) % outline.len()];
        let next = way + (b[0] - a[0]).hypot(b[1] - a[1]);
        let corner = |p: [f32; 2], z: f32, v: f32| ([p[0], p[1], z], [z, -v]);
        build.quad([
            corner(*a, half, way),
            corner(*a, -half, way),
            corner(b, -half, next),
            corner(b, half, next),
        ]);
        way = next;
    }
    for [a, b, c] in fill(outline) {
        let corner = |i: usize, z: f32| {
            let [x, y] = outline[i];
            ([x, y, z], [if z > 0.0 { x } else { -x }, -y])
        };
        build.triangle([corner(a, half), corner(b, half), corner(c, half)]);
        build.triangle([corner(a, -half), corner(c, -half), corner(b, -half)]);
    }
    let mut surface = build.done();
    let both = |p: &[[f32; 2]]| -> Vec<Vec3> {
        p.iter()
            .flat_map(|[x, y]| [[*x, *y, -half], [*x, *y, half]])
            .collect()
    };
    surface.parts = parts.iter().map(|p| both(p)).collect();
    surface
}

/// Triangles that fill a counterclockwise outline, by cutting off its ears.
fn fill(outline: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let side = |a: usize, b: usize, c: usize| {
        let [a, b, c] = [a, b, c].map(|i| outline[i]);
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut triangles = Vec::with_capacity(outline.len());
    while left.len() > 3 {
        let count = left.len();
        let corners = |k: usize| {
            [
                left[(k + count - 1) % count],
                left[k],
                left[(k + 1) % count],
            ]
        };
        let is_ear = |k: &usize| {
            let [a, b, c] = corners(*k);
            let inside = |p: &usize| {
                ![a, b, c].contains(p)
                    && side(a, b, *p) >= 0.0
                    && side(b, c, *p) >= 0.0
                    && side(c, a, *p) >= 0.0
            };
            side(a, b, c) > 0.0 && !left.iter().any(inside)
        };
        let Some(ear) = (0..count).find(is_ear) else {
            break;
        };
        triangles.push(corners(ear));
        left.remove(ear);
    }
    if let [a, b, c] = left[..] {
        triangles.push([a, b, c]);
    }
    triangles
}

fn stairs(size: Vec3, steps: u32) -> Surface {
    let steps = steps.clamp(1, 64);
    let [x, y, z] = size;
    let (run, rise) = (x / steps as f32, y / steps as f32);
    let mut outline = vec![[-0.5 * x, -0.5 * y], [0.5 * x, -0.5 * y]];
    let mut parts = Vec::new();
    for k in (0..steps).rev() {
        let top = -0.5 * y + rise * (k + 1) as f32;
        let (left, right) = (-0.5 * x + run * k as f32, -0.5 * x + run * (k + 1) as f32);
        outline.extend([[right, top], [left, top]]);
        parts.push(vec![
            [left, -0.5 * y],
            [right, -0.5 * y],
            [right, top],
            [left, top],
        ]);
    }
    outline.dedup();
    extrude(&outline, 0.5 * z, &parts)
}

fn arch(size: Vec3, thickness: f32) -> Surface {
    const STONES: usize = 14;
    let [x, y, z] = [0.5 * size[0], size[1], 0.5 * size[2]];
    let wall = thickness.min(0.45 * size[0]).min(0.8 * y);
    let point = |k: usize, inner: bool| {
        let angle = PI * k as f32 / STONES as f32;
        let (rx, ry) = if inner { (x - wall, y - wall) } else { (x, y) };
        let (sin, cos) = if k == 0 || k == STONES {
            (0.0, angle.cos().signum())
        } else {
            angle.sin_cos()
        };
        [rx * cos, ry * sin - 0.5 * y]
    };
    let mut outline: Vec<_> = (0..=STONES).map(|k| point(k, false)).collect();
    outline.extend((0..=STONES).rev().map(|k| point(k, true)));
    let stone = |k| {
        vec![
            point(k, true),
            point(k, false),
            point(k + 1, false),
            point(k + 1, true),
        ]
    };
    let parts: Vec<_> = (0..STONES).map(stone).collect();
    extrude(&outline, z, &parts)
}

fn gear(radius: f32, hole: f32, thickness: f32, teeth: u32) -> Surface {
    let teeth = teeth.clamp(3, 64) as usize;
    let count = 4 * teeth;
    let root = 0.8 * radius;
    let hole = hole.min(0.9 * root);
    let at = |k: usize, inner: bool| {
        // A tooth goes up, along its tip, down, and along the gap.
        let shift = [-0.30, -0.14, 0.14, 0.30][k % 4];
        let angle = TAU * ((k / 4) as f32 + shift) / teeth as f32;
        let r = match (inner, k % 4) {
            (true, _) => hole,
            (false, 1 | 2) => radius,
            _ => root,
        };
        [r * angle.cos(), r * angle.sin()]
    };
    let outline: Vec<_> = (0..count).map(|k| at(k, false)).collect();
    if hole <= 0.0 {
        let middle = (0..count)
            .filter(|k| matches!(k % 4, 0 | 3))
            .map(|k| at(k, false))
            .collect();
        let tooth = |t: usize| (0..4).map(|k| at(4 * t + k, false)).collect();
        let parts: Vec<_> = std::iter::once(middle)
            .chain((0..teeth).map(tooth))
            .collect();
        return upright(extrude(&outline, 0.5 * thickness, &parts));
    }
    let half = 0.5 * thickness;
    let mut build = Build::default();
    let mut parts = Vec::with_capacity(count);
    for k in 0..count {
        let next = (k + 1) % count;
        let [a, b, c, d] = [at(k, true), at(k, false), at(next, false), at(next, true)];
        for (z, [a, b, c, d]) in [(half, [a, b, c, d]), (-half, [d, c, b, a])] {
            let corner = |[x, y]: [f32; 2]| ([x, y, z], [x, -y]);
            build.quad([a, b, c, d].map(corner));
        }
        let wide = |p: [f32; 2], q: [f32; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
        for (p, q, radius) in [(b, c, root), (d, a, hole)] {
            let start = TAU * radius * k as f32 / count as f32;
            let corner = |[x, y]: [f32; 2], z: f32, along: f32| ([x, y, z], [start + along, z]);
            let along = wide(p, q);
            build.quad([
                corner(p, half, 0.0),
                corner(p, -half, 0.0),
                corner(q, -half, along),
                corner(q, half, along),
            ]);
        }
        parts.push(
            [a, b, c, d]
                .iter()
                .flat_map(move |[x, y]| [[*x, *y, -half], [*x, *y, half]])
                .collect(),
        );
    }
    let mut surface = build.done();
    surface.parts = parts;
    upright(surface)
}

/// Lays something that was made in the XY plane flat on the floor.
fn upright(mut surface: Surface) -> Surface {
    surface.map(|[x, y, z]| [x, z, -y]);
    surface
}

fn corners_of(center: Vec3, size: Vec3) -> Vec<Vec3> {
    let corner = |i: usize| {
        [0, 1, 2].map(|k| center[k] + if i >> k & 1 == 1 { 0.5 } else { -0.5 } * size[k])
    };
    (0..8).map(corner).collect()
}

fn table(size: Vec3, top: f32, leg: f32) -> Surface {
    let [x, y, z] = size;
    let top = top.min(0.5 * y);
    let leg = leg.min(0.4 * x).min(0.4 * z);
    let slab = [0.0, 0.5 * (y - top), 0.0];
    let mesh = cuboid([x, top, z]).to_mesh();
    let mut mesh = mesh.map_positions(|p| [p[0], p[1] + slab[1], p[2]]);
    let mut parts = vec![corners_of(slab, [x, top, z])];
    let inset = 0.12 * leg;
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let height = y - 0.5 * top;
        let at = [
            sx * (0.5 * (x - leg) - inset),
            0.5 * (height - y),
            sz * (0.5 * (z - leg) - inset),
        ];
        let post = cuboid([leg, height, leg]).to_mesh();
        let post = post.map_positions(|p| [p[0] + at[0], p[1] + at[1], p[2] + at[2]]);
        // The legs reach into the top, so the union always has a clean line to cut.
        mesh = csg_union(&mesh, &post).unwrap_or(mesh);
        parts.push(corners_of(
            [at[0], at[1] - 0.25 * top, at[2]],
            [leg, height - 0.5 * top, leg],
        ));
    }
    with_box_uvs(&mesh, parts)
}

fn with_box_uvs(mesh: &TriMesh, parts: Vec<Vec<Vec3>>) -> Surface {
    let mut surface = Surface::from_mesh(mesh);
    surface.fill_uvs();
    surface.parts = parts;
    surface
}

fn bracket(size: Vec3, thickness: f32) -> Surface {
    let [x, y, z] = size.map(|v| 0.5 * v);
    let t = thickness.min(0.9 * size[0]).min(0.9 * size[1]);
    let outline = [
        [-x, -y],
        [x, -y],
        [x, t - y],
        [t - x, t - y],
        [t - x, y],
        [-x, y],
    ];
    let parts = [
        vec![[-x, -y], [x, -y], [x, t - y], [-x, t - y]],
        vec![[-x, t - y], [t - x, t - y], [t - x, y], [-x, y]],
    ];
    extrude(&outline, z, &parts)
}

fn voxels(op: &str, a: &str, b: &str, smooth: u32, cell: f32) -> Surface {
    let grid = FastVoxelGrid::build_csg(VoxelOp::from_name(op), a, b, smooth as usize);
    let size = grid.size as i32;
    let solid = |p: [i32; 3]| {
        p.iter().all(|v| (0..size).contains(v)) && {
            let [x, y, z] = p.map(|v| v as usize);
            grid.cells[(z * grid.size + y) * grid.size + x] != 0
        }
    };
    let mut build = Build::default();
    let middle = 0.5 * size as f32;
    for i in 0..size.pow(3) {
        let p = [i % size, i / size % size, i / (size * size)];
        if !solid(p) {
            continue;
        }
        for axis in 0..3 {
            for sign in [-1, 1] {
                let mut beside = p;
                beside[axis] += sign;
                if solid(beside) {
                    continue;
                }
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let ring = if sign > 0 {
                    [[0, 0], [1, 0], [1, 1], [0, 1]]
                } else {
                    [[0, 0], [0, 1], [1, 1], [1, 0]]
                };
                let corners = ring.map(|[a, b]| {
                    let mut q = p;
                    q[axis] += i32::from(sign > 0);
                    q[u] += a;
                    q[v] += b;
                    q.map(|v| (v as f32 - middle) * cell)
                });
                let [a, b, c]: Uvs = super::shape::box_uvs([corners[0], corners[1], corners[2]]);
                let d = super::shape::box_uvs([corners[0], corners[2], corners[3]])[2];
                let uvs = [a, b, c, d];
                build.quad([0, 1, 2, 3].map(|k| (corners[k], uvs[k])));
            }
        }
    }
    build.done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::shape::Shape;
    use physics::Compound;

    #[test]
    fn shapes_are_closed_and_their_parts_fill_them() {
        let size = [2.0, 1.0, 1.0];
        let kinds = [
            Kind::Box { size },
            Kind::Sphere { radius: 0.5 },
            Kind::Capsule {
                radius: 0.3,
                height: 0.8,
            },
            Kind::Cylinder {
                radius: 0.5,
                height: 1.0,
            },
            Kind::Cone {
                radius: 0.5,
                height: 1.0,
            },
            Kind::Torus {
                radius: 0.6,
                tube: 0.2,
            },
            Kind::Ramp { size },
            Kind::Stairs { size, steps: 5 },
            Kind::Arch {
                size,
                thickness: 0.3,
            },
            Kind::Gear {
                radius: 0.5,
                hole: 0.15,
                thickness: 0.2,
                teeth: 12,
            },
            Kind::Gear {
                radius: 0.5,
                hole: 0.0,
                thickness: 0.2,
                teeth: 9,
            },
            Kind::Table {
                size,
                top: 0.1,
                leg: 0.12,
            },
            Kind::Bracket {
                size,
                thickness: 0.2,
            },
            Kind::Prism {
                radius: 0.5,
                top: 0.3,
                height: 1.0,
                sides: 6,
            },
            Kind::Tube {
                radius: 0.5,
                hole: 0.35,
                height: 1.0,
            },
            Kind::Rounded { size, corner: 0.1 },
            Kind::Superquad {
                size,
                up: 0.3,
                around: 2.0,
            },
            Kind::Helix {
                radius: 0.4,
                tube: 0.08,
                height: 1.1,
                turns: 3.0,
            },
            Kind::Knot {
                radius: 0.45,
                tube: 0.11,
                p: 2,
                q: 3,
            },
            Kind::Text {
                text: "Lift 7".into(),
                height: 0.6,
                depth: 0.2,
                bold: 0.16,
            },
        ];
        let solids = ["4", "6", "8", "12", "20"].map(|faces| Kind::Platonic {
            radius: 0.5,
            faces: faces.into(),
        });
        for kind in kinds.into_iter().chain(solids) {
            let shape = Shape::new(surface(&kind).unwrap());
            let volume = shape.surface.volume();
            assert!(shape.is_closed() && volume > 0.0, "{kind:?} {volume}");
            assert!(shape.surface.check().is_ok(), "{kind:?}");
            if matches!(kind, Kind::Text { .. }) {
                // The strokes of letters overlap, so only their size can be compared.
                let size = |points: &mut dyn Iterator<Item = &Vec3>| {
                    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
                    for p in points {
                        low = [0, 1, 2].map(|c| low[c].min(p[c]));
                        high = [0, 1, 2].map(|c| high[c].max(p[c]));
                    }
                    sub(high, low)
                };
                let parts = size(&mut shape.surface.parts.iter().flatten());
                let whole = size(&mut shape.surface.points.iter());
                let close = |c: usize| (parts[c] / whole[c] - 1.0).abs() < 0.1;
                assert!((0..3).all(close), "{kind:?}: {parts:?} of {whole:?}");
            } else if !shape.surface.parts.is_empty() {
                let parts = Compound::from_corners(&shape.surface.parts).unwrap();
                let filled: f32 = parts
                    .parts
                    .iter()
                    .map(|(p, _)| p.mass_properties().volume)
                    .sum();
                assert!(
                    (filled / volume - 1.0).abs() < 0.12,
                    "{kind:?}: {filled} of {volume}"
                );
            }
        }
    }
}
