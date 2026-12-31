//! Pictures by the path tracer. A [`Shot`] has everything that it needs, also as bytes for a worker
//! with a memory of its own.

use crate::clock;
use crate::space::{Drawing, Image, Item, Sky};
use crate::viewport::camera::Camera;
use crate::viewport::math;
use algorithms::rendering::mesh_tracing::{
    Integrator, PixelFilter, Sampler, TraceCamera, TraceLight, TraceLightKind, TraceMaterial,
    TraceMesh, TraceScene, TraceSettings, Tracer,
};
use algorithms::rendering::sky::Sky as Surroundings;
use algorithms::rendering::tone::ToneCurve;
use exchange::stage::Texture;
use parse::json::{FromJson, ToJson, Value, json};
use render::studio::{
    Eye, Light, LightKind, MeshData, MeshVertex, Particle, ToneMap, ViewSettings,
};
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"DIMSHOT1";
const FLOATS: usize = 16;
/// Half angle of the sun in radians, a little more than the real one.
const SUN: f32 = 0.008;
const LAMP: f32 = 0.05;
/// So far decals stand off their surface, in meters.
const LIFT: f32 = 0.0005;

#[derive(Clone, Debug, ToJson, FromJson)]
struct Surface {
    base_color: [f32; 4],
    metallic: f32,
    roughness: f32,
    emissive: [f32; 3],
    clearcoat: [f32; 2],
    glass: Glass,
    normal_strength: f32,
    uv_scale: [f32; 2],
    maps: [Option<usize>; 3],
}

/// Without transmission, the opacity leaves holes that bend no light.
#[derive(Clone, Copy, Debug, ToJson, FromJson)]
struct Glass {
    transmission: f32,
    ior: f32,
    clear: f32,
}

const NO_GLASS: Glass = Glass {
    transmission: 0.0,
    ior: 1.5,
    clear: 0.0,
};

#[derive(Clone, Debug, ToJson, FromJson)]
struct Thing {
    mesh: usize,
    transform: [[f32; 4]; 4],
    surface: Surface,
    lift: f32,
}

#[derive(Clone, Debug, ToJson, FromJson)]
struct Lamp {
    /// Inner and outer half angle of a spot.
    cone: Option<[f32; 2]>,
    sun: bool,
    position: [f32; 3],
    direction: [f32; 3],
    color: [f32; 3],
    intensity: f32,
    range: f32,
    casts_shadow: bool,
}

#[derive(Clone, Debug, Default, ToJson, FromJson)]
pub struct Look {
    position: [f32; 3],
    target: [f32; 3],
    up: [f32; 3],
    height: f32,
    orthographic: bool,
    exposure: f32,
    tone_map: u32,
    sky_strength: f32,
    sky_turn: f32,
    /// sRGB at the top and at the bottom, if the sky is hidden.
    backdrop: Option<[[f32; 3]; 2]>,
    /// Center and half size of the scene.
    bounds: Option<[[f32; 3]; 2]>,
}

/// A camera for one picture, which leaves the one of the viewport alone.
#[derive(Clone, Debug, Default, FromJson)]
#[json(default, strict)]
struct OwnCamera {
    /// Shows the whole scene from this side: `top`, `front`, `right` or `all`.
    view: Option<String>,
    eye: Option<[f32; 3]>,
    target: Option<[f32; 3]>,
    /// Height of the picture in degrees.
    fov: Option<f32>,
}

