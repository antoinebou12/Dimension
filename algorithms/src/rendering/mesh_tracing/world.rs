//! The scene, ready for rays: the tree, the lights, and the material at each point.

use super::bvh::{Bvh, Hit, Ray};
use super::lights::{Dome, Lamp, Lights, Way};
use super::scene::{Texture, TraceMaterial, TraceScene};
use super::surface::{FOCUSED, Recipe, Surface, faded, fading, fresnel};
use crate::rendering::float3::{F3, f3};
use crate::rendering::tone::from_srgb;

pub(super) struct World {
    points: Vec<F3>,
    normals: Vec<F3>,
    /// How points and normals move while the shutter is open, or nothing.
    moves: Vec<[F3; 2]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    corners: Vec<[u32; 3]>,
    owners: Vec<u32>,
    materials: Vec<TraceMaterial>,
    textures: Vec<Texture>,
    linear: [f32; 256],
    /// Some surface lets light through without bending it.
    holes: bool,
    /// Some surface is glass.
    glass: bool,
    bvh: Bvh,
    pub lights: Lights,
}

impl Texture {
    /// Mixes the four nearest texels. The picture repeats.
    #[inline]
    fn at(&self, [u, v]: [f32; 2], value: impl Fn(u8) -> f32) -> [f32; 4] {
        let (x, y) = (
            (u - u.floor()) * self.width as f32 - 0.5,
            (v - v.floor()) * self.height as f32 - 0.5,
        );
        let (left, top) = (x.floor(), y.floor());
        let (a, b) = (x - left, y - top);
        let wrap = |i: f32, size: usize| (i as i32).rem_euclid(size as i32) as usize;
        let columns = [wrap(left, self.width), wrap(left + 1.0, self.width)];
        let rows = [wrap(top, self.height), wrap(top + 1.0, self.height)];
        let mut sum = [0.0; 4];
        for (y, down) in rows.into_iter().zip([1.0 - b, b]) {
            for (x, across) in columns.into_iter().zip([1.0 - a, a]) {
                let texel = self.texels[y * self.width + x];
                let part = down * across;
                for (sum, byte) in sum.iter_mut().zip(&texel[..3]) {
                    *sum += part * value(*byte);
                }
                sum[3] += part * f32::from(texel[3]) * (1.0 / 255.0);
            }
        }
        sum
    }
}

#[inline]
fn plain(byte: u8) -> f32 {
    f32::from(byte) * (1.0 / 255.0)
}

/// Moves a start away from its surface, by more where the numbers are coarser.
///
/// C. Wächter and N. Binder, *A Fast and Robust Method for Avoiding Self-Intersection*, 2019.
#[inline]
pub(super) fn off(point: F3, normal: F3) -> F3 {
    let move_by = |p: f32, n: f32| {
        if p.abs() < 1.0 / 32.0 {
            p + n * (1.0 / 65_536.0)
        } else {
            let steps = (256.0 * n) as i32;
            let steps = if p < 0.0 { -steps } else { steps };
            f32::from_bits((p.to_bits() as i32).wrapping_add(steps) as u32)
        }
    };
    f3(
        move_by(point.x, normal.x),
        move_by(point.y, normal.y),
        move_by(point.z, normal.z),
    )
}

impl World {
    pub fn new(mut scene: TraceScene, sky_by_brightness: bool) -> Self {
        if !scene.moves.is_empty() {
            scene.moves.resize(scene.points.len(), [F3::ZERO; 2]);
        }
        let shining = scene.lights.iter().filter(|l| l.intensity > 0.0);
        let mut lamps: Vec<Lamp> = shining.map(Lamp::new).collect();
        let dome = scene
            .surroundings
            .filter(|s| s.strength > 0.0)
            .map(|around| {
                let (dome, sun) = Dome::new(around, sky_by_brightness);
                lamps.extend(sun);
                dome
            });
        let mut lights = Lights::new(dome, lamps);
        for (corners, owner) in scene.corners.iter().zip(&scene.owners) {
            let material = &scene.materials[*owner as usize];
            let alphas = corners.map(|i| scene.colors[i as usize][3]);
            let light = F3::from(material.emissive) * material.glow(alphas);
            if light.largest() > 0.0 {
                lights.add_glow(corners.map(|i| scene.points[i as usize]), light);
            }
        }
        let glass = scene.materials.iter().any(|m| m.transmission > 0.0);
        let holes = scene.materials.iter().any(|m| !m.is_solid())
            || scene
                .materials
                .iter()
                .filter_map(|m| m.base_map)
                .any(|map| scene.textures[map].texels.iter().any(|t| t[3] < 255));
        Self {
            bvh: Bvh::new(&scene.points, &scene.corners, &scene.moves),
            moves: scene.moves,
            points: scene.points,
            normals: scene.normals,
            uvs: scene.uvs,
            colors: scene.colors,
            corners: scene.corners,
            owners: scene.owners,
            materials: scene.materials,
            textures: scene.textures,
            linear: std::array::from_fn(|i| from_srgb(i as f32 / 255.0)),
            holes,
            glass,
            lights,
        }
    }

