//! Surfaces of the shapes in the catalog, closed and centered, with the convex parts that the hollow
//! ones collide as. Texture coordinates are in meters, so a pattern has the same size everywhere.

use super::document::Kind;
use super::shape::{Surface, Uvs, bounds_of};
use crate::viewport::math::{Vec3, scale, sub};
use algorithms::shapes::fast_voxels::{FastVoxelGrid, VoxelOp};
use geometry::{TriMesh, csg_union};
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
        ];
        for kind in kinds {
            let shape = Shape::new(surface(&kind).unwrap());
            let volume = shape.surface.volume();
            assert!(shape.is_closed() && volume > 0.0, "{kind:?} {volume}");
            assert!(shape.surface.check().is_ok(), "{kind:?}");
            if !shape.surface.parts.is_empty() {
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