impl OwnCamera {
    fn point(&self, look: &mut Look, size: [f32; 2]) -> Result<(), String> {
        if let Some(view) = &self.view {
            let (yaw, pitch) = choose(
                "camera.view",
                view,
                &[
                    ("top", (0.0, FRAC_PI_2)),
                    ("front", (0.0, 0.0)),
                    ("right", (FRAC_PI_2, 0.0)),
                    ("all", (0.65, 0.38)),
                ],
            )?;
            let eye = Camera::facing(size, look.bounds, yaw, pitch);
            (look.position, look.target, look.up) = (eye.position, eye.target, eye.up);
            (look.height, look.orthographic) = (eye.height, false);
        }
        if self.eye.is_some() || self.target.is_some() {
            look.position = self.eye.unwrap_or(look.position);
            look.target = self.target.unwrap_or(look.target);
            let forward = math::unit(math::sub(look.target, look.position));
            let forward = forward.filter(|f| f.iter().all(|v| v.is_finite()));
            let [_, down, _] =
                forward.ok_or("offline.camera: eye and target are the same point")?;
            look.up = if down.abs() > 0.999 {
                [0.0, 0.0, -1.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            if look.orthographic {
                (look.orthographic, look.height) = (false, 0.75);
            }
        }
        if let Some(fov) = self.fov {
            if !(1.0..=170.0).contains(&fov) {
                return Err(format!(
                    "offline.camera.fov: {fov} is not between 1 and 170"
                ));
            }
            (look.orthographic, look.height) = (false, fov.to_radians());
        }
        Ok(())
    }
}

/// Everything but the long lists, whose lengths are here.
#[derive(Clone, Debug, Default, ToJson, FromJson)]
struct Header {
    look: Look,
    things: Vec<Thing>,
    lamps: Vec<Lamp>,
    options: Value,
    sky: [usize; 2],
    textures: Vec<[u32; 2]>,
    /// Corners and indices.
    meshes: Vec<[usize; 2]>,
}

#[derive(Clone, Debug, Default)]
pub struct Shot {
    header: Header,
    textures: Vec<Arc<Texture>>,
    meshes: Vec<Arc<MeshData>>,
    sky: Arc<Vec<f32>>,
}

impl Look {
    pub fn new(eye: Eye, view: &ViewSettings, bounds: Option<[[f32; 3]; 2]>) -> Self {
        Self {
            position: eye.position,
            target: eye.target,
            up: eye.up,
            height: eye.height,
            orthographic: eye.orthographic,
            exposure: view.exposure,
            tone_map: view.tone_map as u32,
            sky_strength: view.environment,
            sky_turn: view.environment_turn,
            backdrop: (!view.background).then_some(view.backdrop),
            bounds,
        }
    }

    fn camera(&self, [aperture, focus]: [f32; 2]) -> TraceCamera {
        TraceCamera {
            position: self.position,
            target: self.target,
            up: self.up,
            height: self.height,
            orthographic: self.orthographic,
            aperture,
            focus,
        }
    }
}

impl Shot {
    pub fn new(
        drawing: &Drawing,
        sky: &Sky,
        eye: Eye,
        view: &ViewSettings,
        bounds: Option<[[f32; 3]; 2]>,
        options: Value,
    ) -> Self {
        let mut shot = Self {
            sky: Arc::clone(&sky.rgb),
            ..Self::default()
        };
        shot.header.sky = [sky.width as usize, sky.height as usize];
        shot.header.options = options;
        shot.header.look = Look::new(eye, view, bounds);
        shot.header.lamps = drawing.lights.iter().map(lamp).collect();
        let mut meshes = HashMap::new();
        let mut textures = HashMap::new();
        for item in &drawing.items {
            shot.add(item, &mut meshes, &mut textures);
        }
        if !drawing.particles.is_empty() {
            shot.add_particles(&drawing.particles);
        }
        shot
    }

    fn add(
        &mut self,
        item: &Item,
        meshes: &mut HashMap<u64, usize>,
        textures: &mut HashMap<u64, usize>,
    ) {
        let mesh = *meshes.entry(item.key).or_insert_with(|| {
            self.meshes.push(Arc::clone(&item.mesh));
            self.meshes.len() - 1
        });
        let mut map = |image: &Option<Image>| {
            let image = image.as_ref()?;
            Some(*textures.entry(image.key).or_insert_with(|| {
                self.textures.push(Arc::clone(&image.texture));
                self.textures.len() - 1
            }))
        };
        let maps = [&item.base_map, &item.normal_map, &item.orm_map].map(&mut map);
        let m = &item.material;
        let [r, g, b, opacity] = m.base_color;
        let bends = m.refraction > 1.005 && opacity < 1.0 && !item.decal;
        let glass = Glass {
            transmission: 1.0 - opacity,
            ior: m.refraction,
            clear: m.clear,
        };
        self.header.things.push(Thing {
            mesh,
            transform: item.transform,
            lift: if item.decal { LIFT } else { 0.0 },
            surface: Surface {
                base_color: [r, g, b, if bends { 1.0 } else { opacity }],
                glass: if bends { glass } else { NO_GLASS },
                metallic: m.metallic,
                roughness: m.roughness,
                emissive: m.emissive,
                clearcoat: [m.clearcoat, m.clearcoat_roughness],
                normal_strength: m.normal_strength,
                uv_scale: m.uv_scale,
                maps,
            },
        });
    }

    /// All balls as one mesh, with their colors at the corners.
    fn add_particles(&mut self, particles: &[Particle]) {
        let (corners, triangles) = ball();
        let mut mesh = MeshData::default();
        for particle in particles {
            let first = mesh.vertices.len() as u32;
            mesh.vertices
                .extend(corners.iter().map(|&normal| MeshVertex {
                    position: [0, 1, 2].map(|k| particle.center[k] + particle.radius * normal[k]),
                    normal,
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    uv: [0.0; 2],
                    color: particle.color,
                }));
            mesh.indices
                .extend(triangles.iter().flatten().map(|i| first + i));
        }
        self.meshes.push(Arc::new(mesh));
        let mut transform = [[0.0; 4]; 4];
        for (i, column) in transform.iter_mut().enumerate() {
            column[i] = 1.0;
        }
        self.header.things.push(Thing {
            mesh: self.meshes.len() - 1,
            transform,
            lift: 0.0,
            surface: Surface {
                // A little less than all, so that the drops keep their own opacity.
                base_color: [1.0, 1.0, 1.0, 0.9999],
                glass: NO_GLASS,
                metallic: 0.0,
                roughness: 0.25,
                emissive: [0.0; 3],
                clearcoat: [0.0, 0.1],
                normal_strength: 1.0,
                uv_scale: [1.0; 2],
                maps: [None; 3],
            },
        });
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut header = self.header.clone();
        header.textures = self.textures.iter().map(|t| [t.width, t.height]).collect();
        let lengths = |mesh: &Arc<MeshData>| [mesh.vertices.len(), mesh.indices.len()];
        header.meshes = self.meshes.iter().map(lengths).collect();
        let header = json!(header).to_string();
        let mut out = MAGIC.to_vec();
        out.extend((header.len() as u32).to_le_bytes());
        out.extend(header.bytes());
        for texture in &self.textures {
            out.extend(&texture.rgba);
        }
        for mesh in &self.meshes {
            for v in &mesh.vertices {
                let lists = [&v.position[..], &v.normal, &v.tangent, &v.uv, &v.color];
                out.extend(lists.into_iter().flatten().flat_map(|x| x.to_le_bytes()));
            }
            out.extend(mesh.indices.iter().flat_map(|i| i.to_le_bytes()));
        }
        out.extend(self.sky.iter().flat_map(|x| x.to_le_bytes()));
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        const DAMAGED: &str = "The scene for the path tracer is damaged";
        let mut rest = bytes;
        let mut take = |count: Option<usize>| {
            let (part, after) = rest.split_at_checked(count?)?;
            rest = after;
            Some(part)
        };
        let mut read = || {
            take(Some(MAGIC.len())).filter(|magic| magic == MAGIC)?;
            let length = u32::from_le_bytes(take(Some(4))?.try_into().ok()?);
            let header: Header = parse::json::from_slice(take(Some(length as usize))?).ok()?;
            let mut shot = Self::default();
            for &[width, height] in &header.textures {
                let size = (width as usize).checked_mul(height as usize);
                shot.textures.push(Arc::new(Texture {
                    name: String::new(),
                    width,
                    height,
                    rgba: take(size.and_then(|n| n.checked_mul(4)))?.to_vec(),
                }));
            }
            for &[corners, indices] in &header.meshes {
                let vertices = take(corners.checked_mul(4 * FLOATS))?;
                let indices = take(indices.checked_mul(4))?;
                shot.meshes.push(Arc::new(MeshData {
                    vertices: vertices.as_chunks().0.iter().map(corner).collect(),
                    indices: words(indices).map(u32::from_le_bytes).collect(),
                }));
            }
            let size = header.sky[0].checked_mul(header.sky[1]);
            let sky = take(size.and_then(|n| n.checked_mul(12)))?;
            shot.sky = Arc::new(words(sky).map(f32::from_le_bytes).collect());
            shot.header = header;
            Some(shot)
        };
        read().ok_or_else(|| DAMAGED.into())
    }

    /// Prepares the picture. `options` win over the settings of the scene.
    pub fn start(&self, options: &Value) -> Result<Job, String> {
        let start = clock::now();
        let options = Options::read(&self.header.options, options)?;
        let mut look = self.header.look.clone();
        if let Some(own) = &options.camera {
            own.point(&mut look, [options.width as f32, options.height as f32])?;
        }
        let text = |e: algorithms::rendering::mesh_tracing::TraceError| e.to_string();
        let mut scene = TraceScene::new();
        for t in &self.textures {
            (scene.add_texture(t.width as usize, t.height as usize, &t.rgba)).map_err(text)?;
        }
        for thing in &self.header.things {
            let mesh = self
                .meshes
                .get(thing.mesh)
                .ok_or("A mesh of the scene is missing")?;
            let material = scene.add_material(material(&thing.surface)).map_err(text)?;
            add_mesh(&mut scene, mesh, thing, material).map_err(text)?;
        }
        for lamp in &self.header.lamps {
            scene.add_light(light(lamp)).map_err(text)?;
        }
        if !self.sky.is_empty() {
            let [width, height] = self.header.sky;
            let sky = Surroundings::new(width, height, self.sky.to_vec());
            let sky = sky.map_err(|e| e.to_string())?;
            (scene.set_sky(&sky, look.sky_strength, look.sky_turn)).map_err(text)?;
        }
        let blur = [options.aperture, options.focus];
        let camera = look.camera(blur);
        let backdrop = look.backdrop.filter(|_| !options.transparent);
        let settings = TraceSettings {
            transparent: options.transparent || backdrop.is_some(),
            ..options.settings()?
        };
        let [width, height] = [options.width, options.height].map(|v| v as usize);
        let tracer = Tracer::new(scene, camera, settings, width, height).map_err(text)?;
        Ok(Job {
            tracer,
            backdrop,
            exposure: look.exposure,
            curve: match look.tone_map {
                x if x == ToneMap::Linear as u32 => ToneCurve::Linear,
                x if x == ToneMap::Reinhard as u32 => ToneCurve::Reinhard,
                x if x == ToneMap::Agx as u32 => ToneCurve::Agx,
                x if x == ToneMap::Neutral as u32 => ToneCurve::Neutral,
                _ => ToneCurve::Aces,
            },
            denoise: options.denoise,
            target: options.samples,
            done: false,
            ms: clock::now() - start,
            blur,
        })
    }
}

/// A picture that is being traced.
pub struct Job {
    tracer: Tracer,
    exposure: f32,
    curve: ToneCurve,
    backdrop: Option<[[f32; 3]; 2]>,
    denoise: bool,
    target: u32,
    done: bool,
    ms: f64,
    /// Aperture and focus.
    blur: [f32; 2],
}

impl Job {
    /// Leaves the picture to `count` jobs. This one takes every `count`-th tile from `index` on.
    pub fn share(&mut self, index: usize, count: usize) {
        self.tracer.share(index, count);
        (self.done, self.ms) = (false, 0.0);
    }

    /// Looks at the same scene from the place of another [`Look`].
    pub fn turn(&mut self, look: &str) -> Result<(), String> {
        let look: Look = parse::json::from_str(look).map_err(|e| format!("look: {e}"))?;
        let camera = look.camera(self.blur);
        self.tracer.aim(&camera).map_err(|e| e.to_string())?;
        (self.done, self.ms) = (false, 0.0);
        Ok(())
    }

    pub fn sums(&self) -> Vec<f32> {
        self.tracer.sums()
    }

    /// Takes over what another job found with its [`share`](Self::share).
    pub fn join(&mut self, index: usize, count: usize, sums: &[f32]) -> Result<(), String> {
        let joined = self.tracer.join(index, count, sums);
        joined.map_err(|e| e.to_string())
    }

    /// The tiles that changed since the last call. Each has its left, top, width and height as
    /// 16-bit numbers and then RGBA.
    pub fn news(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        for mut piece in self.tracer.news(self.exposure, self.curve) {
            self.back(&mut piece.pixels, piece.width, piece.top);
            let height = piece.pixels.len() / (4 * piece.width);
            let place = [piece.left, piece.top, piece.width, height];
            out.extend(place.into_iter().flat_map(|v| (v as u16).to_le_bytes()));
            out.extend(piece.pixels);
        }
        out
    }

    /// Traces for about `ms` milliseconds.
    pub fn sample(&mut self, ms: f64) -> Value {
        let start = clock::now();
        while !self.done && clock::now() - start < ms {
            self.done = !self.tracer.tile();
        }
        self.ms += clock::now() - start;
        // Taking the noise out is slow, so only the last picture gets it.
        self.tracer.set_denoise(self.denoise && self.done);
        let [width, height] = self.tracer.size();
        json!({
            "samples": self.tracer.samples(),
            "target": self.target,
            "progress": self.tracer.progress(),
            "noise": self.tracer.noise(),
            "done": self.done,
            "denoise": self.denoise,
            "rays": self.tracer.rays(),
            "ms": self.ms,
            "width": width,
            "height": height,
        })
    }

    pub fn size(&self) -> [usize; 2] {
        self.tracer.size()
    }

    /// RGBA of the picture so far.
    pub fn pixels(&self) -> Vec<u8> {
        let mut rgba = self.tracer.pixels(self.exposure, self.curve);
        self.back(&mut rgba, self.tracer.size()[0], 0);
        rgba
    }

    /// Puts the backdrop behind rows of the picture, the first of which is row `first`.
    fn back(&self, rgba: &mut [u8], width: usize, first: usize) {
        let Some([top, bottom]) = self.backdrop else {
            return;
        };
        let [_, height] = self.tracer.size();
        for (y, row) in rgba.chunks_exact_mut(4 * width).enumerate() {
            let down = ((first + y) as f32 + 0.5) / height as f32;
            let color = [0, 1, 2].map(|k| 255.0 * (top[k] + (bottom[k] - top[k]) * down));
            for pixel in row.as_chunks_mut::<4>().0 {
                let share = f32::from(pixel[3]) / 255.0;
                for k in 0..3 {
                    let mixed = f32::from(pixel[k]) * share + color[k] * (1.0 - share);
                    pixel[k] = mixed.round() as u8;
                }
                pixel[3] = 255;
            }
        }
    }
}

#[derive(Clone, Debug, FromJson)]
#[json(default)]
struct Options {
    width: u32,
    height: u32,
    samples: u32,
    bounces: u32,
    integrator: String,
    sampler: String,
    filter: String,
    clamp: f32,
    seed: u32,
    denoise: bool,
    transparent: bool,
    caustics: bool,
    aperture: f32,
    focus: f32,
    reach: f32,
    camera: Option<OwnCamera>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            samples: 256,
            bounces: 8,
            integrator: "path".into(),
            sampler: "sobol".into(),
            filter: "gaussian".into(),
            clamp: 10.0,
            seed: 1,
            denoise: true,
            transparent: false,
            caustics: false,
            aperture: 0.0,
            focus: 0.0,
            reach: 1.0,
            camera: None,
        }
    }
}

