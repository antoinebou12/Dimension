//! What the studio renderer draws. Plain data, so that it is easy to build and to test.

use crate::pod;

/// Graphics interface to draw with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BackendKind {
    /// WebGPU if the browser has it, else WebGL2. Vulkan, Metal or DX12 on a desktop.
    #[default]
    Auto,
    /// WebGPU only.
    WebGpu,
    /// WebGL2 only.
    WebGl2,
}

/// Corner of a triangle.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeshVertex {
    /// Place in the space of the mesh.
    pub position: [f32; 3],
    /// Unit normal.
    pub normal: [f32; 3],
    /// Unit tangent along u, and the sign of the bitangent.
    pub tangent: [f32; 4],
    /// Texture coordinates.
    pub uv: [f32; 2],
    /// Linear color that multiplies the one of the material. The alpha scales the opacity of clear
    /// materials, and the glow of the others.
    pub color: [f32; 4],
}
pod!(MeshVertex: position, normal, tangent, uv, color);

/// Triangles to upload.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    /// Corners.
    pub vertices: Vec<MeshVertex>,
    /// Three indices per triangle.
    pub indices: Vec<u32>,
}

/// An uploaded mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MeshId(pub u32);

/// An uploaded texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureId(pub u32);

/// Metal and roughness material, as in glTF. Colors are linear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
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
    /// Strength of the normal map.
    pub normal_strength: f32,
    /// How strongly light bends inside: 1 for not at all, 1.33 for water, 1.5 for glass. Only counts
    /// where the opacity is below 1.
    pub refraction: f32,
    /// Way in meters after which light inside has taken on the color, as in water, honey or colored
    /// glass. With 0, the way does not matter. Needs a closed mesh and an opacity below 1.
    pub clear: f32,
    /// Repeats of the textures along u and v.
    pub uv_scale: [f32; 2],
    /// sRGB color map.
    pub base_map: Option<TextureId>,
    /// Tangent space normals, with +Y up. The alpha is the height, see [`Self::relief`].
    pub normal_map: Option<TextureId>,
    /// Occlusion, roughness and metal in red, green and blue.
    pub orm_map: Option<TextureId>,
    /// Depth of the relief (parallax occlusion mapping), as a share of one repeat of the textures.
    /// The surface lies at the height 1, and 0 is this far below it.
    pub relief: f32,
    /// A shading of its own instead of the one of the picture.
    pub shading: Option<Shading>,
    /// For a floor without an end: the distance in meters from which on it fades into the
    /// background. 0 for things that end.
    pub fades: f32,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            base_color: [0.8, 0.8, 0.8, 1.0],
            metallic: 0.0,
            roughness: 0.55,
            emissive: [0.0; 3],
            clearcoat: 0.0,
            clearcoat_roughness: 0.1,
            normal_strength: 1.0,
            refraction: 1.0,
            clear: 0.0,
            uv_scale: [1.0; 2],
            base_map: None,
            normal_map: None,
            orm_map: None,
            relief: 0.0,
            shading: None,
            fades: 0.0,
        }
    }
}

/// One mesh in the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    /// Number of the object, for outlines and for the shading by object.
    pub id: u32,
    /// The mesh.
    pub mesh: MeshId,
    /// Columns of the matrix from the space of the mesh to the world.
    pub transform: [[f32; 4]; 4],
    /// The material.
    pub material: Material,
    /// Color that [`Shading::Id`] uses, for example one per island.
    pub tint: [f32; 3],
    /// Throws a shadow.
    pub casts_shadow: bool,
    /// Drawn as a decal: pulled towards the camera, so that it does not flicker on its surface.
    pub decal: bool,
}

/// Kind of a light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightKind {
    /// Parallel light like the sun.
    Sun,
    /// Light into all directions.
    Point,
    /// A cone, with the inner and the outer half angle in radians.
    Spot {
        /// Full light up to here.
        inner: f32,
        /// No light from here on.
        outer: f32,
    },
}