    /// Half the diagonal of the box around all triangles.
    pub fn radius(&self) -> f32 {
        let [low, high] = self.bvh.bounds();
        0.5 * (high - low).length()
    }

    pub fn is_moving(&self) -> bool {
        !self.moves.is_empty()
    }

    /// Material of a triangle.
    pub fn owner(&self, hit: &Hit) -> u32 {
        self.owners[hit.triangle as usize]
    }

    /// Triangles that may bend light into patterns, with their areas.
    pub fn focusing(&self) -> impl Iterator<Item = (u32, f32)> {
        // A texture only lowers the numbers of a material.
        let bends = |m: &TraceMaterial| {
            (m.roughness <= FOCUSED || m.orm_map.is_some())
                && (m.metallic > 0.5 || m.transmission > 0.0)
        };
        let owners = self.owners.iter().enumerate();
        let mine = owners.filter(move |(_, owner)| bends(&self.materials[**owner as usize]));
        mine.map(|(i, _)| {
            let [a, b, c] = self.corners_at(self.corners[i], 0.0);
            (i as u32, 0.5 * (b - a).cross(c - a).length())
        })
    }

    /// The point of a hit, and the area of its triangle.
    pub fn spot(&self, hit: &Hit, time: f32) -> (F3, f32) {
        let [a, b, c] = self.corners_at(self.corners[hit.triangle as usize], time);
        let sides = [b - a, c - a];
        (
            a + sides[0] * hit.u + sides[1] * hit.v,
            0.5 * sides[0].cross(sides[1]).length(),
        )
    }

    #[inline]
    pub fn closest(&self, ray: &Ray, limit: f32) -> Option<Hit> {
        self.bvh.closest(ray, limit)
    }

    #[inline]
    fn corners_at(&self, corners: [u32; 3], time: f32) -> [F3; 3] {
        corners.map(|i| {
            let point = self.points[i as usize];
            match self.moves.get(i as usize) {
                Some([way, _]) => point + *way * time,
                None => point,
            }
        })
    }

    #[inline]
    fn uv(&self, corners: [u32; 3], weights: [f32; 3], scale: [f32; 2]) -> [f32; 2] {
        let [a, b, c] = corners.map(|i| self.uvs[i as usize]);
        [0, 1].map(|k| scale[k] * (a[k] * weights[0] + b[k] * weights[1] + c[k] * weights[2]))
    }

    fn opacity(&self, hit: &Hit) -> f32 {
        let material = &self.materials[self.owners[hit.triangle as usize] as usize];
        let corners = self.corners[hit.triangle as usize];
        let weights = [1.0 - hit.u - hit.v, hit.u, hit.v];
        let own = corners.map(|i| self.colors[i as usize][3]);
        let mixed = own[0] * weights[0] + own[1] * weights[1] + own[2] * weights[2];
        let mut opacity = material.base_color[3];
        if !material.is_solid() {
            opacity *= mixed;
        }
        if let Some(map) = material.base_map {
            opacity *=
                self.textures[map].at(self.uv(corners, weights, material.uv_scale), plain)[3];
        }
        opacity
    }

    /// Share of the light that arrives along a ray to a lamp. With `through`, glass lets it pass
    /// without a bend.
    #[inline]
    pub fn free(&self, ray: &Ray, way: &Way, through: bool) -> F3 {
        if !way.casts_shadow {
            return F3::ONE;
        }
        let through = through && self.glass;
        let mut left = F3::ONE;
        // Rate times the way inside, which is the sum of all exits minus all entries.
        let mut faded_by = F3::ZERO;
        let blocked = self.bvh.blocked(ray, way.distance, |hit| {
            if !self.holes && !through {
                return true;
            }
            let opacity = self.opacity(&hit);
            let glass = if through { self.clearness(&hit) } else { 0.0 };
            if glass <= 0.0 {
                left = left * (1.0 - opacity);
                return left.largest() < 1e-3;
            }
            let triangle = hit.triangle as usize;
            let material = &self.materials[self.owners[triangle] as usize];
            let [a, b, c] = self.corners[triangle].map(|i| self.points[i as usize]);
            let cos = (b - a)
                .cross(c - a)
                .unit_or(ray.direction)
                .dot(ray.direction);
            let [r, g, b, _] = material.base_color;
            let mut passes = F3::ONE * (glass * (1.0 - fresnel(cos.abs(), 1.0 / material.ior)));
            if material.clear > 0.0 {
                let way = hit.distance.copysign(cos);
                faded_by += fading(f3(r, g, b), material.clear) * way;
            } else {
                passes = passes * f3(r.sqrt(), g.sqrt(), b.sqrt());
            }
            left = left * (F3::ONE * (1.0 - opacity) + passes * opacity);
            left.largest() < 1e-3
        });
        if blocked {
            F3::ZERO
        } else {
            left * faded(faded_by, 1.0)
        }
    }

