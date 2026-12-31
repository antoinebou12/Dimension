//! What the renderer gets: vertices with normals, tangents and texture coordinates.

use super::document::{Uv, UvMethod};
use super::shape::{Form, Key, Surface, Uvs};
use crate::viewport::math::{Vec3, X, add, beside, cross, dot, length, scale, sub, unit};
use geometry::uv::{Projection, Unwrap, project, unwrap};
use render::studio::{MeshData, MeshVertex};

/// Around points with more triangles than this, normals are collected in a few groups.
const CROWDED: usize = 48;

pub fn look_key(form: &Form, uv: &Uv) -> u64 {
    let mut key = Key::new();
    key.add(form.key);
    key.add(uv.method as u64);
    key.number(uv.smooth);
    if uv.method == UvMethod::Charts {
        key.number(uv.angle);
        key.number(uv.padding);
    }
    key.done()
}

/// Texture coordinates of each triangle with the given method. In charts, the whole surface lies in
/// one square. The other ones count in meters.
pub fn map_uvs(surface: &Surface, uv: &Uv) -> Result<Vec<Uvs>, String> {
    if uv.method == UvMethod::Own {
        let mut own = Surface {
            points: surface.points.clone(),
            triangles: surface.triangles.clone(),
            uvs: surface.uvs.clone(),
            ..Surface::default()
        };
        own.fill_uvs();
        return Ok(own.uvs);
    }
    let mesh = surface.to_mesh();
    let map = match uv.method {
        UvMethod::Charts => unwrap(
            &mesh,
            &Unwrap {
                max_angle: uv.angle.to_radians(),
                padding: uv.padding,
            },
        ),
        UvMethod::Box => project(&mesh, Projection::Box),
        UvMethod::Planar => project(&mesh, Projection::Planar([0.0, 1.0, 0.0])),
        UvMethod::Cylinder => project(&mesh, Projection::Cylinder),
        UvMethod::Sphere | UvMethod::Own => project(&mesh, Projection::Sphere),
    }
    .map_err(|e| e.to_string())?;
    Ok(map
        .triangles
        .iter()
        .map(|t| t.map(|i| map.uvs[i as usize]))
        .collect())
}

/// Like [`map_uvs`], but a mesh that cannot be laid flat keeps the coordinates that it has.
pub fn uvs(surface: &Surface, uv: &Uv) -> Vec<Uvs> {
    map_uvs(surface, uv).unwrap_or_else(|_| {
        let own = Uv {
            method: UvMethod::Own,
            ..*uv
        };
        map_uvs(surface, &own).unwrap_or_default()
    })
}

pub fn build(surface: &Surface, uv: &Uv, uvs: &[Uvs]) -> MeshData {
    let smooth = surface.normals.len() == surface.triangles.len();
    let normals = if smooth {
        surface.normals.clone()
    } else {
        normals(surface, uv.smooth)
    };
    let shade = |t: usize, corner: usize| {
        let cut = cut_shade(surface.cut.get(t).copied().unwrap_or(false));
        surface.tones.get(t).map_or(cut, |tones| {
            let c = tones[corner];
            [cut[0] * c[0], cut[1] * c[1], cut[2] * c[2], cut[3]]
        })
    };
    assemble(&surface.points, &surface.triangles, uvs, &normals, shade)
}

/// Faces that a cut made are a little darker.
pub fn cut_shade(is_cut: bool) -> [f32; 4] {
    let v = if is_cut { 0.86 } else { 1.0 };
    [v, v, v, 1.0]
}

/// Splits points where the normal, the texture coordinates or the color differ. `shade` gives the
/// color of a triangle at one of its corners.
pub fn assemble(
    points: &[Vec3],
    triangles: &[[u32; 3]],
    uvs: &[Uvs],
    normals: &[[Vec3; 3]],
    shade: impl Fn(usize, usize) -> [f32; 4],
) -> MeshData {
    const NONE: u32 = u32::MAX;
    let mut first = vec![NONE; points.len()];
    let mut next: Vec<u32> = Vec::with_capacity(points.len() * 5 / 4);
    let mut data = MeshData {
        vertices: Vec::with_capacity(points.len() * 5 / 4),
        indices: Vec::with_capacity(3 * triangles.len()),
    };
    for (t, triangle) in triangles.iter().enumerate() {
        for k in 0..3 {
            let place = triangle[k] as usize;
            let color = shade(t, k);
            let (uv, normal) = (uvs[t][k], normals[t][k]);
            let same = |v: &MeshVertex| {
                v.uv == uv
                    && v.color == color
                    && dot(sub(v.normal, normal), sub(v.normal, normal)) < 1e-8
            };
            let mut at = first[place];
            while at != NONE && !same(&data.vertices[at as usize]) {
                at = next[at as usize];
            }
            if at == NONE {
                at = data.vertices.len() as u32;
                data.vertices.push(MeshVertex {
                    position: points[place],
                    normal,
                    tangent: [0.0; 4],
                    uv,
                    color,
                });
                next.push(first[place]);
                first[place] = at;
            }
            data.indices.push(at);
        }
    }
    tangents(&mut data);
    data
}