impl Options {
    fn read(scene: &Value, own: &Value) -> Result<Self, String> {
        let mut all = scene.as_object().cloned().unwrap_or_default();
        all.extend(own.as_object().cloned().unwrap_or_default());
        let options: Self = FromJson::from_json(all.into()).map_err(|e| format!("offline: {e}"))?;
        let within = |name: &str, value: f32, low: f32, high: f32| {
            if (low..=high).contains(&value) {
                Ok(())
            } else {
                Err(format!(
                    "offline.{name}: {value} is not between {low} and {high}"
                ))
            }
        };
        within("width", options.width as f32, 8.0, 4096.0)?;
        within("height", options.height as f32, 8.0, 4096.0)?;
        within("samples", options.samples as f32, 1.0, 65536.0)?;
        within("bounces", options.bounces as f32, 0.0, 64.0)?;
        within("clamp", options.clamp, 0.0, 1e6)?;
        within("aperture", options.aperture, 0.0, 10.0)?;
        within("focus", options.focus, 0.0, 1e5)?;
        within("reach", options.reach, 0.001, 1e4)?;
        Ok(options)
    }

    fn settings(&self) -> Result<TraceSettings, String> {
        Ok(TraceSettings {
            integrator: choose(
                "integrator",
                &self.integrator,
                &[
                    ("path", Integrator::Path),
                    ("naive", Integrator::Naive),
                    ("direct", Integrator::Direct),
                    ("whitted", Integrator::Whitted),
                    ("occlusion", Integrator::Occlusion),
                ],
            )?,
            sampler: choose(
                "sampler",
                &self.sampler,
                &[
                    ("random", Sampler::Random),
                    ("sobol", Sampler::Sobol),
                    ("blue_noise", Sampler::BlueNoise),
                ],
            )?,
            filter: choose(
                "filter",
                &self.filter,
                &[
                    ("box", PixelFilter::Box),
                    ("tent", PixelFilter::Tent),
                    ("gaussian", PixelFilter::Gaussian),
                ],
            )?,
            samples: self.samples,
            bounces: self.bounces,
            clamp: self.clamp,
            seed: self.seed,
            reach: self.reach,
            caustics: self.caustics,
            ..TraceSettings::default()
        })
    }
}

