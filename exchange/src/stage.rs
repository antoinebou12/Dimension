//! A scene without an owner: what every file format of this crate is written from.
//!
//! Right-handed, +Y up, meters, kilograms and seconds. Quaternions are `[x, y, z, w]` as in glTF.

/// A whole scene with its recorded motion.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stage {
    pub name: String,
    pub nodes: Vec<Node>,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub textures: Vec<Texture>,
    pub lights: Vec<Light>,
    pub camera: Option<Camera>,
    pub environment: Option<Environment>,
    pub gravity: [f32; 3],
    pub clip: Option<Clip>,
}

/// An object. Parents come before their children.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub visible: bool,
    pub mesh: Option<usize>,
    pub material: Option<usize>,
    pub light: Option<usize>,
    pub body: Option<Body>,
    pub tags: Vec<String>,
}

impl Default for Node {
    fn default() -> Self {
        Self {
            name: String::new(),
            parent: None,
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            visible: true,
            mesh: None,
            material: None,
            light: None,
            body: None,
            tags: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub name: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
}

/// Metal and roughness, as in glTF. Colors are linear, and textures are indices.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub clearcoat: f32,
    pub uv_scale: [f32; 2],
    pub base_map: Option<usize>,
    pub normal_map: Option<usize>,
    pub orm_map: Option<usize>,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: String::new(),
            base_color: [0.8, 0.8, 0.8, 1.0],
            metallic: 0.0,
            roughness: 0.55,
            emissive: [0.0; 3],
            clearcoat: 0.0,
            uv_scale: [1.0; 2],
            base_map: None,
            normal_map: None,
            orm_map: None,
        }
    }
}

/// RGBA with 8 bits per channel, row by row from the top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Texture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightKind {
    Sun,
    Point,
    /// Inner and outer half angle in radians.
    Spot {
        inner: f32,
        outer: f32,
    },
}

/// Shines along -Z of its node.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub kind: LightKind,
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub position: [f32; 3],
    pub target: [f32; 3],
    /// Height of the picture in radians.
    pub fov: f32,
}

/// Surrounding light, as linear RGB in rows from the top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Environment {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<f32>,
    pub intensity: f32,
    pub turn: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Plane,
    Box { half: [f32; 3] },
    Sphere { radius: f32 },
    Capsule { radius: f32, half_height: f32 },
    Hull,
    Soft,
    Fluid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub shape: Shape,
    pub dynamic: bool,
    pub mass: f32,
    pub friction: f32,
    pub restitution: f32,
    pub velocity: [f32; 3],
}

/// Recorded motion. Each list of a track is empty or has one entry per time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
    pub name: String,
    /// Rising times in seconds.
    pub times: Vec<f32>,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub node: usize,
    pub translations: Vec<[f32; 3]>,
    pub rotations: Vec<[f32; 4]>,
    pub visible: Vec<bool>,
    /// All corners of the mesh at each time, for soft bodies.
    pub positions: Vec<Vec<[f32; 3]>>,
}
