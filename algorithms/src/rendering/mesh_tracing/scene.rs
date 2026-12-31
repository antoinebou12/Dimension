//! What a caller hands to the tracer.

use crate::rendering::float3::F3;
use crate::rendering::sky::Sky;
use std::fmt;

/// Metal and roughness material, as in glTF. Colors are linear.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceMaterial {
    /// Color and opacity.
    pub base_color: [f32; 4],
    /// 0 for plastic, 1 for metal.
    pub metallic: f32,
    /// 0 for a mirror, 1 for chalk.
    pub roughness: f32,
    /// Light that the surface sends out.
    pub emissive: [f32; 3],
    /// Strength of a clear coat.
    pub clearcoat: f32,
    /// Roughness of the clear coat.
    pub clearcoat_roughness: f32,
    /// Share of the light below the surface that goes through instead of coming back: 1 for glass.
    pub transmission: f32,
    /// Index of refraction, from 1.01 to 4. Glass and plastic have 1.5, water 1.33.
    pub ior: f32,
    /// Way in meters after which light inside has taken on the color, as in water or honey. With 0,
    /// the surface colors the light instead. Needs a closed mesh and transmission.
    pub clear: f32,
    /// Strength of the normal map.
    pub normal_strength: f32,
    /// Repeats of the textures along u and v.
    pub uv_scale: [f32; 2],
    /// Texture with the color in sRGB and the opacity.
    pub base_map: Option<usize>,
    /// Texture with tangent space normals, +Y up.
    pub normal_map: Option<usize>,
    /// Texture with occlusion, roughness and metal in red, green and blue. Paths find the
    /// occlusion by themselves, so that only [`Integrator::Whitted`](super::Integrator::Whitted)
    /// uses the red.
    pub orm_map: Option<usize>,
}

impl Default for TraceMaterial {
    fn default() -> Self {
        Self {
            base_color: [0.8, 0.8, 0.8, 1.0],
            metallic: 0.0,
            roughness: 0.55,
            emissive: [0.0; 3],
            clearcoat: 0.0,
            clearcoat_roughness: 0.1,
            transmission: 0.0,
            ior: 1.5,
            clear: 0.0,
            normal_strength: 1.0,
            uv_scale: [1.0; 2],
            base_map: None,
            normal_map: None,
            orm_map: None,
        }
    }
}

impl TraceMaterial {
    /// Nothing lies behind it. The alpha of a corner then belongs to the glow or to the glass.
    pub(super) fn is_solid(&self) -> bool {
        self.base_color[3] >= 1.0
    }

    /// Strength of the glow of a triangle whose corners have these alphas.
    pub(super) fn glow(&self, alphas: [f32; 3]) -> f32 {
        if self.is_solid() {
            alphas.iter().sum::<f32>() / 3.0
        } else {
            1.0
        }
    }

    /// The transmission at a corner with this alpha.
    pub(super) fn clearness(&self, alpha: f32) -> f32 {
        if self.transmission <= 0.0 {
            return 0.0;
        }
        1.0 - ((1.0 - self.transmission) * alpha).clamp(0.0, 1.0)
    }
}

/// The matrix that changes nothing.
const HERE: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Triangles to add. Empty lists of normals, texture coordinates or colors mean that there are none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceMesh<'a> {
    /// Corners.
    pub positions: &'a [[f32; 3]],
    /// Unit normals. Without them, the triangles are flat.
    pub normals: &'a [[f32; 3]],
    /// Texture coordinates, with (0, 0) at the top left.
    pub uvs: &'a [[f32; 2]],
    /// Linear colors that multiply the one of the material. The alpha scales the opacity of clear
    /// materials and of glass, and the glow of the others.
    pub colors: &'a [[f32; 4]],
    /// Three corners each, counterclockwise from outside.
    pub triangles: &'a [[u32; 3]],
    /// Columns of the matrix from the space of the mesh to the world.
    pub transform: [[f32; 4]; 4],
    /// Where the mesh is when the shutter closes, for motion blur.
    pub later: Option<TraceLater<'a>>,
}