/// A light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Number of the object.
    pub id: u32,
    /// The kind.
    pub kind: LightKind,
    /// Place in the world.
    pub position: [f32; 3],
    /// Unit direction in which it shines.
    pub direction: [f32; 3],
    /// Linear color.
    pub color: [f32; 3],
    /// Irradiance of a sun, or radiant intensity of the others.
    pub intensity: f32,
    /// Distance at which it ends, in meters. 0 for no end.
    pub range: f32,
    /// Throws shadows. At most one sun and two spots do.
    pub casts_shadow: bool,
}

/// How surfaces are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Shading {
    /// Microfacets (GGX) with the light of the environment.
    #[default]
    Pbr = 0,
    /// Oren-Nayar, for dusty surfaces.
    Matte = 1,
    /// Blinn-Phong.
    Phong = 2,
    /// Bands of light like in a comic, with dark borders.
    Toon = 3,
    /// Gray clay.
    Clay = 4,
    /// One color per triangle.
    Flat = 5,
    /// Color without light.
    Albedo = 6,
    /// Normals as colors.
    Normals = 7,
    /// Distance to the camera.
    Depth = 8,
    /// Roughness as gray.
    Roughness = 9,
    /// Metal as gray.
    Metallic = 10,
    /// A checkerboard along the texture coordinates.
    Uv = 11,
    /// The tint of each instance.
    Id = 12,
    /// Only the light of the environment.
    Environment = 13,
    /// Warm and cool colors with dark borders, as in technical drawings.
    Gooch = 14,
    /// Strokes of a pen that stick to the surface.
    Hatching = 15,
    /// Washes of watercolor with ink borders.
    Ink = 16,
    /// Printed dots.
    Halftone = 17,
    /// Clear, with bright edges.
    XRay = 18,
    /// White lines on blue paper.
    Blueprint = 19,
}

/// Curve from light to screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum ToneMap {
    /// Clips.
    Linear = 0,
    /// Reinhard.
    Reinhard = 1,
    /// ACES, fitted by Narkowicz.
    #[default]
    Aces = 2,
    /// AgX, which keeps the hue of strong lights.
    Agx = 3,
    /// Khronos PBR Neutral, which keeps the colors of products.
    Neutral = 4,
}

/// A round light in the sky that its picture is too coarse for: the sun or the moon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyDisk {
    /// Unit direction to its middle, before the sky is turned.
    pub direction: [f32; 3],
    /// Light on a surface that faces it.
    pub irradiance: [f32; 3],
    /// Angle from its middle to its border.
    pub radius: f32,
}

/// Settings of a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewSettings {
    /// How surfaces are drawn.
    pub shading: Shading,
    /// Curve from light to screen.
    pub tone_map: ToneMap,
    /// Exposure in stops.
    pub exposure: f32,
    /// Strength of the environment light.
    pub environment: f32,
    /// Turn of the environment around +Y in radians.
    pub environment_turn: f32,
    /// Shows the environment behind the scene.
    pub background: bool,
    /// Blur of the background from 0 to 1.
    pub background_blur: f32,
    /// The sun or the moon in the background. It gives no light, a [`Light`] does that.
    pub sky_disk: Option<SkyDisk>,
    /// Brightness of the stars in the background. The disk of a sky with stars is a moon.
    pub stars: f32,
    /// sRGB colors at the top and at the bottom when the environment is hidden.
    pub backdrop: [[f32; 3]; 2],
    /// Draws the edges of the triangles over the surface.
    pub wireframe: bool,
    /// Draws the floor grid, which fades into the distance.
    pub grid: bool,
    /// Distance of two grid lines in meters.
    pub grid_step: f32,
    /// Shadows.
    pub shadows: bool,
    /// Blur of the shadow borders in texels.
    pub shadow_softness: f32,
    /// Dark corners (screen space ambient occlusion) from 0 to 1.
    pub occlusion: f32,
    /// Glow of strong lights from 0 to 1.
    pub bloom: f32,
    /// Samples per pixel: 1 or 4.
    pub samples: u32,
    /// Smooths borders after drawing.
    pub fxaa: bool,
    /// Pixels of the screen per pixel of the picture, in CSS pixels, with few colors. 0 for off.
    pub pixel_art: f32,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            shading: Shading::Pbr,
            tone_map: ToneMap::Aces,
            exposure: 0.0,
            environment: 1.0,
            environment_turn: 0.0,
            background: true,
            background_blur: 0.0,
            sky_disk: None,
            stars: 0.0,
            backdrop: [[0.13, 0.14, 0.19], [0.05, 0.055, 0.08]],
            wireframe: false,
            grid: true,
            grid_step: 1.0,
            shadows: true,
            shadow_softness: 1.5,
            occlusion: 0.6,
            bloom: 0.15,
            samples: 4,
            fxaa: false,
            pixel_art: 0.0,
        }
    }
}