fn tangents(data: &mut MeshData) {
    let mut along = vec![[0.0_f32; 3]; data.vertices.len()];
    let mut up = along.clone();
    for t in data.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| data.vertices[i as usize]);
        let (e, f) = (sub(b.position, a.position), sub(c.position, a.position));
        let (du, dv) = (
            [b.uv[0] - a.uv[0], c.uv[0] - a.uv[0]],
            [b.uv[1] - a.uv[1], c.uv[1] - a.uv[1]],
        );
        let area = du[0] * dv[1] - du[1] * dv[0];
        if area.abs() < 1e-12 {
            continue;
        }
        let sign = area.signum();
        let u = scale(sub(scale(e, dv[1]), scale(f, dv[0])), sign);
        let v = scale(sub(scale(f, du[0]), scale(e, du[1])), sign);
        for i in t {
            along[*i as usize] = add(along[*i as usize], u);
            up[*i as usize] = add(up[*i as usize], v);
        }
    }
    for (vertex, (u, v)) in data.vertices.iter_mut().zip(along.iter().zip(&up)) {
        let n = vertex.normal;
        let flat = sub(*u, scale(n, dot(*u, n)));
        let tangent = unit(flat).unwrap_or_else(|| beside(n).0);
        // glTF: the bitangent is cross(normal, tangent) times w, and v grows downward.
        let w = if dot(cross(n, tangent), *v) < 0.0 {
            -1.0
        } else {
            1.0
        };
        vertex.tangent = [tangent[0], tangent[1], tangent[2], w];
    }
}

/// Normals per corner: smooth where neighbors meet at less than `angle` degrees.
pub fn normals(surface: &Surface, angle: f32) -> Vec<[Vec3; 3]> {
    let limit = angle.to_radians().cos();
    let mut faces = Vec::with_capacity(surface.triangles.len());
    let mut starts = vec![0_u32; surface.points.len() + 1];
    for (t, triangle) in surface.triangles.iter().enumerate() {
        let [a, b, c] = surface.corners(t);
        faces.push(unit(cross(sub(b, a), sub(c, a))).unwrap_or([0.0; 3]));
        triangle.iter().for_each(|i| starts[*i as usize + 1] += 1);
    }
    for i in 0..surface.points.len() {
        starts[i + 1] += starts[i];
    }
    let mut fill = starts.clone();
    // Triangle and the angle that it has at this point.
    let mut around = vec![(0_u32, 0.0_f32); 3 * surface.triangles.len()];
    for (t, triangle) in surface.triangles.iter().enumerate() {
        let p = surface.corners(t);
        for k in 0..3 {
            let (e, f) = (sub(p[(k + 1) % 3], p[k]), sub(p[(k + 2) % 3], p[k]));
            let share = length(cross(e, f)).atan2(dot(e, f));
            let slot = &mut fill[triangle[k] as usize];
            around[*slot as usize] = (t as u32, share);
            *slot += 1;
        }
    }
    let cut = |t: usize| surface.cut.get(t).copied().unwrap_or(false);
    let mut out = vec![[[0.0; 3]; 3]; surface.triangles.len()];
    let mut groups: Vec<(Vec3, Vec3, bool)> = Vec::new();
    for (i, ends) in starts.windows(2).enumerate() {
        let ring = &around[ends[0] as usize..ends[1] as usize];
        let crowded = ring.len() > CROWDED;
        if crowded {
            groups.clear();
            for (t, share) in ring {
                let (n, of_cut) = (faces[*t as usize], cut(*t as usize));
                match groups
                    .iter_mut()
                    .find(|g| g.2 == of_cut && dot(g.0, n) >= limit)
                {
                    Some(group) => group.1 = add(group.1, scale(n, *share)),
                    None => groups.push((n, scale(n, *share), of_cut)),
                }
            }
        }
        for (t, _) in ring {
            let (own, of_cut) = (faces[*t as usize], cut(*t as usize));
            let sum = if crowded {
                let mine = groups
                    .iter()
                    .find(|g| g.2 == of_cut && dot(g.0, own) >= limit);
                mine.map_or(own, |g| g.1)
            } else {
                let near = ring.iter().filter(|(o, _)| {
                    cut(*o as usize) == of_cut && dot(faces[*o as usize], own) >= limit
                });
                near.fold([0.0; 3], |s, (o, share)| {
                    add(s, scale(faces[*o as usize], *share))
                })
            };
            let normal = unit(sum).or_else(|| unit(own)).unwrap_or(X);
            for k in 0..3 {
                if surface.triangles[*t as usize][k] as usize == i {
                    out[*t as usize][k] = normal;
                }
            }
        }
    }
    out
}