/// A mesh at the end of the exposure. Until then, its corners move along straight lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceLater<'a> {
    /// Corners. An empty list means that only the matrix is another one.
    pub positions: &'a [[f32; 3]],
    /// Unit normals of these corners.
    pub normals: &'a [[f32; 3]],
    /// Columns of the matrix.
    pub transform: [[f32; 4]; 4],
}

impl<'a> TraceLater<'a> {
    fn of(&self, mesh: &TraceMesh<'a>) -> TraceMesh<'a> {
        let same = self.positions.is_empty();
        TraceMesh {
            positions: if same { mesh.positions } else { self.positions },
            normals: if same { mesh.normals } else { self.normals },
            transform: self.transform,
            ..*mesh
        }
    }
}

impl Default for TraceMesh<'_> {
    fn default() -> Self {
        Self {
            positions: &[],
            normals: &[],
            uvs: &[],
            colors: &[],
            triangles: &[],
            transform: HERE,
            later: None,
        }
    }
}

/// Kind of a light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TraceLightKind {
    /// Parallel light like the sun.
    Sun,
    /// Light into all directions.
    Point,
    /// A cone, with the inner and the outer half angle in radians. In between, the light falls with
    /// the square of `(cos − cos outer) / (cos inner − cos outer)`.
    Spot {
        /// Full light up to here.
        inner: f32,
        /// No light from here on.
        outer: f32,
    },
}

/// A light. The camera does not see it, but mirrors do if it has a size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceLight {
    /// The kind.
    pub kind: TraceLightKind,
    /// Place in the world.
    pub position: [f32; 3],
    /// Direction in which it shines.
    pub direction: [f32; 3],
    /// Linear color.
    pub color: [f32; 3],
    /// Irradiance of a sun, or radiant intensity of the others.
    pub intensity: f32,
    /// Distance at which it ends, or 0 for no end. The light is multiplied by
    /// `max(1 − (distance / range)⁴, 0)²`.
    pub range: f32,
    /// Half the angle of a sun in radians, or the radius of a ball in meters. 0 gives sharp shadows.
    pub size: f32,
    /// Throws shadows.
    pub casts_shadow: bool,
}

impl Default for TraceLight {
    fn default() -> Self {
        Self {
            kind: TraceLightKind::Sun,
            position: [0.0, 5.0, 0.0],
            direction: [0.0, -1.0, 0.0],
            color: [1.0; 3],
            intensity: 3.0,
            range: 0.0,
            size: 0.0047,
            casts_shadow: true,
        }
    }
}

/// Why a scene cannot be drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceError {
    /// The picture has no pixels, or too many.
    Size,
    /// A texture has no texels, or not four bytes for each one.
    Texture,
    /// There is no texture with this number.
    NoTexture(usize),
    /// There is no material with this number.
    NoMaterial(usize),
    /// The lists of a mesh do not fit together.
    Mesh(&'static str),
    /// A number is out of range, infinite or not a number.
    Number(&'static str),
}

impl fmt::Display for TraceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size => write!(f, "the picture is empty or too large"),
            Self::Texture => write!(f, "the size of a texture does not fit its pixels"),
            Self::NoTexture(i) => write!(f, "there is no texture {i}"),
            Self::NoMaterial(i) => write!(f, "there is no material {i}"),
            Self::Mesh(what) => write!(f, "a mesh is wrong: {what}"),
            Self::Number(what) => write!(f, "this number is wrong: {what}"),
        }
    }
}

impl std::error::Error for TraceError {}

pub(super) struct Texture {
    pub width: usize,
    pub height: usize,
    pub texels: Vec<[u8; 4]>,
}

pub(super) struct Surroundings {
    pub sky: Sky,
    pub strength: f32,
    pub turn: f32,
}