/// The eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// Place in the world.
    pub position: [f32; 3],
    /// Point in the middle of the picture.
    pub target: [f32; 3],
    /// Direction to the top of the picture.
    pub up: [f32; 3],
    /// Height of the picture in radians, or in meters if `orthographic`.
    pub height: f32,
    /// No perspective, as in 2D.
    pub orthographic: bool,
    /// Nearest distance.
    pub near: f32,
    /// Farthest distance.
    pub far: f32,
}

/// End of a line, or corner of a triangle without light. Colors are sRGB with opacity.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OverlayVertex {
    /// Place in the world.
    pub position: [f32; 3],
    /// Color.
    pub color: [f32; 4],
}
pod!(OverlayVertex: position, color);

/// The same with a color of 4 bytes. A picture in 2D sends 100,000 corners and more in each frame, and
/// most of that time goes with their bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Corner {
    position: [f32; 3],
    color: [u8; 4],
}
pod!(Corner: position, color);

impl From<&OverlayVertex> for Corner {
    fn from(from: &OverlayVertex) -> Self {
        Self {
            position: from.position,
            color: from.color.map(|c| (c * 255.0 + 0.5) as u8),
        }
    }
}

/// A small lit ball, for particles.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Particle {
    /// Center in the world.
    pub center: [f32; 3],
    /// Radius in meters.
    pub radius: f32,
    /// Linear color.
    pub color: [f32; 4],
}
pod!(Particle: center, radius, color);

/// What fills the box of a [`Volume`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VolumeKind {
    /// Fog up to the borders of the box.
    #[default]
    Fog,
    /// A cloud with a flat base.
    Cloud,
}

/// A box with a cloud or with fog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    /// What fills it.
    pub kind: VolumeKind,
    /// Middle in the world.
    pub center: [f32; 3],
    /// Unit directions of its edges.
    pub axes: [[f32; 3]; 3],
    /// Half of the length of each edge.
    pub half: [f32; 3],
    /// Linear color.
    pub color: [f32; 3],
    /// Light that is lost per meter in the densest places.
    pub density: f32,
    /// Width of the pattern in meters.
    pub scale: f32,
    /// Share of the box that is filled, from 0 to 1.
    pub cover: f32,
    /// How softly it ends, from 0 to 1.
    pub softness: f32,
    /// How much more light goes on than back, from 0 to 0.95.
    pub forward: f32,
    /// How far the wind has moved the pattern, in meters.
    pub drift: [f32; 3],
    /// Steps along each ray, from 8 to 128.
    pub steps: u32,
}

/// Everything that one picture shows.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    /// The eye.
    pub eye: Eye,
    /// Settings.
    pub settings: ViewSettings,
    /// Meshes.
    pub instances: &'a [Instance],
    /// Lights.
    pub lights: &'a [Light],
    /// Particles.
    pub particles: &'a [Particle],
    /// Clouds and fog. The first 8 are drawn.
    pub volumes: &'a [Volume],
    /// Pairs of line ends, hidden behind surfaces.
    pub lines: &'a [OverlayVertex],
    /// Pairs of line ends in front of everything.
    pub lines_on_top: &'a [OverlayVertex],
    /// Triangles without light, drawn in the given order in front of everything: handles in 3D, and
    /// all shapes in 2D.
    pub triangles_on_top: &'a [OverlayVertex],
    /// Numbers of the instances that get an outline.
    pub selected: &'a [u32],
}

/// What drawing a picture took.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameReport {
    /// Draw calls.
    pub draw_calls: u32,
    /// Triangles.
    pub triangles: u32,
    /// Bytes in buffers and textures.
    pub gpu_bytes: u64,
    /// Time on the graphics card in milliseconds, if it can be measured.
    pub gpu_ms: Option<f32>,
}