fn choose<T: Copy>(name: &str, value: &str, all: &[(&str, T)]) -> Result<T, String> {
    let found = all
        .iter()
        .find(|(id, _)| *id == value)
        .map(|(_, choice)| *choice);
    found.ok_or_else(|| {
        let ids: Vec<&str> = all.iter().map(|(id, _)| *id).collect();
        format!(
            "offline.{name}: \"{value}\" is not one of {}",
            ids.join(", ")
        )
    })
}

fn material(s: &Surface) -> TraceMaterial {
    TraceMaterial {
        base_color: s.base_color.map(|v| v.clamp(0.0, 1.0)),
        metallic: s.metallic,
        roughness: s.roughness,
        emissive: s.emissive,
        clearcoat: s.clearcoat[0],
        clearcoat_roughness: s.clearcoat[1],
        transmission: s.glass.transmission.clamp(0.0, 1.0),
        ior: s.glass.ior.clamp(1.01, 4.0),
        clear: s.glass.clear.max(0.0),
        normal_strength: s.normal_strength,
        uv_scale: s.uv_scale,
        base_map: s.maps[0],
        normal_map: s.maps[1],
        orm_map: s.maps[2],
    }
}

fn add_mesh(
    scene: &mut TraceScene,
    mesh: &MeshData,
    thing: &Thing,
    material: usize,
) -> Result<(), algorithms::rendering::mesh_tracing::TraceError> {
    let corners = &mesh.vertices;
    let lifted = |v: &MeshVertex| [0, 1, 2].map(|k| v.position[k] + thing.lift * v.normal[k]);
    let positions: Vec<_> = corners.iter().map(lifted).collect();
    let normals: Vec<_> = corners.iter().map(|v| v.normal).collect();
    let uvs: Vec<_> = corners.iter().map(|v| v.uv).collect();
    let colors: Vec<_> = corners.iter().map(|v| v.color).collect();
    let (triangles, _) = mesh.indices.as_chunks::<3>();
    let mesh = TraceMesh {
        positions: &positions,
        normals: &normals,
        uvs: &uvs,
        colors: &colors,
        triangles,
        transform: thing.transform,
    };
    scene.add_mesh(&mesh, material)
}