/// Everything that light can meet. All meshes are moved to their place in the world.
#[derive(Default)]
pub struct TraceScene {
    pub(super) textures: Vec<Texture>,
    pub(super) materials: Vec<TraceMaterial>,
    pub(super) points: Vec<F3>,
    pub(super) normals: Vec<F3>,
    /// How far each corner and its normal move while the shutter is open. The list may end early,
    /// because the other corners stay where they are.
    pub(super) moves: Vec<[F3; 2]>,
    pub(super) uvs: Vec<[f32; 2]>,
    pub(super) colors: Vec<[f32; 4]>,
    pub(super) corners: Vec<[u32; 3]>,
    /// Material of each triangle.
    pub(super) owners: Vec<u32>,
    pub(super) lights: Vec<TraceLight>,
    pub(super) surroundings: Option<Surroundings>,
}

/// Puts the corners and the normals of a mesh into the world. True if its matrix mirrors.
fn place(mesh: &TraceMesh<'_>, points: &mut Vec<F3>, normals: &mut Vec<F3>) -> bool {
    let [x, y, z, place] = mesh.transform.map(|[x, y, z, _]| F3 { x, y, z });
    // Normals need the cofactors, which stay right when the scale differs along the axes.
    let (nx, ny, nz) = (y.cross(z), z.cross(x), x.cross(y));
    let flips = x.dot(nx) < 0.0;
    let there = |[a, b, c]: &[f32; 3]| x * *a + y * *b + z * *c + place;
    points.extend(mesh.positions.iter().map(there));
    if mesh.normals.is_empty() {
        normals.resize(points.len(), F3::ZERO);
    } else {
        let sign = if flips { -1.0 } else { 1.0 };
        let turned =
            |[a, b, c]: &[f32; 3]| ((nx * *a + ny * *b + nz * *c) * sign).unit_or(F3::ZERO);
        normals.extend(mesh.normals.iter().map(turned));
    }
    flips
}

fn check(good: bool, what: &'static str) -> Result<(), TraceError> {
    good.then_some(()).ok_or(TraceError::Number(what))
}

impl TraceScene {
    /// Nothing but darkness.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a picture with four bytes per texel, row by row from the top, and returns its number.
    pub fn add_texture(
        &mut self,
        width: usize,
        height: usize,
        rgba: &[u8],
    ) -> Result<usize, TraceError> {
        if width == 0
            || height == 0
            || rgba.len() / 4 / width != height
            || !rgba.len().is_multiple_of(4 * width)
        {
            return Err(TraceError::Texture);
        }
        self.textures.push(Texture {
            width,
            height,
            texels: rgba.as_chunks().0.to_vec(),
        });
        Ok(self.textures.len() - 1)
    }

    /// Adds a material and returns its number.
    pub fn add_material(&mut self, material: TraceMaterial) -> Result<usize, TraceError> {
        let m = &material;
        let shares = [
            m.metallic,
            m.roughness,
            m.clearcoat,
            m.clearcoat_roughness,
            m.transmission,
            m.base_color[3],
        ];
        check(
            shares.iter().all(|v| (0.0..=1.0).contains(v)),
            "the shares of a material go from 0 to 1",
        )?;
        check(
            m.base_color.iter().all(|v| (0.0..=1.0).contains(v)),
            "a surface sends back between none and all of the light",
        )?;
        check(
            m.emissive.iter().all(|v| (0.0..=1e9).contains(v)),
            "the light of a material",
        )?;
        check((1.01..=4.0).contains(&m.ior), "the index of refraction")?;
        check((0.0..=1e9).contains(&m.clear), "the clearness")?;
        check(
            m.normal_strength.is_finite() && m.uv_scale.iter().all(|v| v.is_finite()),
            "the maps of a material",
        )?;
        for map in [m.base_map, m.normal_map, m.orm_map].into_iter().flatten() {
            if map >= self.textures.len() {
                return Err(TraceError::NoTexture(map));
            }
        }
        self.materials.push(material);
        Ok(self.materials.len() - 1)
    }