    /// Share of the light below the surface that goes through.
    fn clearness(&self, hit: &Hit) -> f32 {
        let material = &self.materials[self.owners[hit.triangle as usize] as usize];
        let own = self.alphas(self.corners[hit.triangle as usize]);
        let mixed = own[0] * (1.0 - hit.u - hit.v) + own[1] * hit.u + own[2] * hit.v;
        material.clearness(mixed) * (1.0 - material.metallic)
    }

    fn alphas(&self, corners: [u32; 3]) -> [f32; 3] {
        corners.map(|i| self.colors[i as usize][3])
    }

    /// Whether something is closer than `limit`.
    pub fn is_near(&self, ray: &Ray, limit: f32) -> bool {
        self.bvh
            .blocked(ray, limit, |hit| !self.holes || self.opacity(&hit) > 0.5)
    }

    /// The material at a point, with all of its textures.
    pub fn surface(&self, ray: &Ray, hit: &Hit) -> Surface {
        let triangle = hit.triangle as usize;
        let corners = self.corners[triangle];
        let material = &self.materials[self.owners[triangle] as usize];
        let weights = [1.0 - hit.u - hit.v, hit.u, hit.v];
        let points = self.corners_at(corners, ray.time);
        let sides = [points[1] - points[0], points[2] - points[0]];
        let point = points[0] + sides[0] * hit.u + sides[1] * hit.v;
        let toward = -ray.direction;
        let outside = sides[0].cross(sides[1]).unit_or(toward);
        let inside = outside.dot(toward) < 0.0;

        let mut normals = corners.map(|i| self.normals[i as usize]);
        if !self.moves.is_empty() {
            for (normal, i) in normals.iter_mut().zip(corners) {
                *normal = (*normal + self.moves[i as usize][1] * ray.time).unit_or(*normal);
            }
        }
        let smooth = normals[0] * weights[0] + normals[1] * weights[1] + normals[2] * weights[2];
        let mut normal = smooth.unit_or(outside);
        if normal.dot(outside) < 0.0 {
            normal = -normal;
        }
        // The point on the round surface that the flat triangle stands for: J. Hanika, *Hacking the
        // Shadow Terminator*, 2021.
        let mut above = point;
        if !inside {
            for i in 0..3 {
                let below = (point - points[i]).dot(normals[i]).min(0.0);
                above += normals[i] * (-below * weights[i]);
            }
        }

        let uv = self.uv(corners, weights, material.uv_scale);
        let mut color = [0.0; 4];
        for (corner, weight) in corners.iter().zip(weights) {
            for (sum, part) in color.iter_mut().zip(self.colors[*corner as usize]) {
                *sum += part * weight;
            }
        }
        let own = color[3];
        if material.is_solid() {
            color[3] = 1.0;
        }
        for (color, own) in color.iter_mut().zip(material.base_color) {
            *color *= own;
        }
        if let Some(map) = material.base_map {
            let texel = self.textures[map].at(uv, |byte| self.linear[usize::from(byte)]);
            for (color, texel) in color.iter_mut().zip(texel) {
                *color *= texel;
            }
        }
        let [mut occlusion, mut roughness, mut metallic] =
            [1.0, material.roughness, material.metallic];
        if let Some(map) = material.orm_map {
            let texel = self.textures[map].at(uv, plain);
            occlusion = texel[0];
            roughness *= texel[1];
            metallic *= texel[2];
        }
        if let Some(map) = material.normal_map {
            let [a, b, c] = corners.map(|i| self.uvs[i as usize]);
            let ([u1, v1], [u2, v2]) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
            let area = u1 * v2 - u2 * v1;
            if area.abs() > 1e-20 {
                let along = (sides[0] * v2 - sides[1] * v1) * area.signum();
                // The picture has its top at v = 0, so its up is against v.
                let up = (sides[0] * u2 - sides[1] * u1) * area.signum();
                let along = (along - normal * normal.dot(along)).unit_or(F3::ZERO);
                let up = up - normal * normal.dot(up);
                let up = (up - along * along.dot(up)).unit_or(F3::ZERO);
                let [x, y, z, _] = self.textures[map].at(uv, |b| f32::from(b) / 127.5 - 1.0);
                let bent = (along * x + up * y) * material.normal_strength + normal * z;
                normal = bent.unit_or(normal);
            }
        }
        let mut flat = outside;
        if inside {
            (flat, normal) = (-flat, -normal);
        }
        // A normal that points away from the eye would have no light at all.
        let facing = normal.dot(toward);
        if facing < 0.01 {
            normal = (normal + toward * (0.02 - facing)).unit();
        }
        Surface::new(Recipe {
            point,
            above,
            flat,
            normal,
            toward,
            color: f3(color[0], color[1], color[2]).min(F3::ONE),
            opacity: color[3],
            emission: F3::from(material.emissive) * material.glow(self.alphas(corners)),
            metallic,
            roughness,
            occlusion,
            coat: material.clearcoat,
            coat_roughness: material.clearcoat_roughness,
            transmission: material.clearness(own),
            ior: material.ior,
            clear: material.clear,
            inside,
        })
    }
}