fn lamp(light: &Light) -> Lamp {
    Lamp {
        sun: light.kind == LightKind::Sun,
        cone: match light.kind {
            LightKind::Spot { inner, outer } => Some([inner, outer]),
            _ => None,
        },
        position: light.position,
        direction: light.direction,
        color: light.color,
        intensity: light.intensity,
        range: light.range,
        casts_shadow: light.casts_shadow,
    }
}

fn light(lamp: &Lamp) -> TraceLight {
    TraceLight {
        kind: match (lamp.sun, lamp.cone) {
            (true, _) => TraceLightKind::Sun,
            (_, Some([inner, outer])) => TraceLightKind::Spot { inner, outer },
            _ => TraceLightKind::Point,
        },
        position: lamp.position,
        direction: lamp.direction,
        color: lamp.color,
        intensity: lamp.intensity,
        range: lamp.range,
        size: if lamp.sun { SUN } else { LAMP },
        casts_shadow: lamp.casts_shadow,
    }
}

fn words(bytes: &[u8]) -> impl Iterator<Item = [u8; 4]> + '_ {
    bytes.as_chunks::<4>().0.iter().copied()
}

fn corner(bytes: &[u8; 4 * FLOATS]) -> MeshVertex {
    let mut f = [0.0; FLOATS];
    for (value, word) in f.iter_mut().zip(words(bytes)) {
        *value = f32::from_le_bytes(word);
    }
    MeshVertex {
        position: [f[0], f[1], f[2]],
        normal: [f[3], f[4], f[5]],
        tangent: [f[6], f[7], f[8], f[9]],
        uv: [f[10], f[11]],
        color: [f[12], f[13], f[14], f[15]],
    }
}

/// An octahedron whose edges are split once: 18 corners and 32 triangles.
fn ball() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut corners = Vec::new();
    let mut triangles = Vec::new();
    let mut corner = |p: [f32; 3]| {
        let length = p.iter().map(|v| v * v).sum::<f32>().sqrt();
        let p = p.map(|v| v / length);
        corners.iter().position(|q| *q == p).unwrap_or_else(|| {
            corners.push(p);
            corners.len() - 1
        }) as u32
    };
    for signs in 0..8 {
        let sign = |k: usize| if signs >> k & 1 == 0 { 1.0 } else { -1.0 };
        let mut tips = [
            [sign(0), 0.0, 0.0],
            [0.0, sign(1), 0.0],
            [0.0, 0.0, sign(2)],
        ];
        if sign(0) * sign(1) * sign(2) < 0.0 {
            tips.swap(1, 2);
        }
        let half = |a: usize, b: usize| [0, 1, 2].map(|k| tips[a][k] + tips[b][k]);
        let [a, b, c] = tips.map(&mut corner);
        let [ab, bc, ca] = [half(0, 1), half(1, 2), half(2, 0)].map(&mut corner);
        triangles.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
    }
    (corners, triangles)
}