    /// Adds a mesh with one of the materials.
    pub fn add_mesh(&mut self, mesh: &TraceMesh<'_>, material: usize) -> Result<(), TraceError> {
        if material >= self.materials.len() {
            return Err(TraceError::NoMaterial(material));
        }
        let count = mesh.positions.len();
        for (length, what) in [
            (mesh.normals.len(), "one normal per corner"),
            (mesh.uvs.len(), "one texture coordinate per corner"),
            (mesh.colors.len(), "one color per corner"),
        ] {
            if length != 0 && length != count {
                return Err(TraceError::Mesh(what));
            }
        }
        let end = mesh.later.map(|later| later.of(mesh));
        if end.is_some_and(|e| e.positions.len() != count || ![0, count].contains(&e.normals.len()))
        {
            return Err(TraceError::Mesh(
                "as many corners when the shutter closes as when it opens",
            ));
        }
        if mesh
            .triangles
            .iter()
            .flatten()
            .any(|i| *i as usize >= count)
        {
            return Err(TraceError::Mesh(
                "a triangle has a corner that does not exist",
            ));
        }
        let first = u32::try_from(self.points.len() + count)
            .map(|end| end - count as u32)
            .map_err(|_| TraceError::Mesh("too many corners"))?;
        let start = self.points.len();
        let flips = place(mesh, &mut self.points, &mut self.normals);
        let mut good = self.points[start..].iter().all(|p| p.is_finite());
        if let Some(end) = end {
            let (mut points, mut normals) = (Vec::new(), Vec::new());
            place(&end, &mut points, &mut normals);
            good &= points.iter().all(|p| p.is_finite());
            let old = self.points[start..].iter().zip(&self.normals[start..]);
            let new = points.into_iter().zip(normals);
            self.moves.resize(start, [F3::ZERO; 2]);
            let way = |((p, n), (q, m)): ((&F3, &F3), (F3, F3))| [q - *p, m - *n];
            self.moves.extend(old.zip(new).map(way));
        }
        if !good {
            self.points.truncate(start);
            self.normals.truncate(start);
            self.moves.truncate(start);
            return Err(TraceError::Number("the place of a corner"));
        }
        self.uvs.extend(
            mesh.uvs
                .iter()
                .map(|uv| uv.map(|v| if v.is_finite() { v } else { 0.0 })),
        );
        self.uvs.resize(start + count, [0.0; 2]);
        self.colors.extend_from_slice(mesh.colors);
        self.colors.resize(start + count, [1.0; 4]);
        self.corners.extend(mesh.triangles.iter().map(|[a, b, c]| {
            // A mirrored mesh keeps its outside.
            let [b, c] = if flips { [c, b] } else { [b, c] };
            [first + a, first + b, first + c]
        }));
        self.owners.resize(self.corners.len(), material as u32);
        Ok(())
    }

    /// Adds a light.
    pub fn add_light(&mut self, light: TraceLight) -> Result<(), TraceError> {
        let numbers = [light.intensity, light.range, light.size];
        check(
            numbers
                .iter()
                .chain(&light.color)
                .all(|v| (0.0..=1e12).contains(v)),
            "a light has a strength, a range and a size from 0",
        )?;
        check(F3::from(light.position).is_finite(), "the place of a light")?;
        let length = F3::from(light.direction).length();
        check(
            length > 1e-6 && length.is_finite() || light.kind == TraceLightKind::Point,
            "the direction of a light",
        )?;
        if let TraceLightKind::Spot { inner, outer } = light.kind {
            check(
                inner >= 0.0 && inner <= outer && outer <= std::f32::consts::PI,
                "the angles of a spot",
            )?;
        }
        check(
            light.kind != TraceLightKind::Sun || light.size < 0.5,
            "the size of the sun",
        )?;
        self.lights.push(light);
        Ok(())
    }

    /// Puts a sky around the scene. `turn` turns it around +Y, counterclockwise from above.
    pub fn set_sky(&mut self, sky: &Sky, strength: f32, turn: f32) -> Result<(), TraceError> {
        check((0.0..=1e9).contains(&strength), "the strength of the sky")?;
        check(turn.is_finite(), "the turn of the sky")?;
        self.surroundings = Some(Surroundings {
            sky: sky.clone(),
            strength,
            turn,
        });
        Ok(())
    }

    /// Triangles in the scene.
    #[must_use]
    pub fn triangles(&self) -> usize {
        self.corners.len()
    }
}
