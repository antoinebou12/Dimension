//! Pictures by the path tracer. A [`Shot`] has everything that one needs, also as bytes: for a worker
//! with a memory of its own, or for the program `dimension-render`. See `docs/offline-rendering.md`.

pub mod arguments;
pub mod job;
#[cfg(not(target_arch = "wasm32"))]
pub mod program;

pub use job::Job;

use crate::clock;
use crate::space::{Drawing, Image, Item, Moving, Sky};
use crate::viewport::math::{Vec3, about, add, length, mix, scale, sub, turn};
use algorithms::rendering::mesh_tracing::{
    TraceCamera, TraceError, TraceLater, TraceLight, TraceLightKind, TraceMaterial, TraceMesh,
    TraceScene, TraceSettings, Tracer,
};
use algorithms::rendering::sky::Sky as Surroundings;
use exchange::stage::Texture;
use job::Options;
use parse::json::{FromJson, ToJson, Value, json};
use render::studio::{Eye, Light, LightKind, MeshData, MeshVertex, Particle, ViewSettings};
use std::collections::HashMap;
use std::sync::Arc;

/// The start of a file with one shot or with many.
pub const MAGIC: &[u8; 8] = b"DIMSHOT2";
const FLOATS: usize = 16;
/// Half angle of the sun in radians, a little more than the real one.
const SUN: f32 = 0.008;
const LAMP: f32 = 0.05;
/// So far decals stand off their surface, in meters.
const LIFT: f32 = 0.0005;
const DAMAGED: &str = "The scene for the path tracer is damaged";

type Matrix = [[f32; 4]; 4];

#[derive(Clone, Debug, ToJson, FromJson)]
struct Surface {
    base_color: [f32; 4],
    metallic: f32,
    roughness: f32,
    emissive: [f32; 3],
    clearcoat: [f32; 2],
    normal_strength: f32,
    /// Index of clear materials, or 1.
    refraction: f32,
    uv_scale: [f32; 2],
    maps: [Option<usize>; 3],
}

#[derive(Clone, Debug, ToJson, FromJson)]
struct Thing {
    /// The object in the scene, or 0 for all balls of water.
    id: u32,
    mesh: usize,
    transform: Matrix,
    /// Mesh and place when the shutter closes.
    later: Option<(usize, Matrix)>,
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
struct Look {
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

/// One moment of the scene.
#[derive(Clone, Debug, Default, ToJson, FromJson)]
struct Frame {
    time: f32,
    look: Look,
    things: Vec<Thing>,
    lamps: Vec<Lamp>,
}

/// Everything but the long lists, whose lengths are here.
#[derive(Clone, Debug, Default, ToJson, FromJson)]
struct Header {
    options: Value,
    sky: [usize; 2],
    textures: Vec<[u32; 2]>,
    /// Corners and indices.
    meshes: Vec<[usize; 2]>,
    frames: Vec<Frame>,
}

#[derive(Clone, Debug, Default)]
pub struct Shot {
    frame: Frame,
    options: Value,
    textures: Vec<Arc<Texture>>,
    meshes: Vec<Arc<MeshData>>,
    sky_size: [usize; 2],
    sky: Arc<Vec<f32>>,
}

/// Lists without copies: what is there already gets the same number again.
struct Shared<T> {
    list: Vec<Arc<T>>,
    numbers: HashMap<*const T, usize>,
}

impl<T> Shared<T> {
    fn new() -> Self {
        Self {
            list: Vec::new(),
            numbers: HashMap::new(),
        }
    }

    fn number(&mut self, item: &Arc<T>) -> usize {
        *self.numbers.entry(Arc::as_ptr(item)).or_insert_with(|| {
            self.list.push(Arc::clone(item));
            self.list.len() - 1
        })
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
            sky_size: [sky.width as usize, sky.height as usize],
            options,
            ..Self::default()
        };
        shot.frame.look = Look {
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
        };
        shot.frame.lamps = drawing.lights.iter().map(lamp).collect();
        let (mut meshes, mut textures) = (Shared::new(), Shared::new());
        for item in &drawing.items {
            let thing = thing(item, &mut meshes, &mut textures);
            shot.frame.things.push(thing);
        }
        (shot.meshes, shot.textures) = (meshes.list, textures.list);
        if !drawing.particles.is_empty() {
            shot.add_particles(&drawing.particles);
        }
        shot
    }

    #[must_use]
    pub fn at(mut self, time: f32) -> Self {
        self.frame.time = time;
        self
    }

    pub fn time(&self) -> f32 {
        self.frame.time
    }

    /// All balls as one mesh, with their colors at the corners.
    fn add_particles(&mut self, particles: &[Particle]) {
        // Many small balls do not need to be as round as a few large ones.
        let (corners, triangles) = ball(if particles.len() < 4000 { 2 } else { 1 });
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
        self.frame.things.push(Thing {
            id: 0,
            mesh: self.meshes.len() - 1,
            transform,
            later: None,
            lift: 0.0,
            surface: Surface {
                base_color: [1.0; 4],
                metallic: 0.0,
                roughness: 0.25,
                emissive: [0.0; 3],
                clearcoat: [0.0, 0.1],
                normal_strength: 1.0,
                refraction: 1.0,
                uv_scale: [1.0; 2],
                maps: [None; 3],
            },
        });
    }

    // ---- Motion

    /// The same things in another shot, if they have as many corners there.
    fn partners(&self, other: &Self) -> Vec<Option<usize>> {
        let size = |shot: &Self, thing: &Thing| {
            let mesh = shot.meshes.get(thing.mesh)?;
            Some((mesh.vertices.len(), mesh.indices.len()))
        };
        // An object may have several parts, which always come in the same order.
        let numbered = |shot: &Self| {
            let mut counts = HashMap::new();
            let number = |thing: &Thing| {
                let count = counts.entry(thing.id).or_insert(0_u32);
                *count += 1;
                (thing.id, *count)
            };
            shot.frame.things.iter().map(number).collect::<Vec<_>>()
        };
        let there: HashMap<_, _> = numbered(other).into_iter().zip(0..).collect();
        let mine = self.frame.things.iter().zip(numbered(self));
        mine.map(|(thing, key)| {
            let place: usize = *there.get(&key)?;
            (size(self, thing) == size(other, &other.frame.things[place])).then_some(place)
        })
        .collect()
    }

    /// The moment between this shot and a later one, with `share` from 0 to 1. What broke in the
    /// meantime stays as it is here.
    #[must_use]
    pub fn toward(&self, later: &Self, share: f32) -> Self {
        let mut shot = self.clone();
        let blend = |a: Matrix, b: Matrix| -> Matrix {
            std::array::from_fn(|i| std::array::from_fn(|k| a[i][k] + (b[i][k] - a[i][k]) * share))
        };
        for (place, partner) in self.partners(later).into_iter().enumerate() {
            let Some(end) = partner.map(|p| &later.frame.things[p]) else {
                continue;
            };
            let thing = &mut shot.frame.things[place];
            thing.transform = blend(thing.transform, end.transform);
            let (from, to) = (&self.meshes[thing.mesh], &later.meshes[end.mesh]);
            if !Arc::ptr_eq(from, to) {
                let mut mesh = MeshData::clone(from);
                for (v, w) in mesh.vertices.iter_mut().zip(&to.vertices) {
                    v.position = mix(v.position, w.position, share);
                    v.normal = mix(v.normal, w.normal, share);
                }
                shot.meshes.push(Arc::new(mesh));
                thing.mesh = shot.meshes.len() - 1;
            }
        }
        for (lamp, end) in shot.frame.lamps.iter_mut().zip(&later.frame.lamps) {
            lamp.position = mix(lamp.position, end.position, share);
            lamp.direction = mix(lamp.direction, end.direction, share);
        }
        let (look, end) = (&mut shot.frame.look, &later.frame.look);
        look.position = mix(look.position, end.position, share);
        look.target = mix(look.target, end.target, share);
        look.up = mix(look.up, end.up, share);
        shot.frame.time += (later.frame.time - self.frame.time) * share;
        shot
    }

    /// Blurs what moves until a later shot, where the shutter closes. The camera stands still.
    pub fn blur(&mut self, later: &Self) {
        for (place, partner) in self.partners(later).into_iter().enumerate() {
            let Some(end) = partner.map(|p| &later.frame.things[p]) else {
                continue;
            };
            let thing = &mut self.frame.things[place];
            let mesh = &later.meshes[end.mesh];
            let mut number = thing.mesh;
            if !Arc::ptr_eq(&self.meshes[number], mesh) {
                self.meshes.push(Arc::clone(mesh));
                number = self.meshes.len() - 1;
            }
            let moves = number != thing.mesh || end.transform != thing.transform;
            thing.later = moves.then_some((number, end.transform));
        }
    }

    /// Blurs bodies by the velocities that they have now, for a shutter that is open this long.
    pub fn drift(&mut self, moving: &[Moving], seconds: f32) {
        for thing in &mut self.frame.things {
            let mut bodies = moving.iter().filter(|body| body.id == thing.id);
            let (Some(body), None) = (bodies.next(), bodies.next()) else {
                continue;
            };
            let spin = length(body.spin);
            if length(body.velocity) + spin < 1e-4 {
                continue;
            }
            let q = about(scale(body.spin, 1.0 / spin.max(1e-9)), spin * seconds);
            let way = |c: &[f32; 4]| -> Vec3 { [c[0], c[1], c[2]] };
            let [x, y, z, place] = thing.transform.each_ref().map(way);
            let from = turn(q, sub(place, body.position));
            let place = add(add(body.position, scale(body.velocity, seconds)), from);
            let [x, y, z] = [x, y, z].map(|axis| turn(q, axis));
            let column = |[a, b, c]: Vec3, d: f32| [a, b, c, d];
            let transform = [
                column(x, 0.0),
                column(y, 0.0),
                column(z, 0.0),
                column(place, 1.0),
            ];
            thing.later = Some((thing.mesh, transform));
        }
    }

    // ---- Bytes

    pub fn to_bytes(&self) -> Vec<u8> {
        Self::pack(std::slice::from_ref(self))
    }

    /// Bytes of the meshes that are not in the shot before this one.
    pub fn new_bytes(&self, before: Option<&Self>) -> usize {
        let known = |mesh: &&Arc<MeshData>| {
            before.is_some_and(|shot| shot.meshes.iter().any(|other| Arc::ptr_eq(other, mesh)))
        };
        let new = self.meshes.iter().filter(|mesh| !known(mesh));
        new.map(|mesh| 4 * (FLOATS * mesh.vertices.len() + mesh.indices.len()))
            .sum()
    }

    /// Several shots as one file. What they share is in there once.
    pub fn pack(shots: &[Self]) -> Vec<u8> {
        let (mut meshes, mut textures) = (Shared::new(), Shared::new());
        let mut header = Header::default();
        let mut sky: &[f32] = &[];
        if let Some(shot) = shots.first() {
            (header.options, header.sky, sky) = (shot.options.clone(), shot.sky_size, &shot.sky);
        }
        for shot in shots {
            let mut frame = shot.frame.clone();
            for thing in &mut frame.things {
                let mut number = |mesh: usize| meshes.number(&shot.meshes[mesh]);
                thing.mesh = number(thing.mesh);
                thing.later = thing.later.map(|(mesh, place)| (number(mesh), place));
                let maps = thing.surface.maps;
                thing.surface.maps =
                    maps.map(|map| map.map(|map| textures.number(&shot.textures[map])));
            }
            header.frames.push(frame);
        }
        header.textures = (textures.list.iter().map(|t| [t.width, t.height])).collect();
        let lengths = |mesh: &Arc<MeshData>| [mesh.vertices.len(), mesh.indices.len()];
        header.meshes = meshes.list.iter().map(lengths).collect();
        let header = json!(header).to_string();
        let mut out = MAGIC.to_vec();
        out.extend((header.len() as u32).to_le_bytes());
        out.extend(header.bytes());
        for texture in &textures.list {
            out.extend(&texture.rgba);
        }
        for mesh in &meshes.list {
            for v in &mesh.vertices {
                let lists = [&v.position[..], &v.normal, &v.tangent, &v.uv, &v.color];
                out.extend(lists.into_iter().flatten().flat_map(|x| x.to_le_bytes()));
            }
            out.extend(mesh.indices.iter().flat_map(|i| i.to_le_bytes()));
        }
        out.extend(sky.iter().flat_map(|x| x.to_le_bytes()));
        out
    }

    /// The first shot of a file.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let first = Self::unpack(bytes)?.into_iter().next();
        first.ok_or_else(|| DAMAGED.into())
    }

    /// All shots of a file, in the order of their times.
    pub fn unpack(bytes: &[u8]) -> Result<Vec<Self>, String> {
        let mut rest = bytes;
        let mut take = |count: Option<usize>| {
            let (part, after) = rest.split_at_checked(count?)?;
            rest = after;
            Some(part)
        };
        let mut read = || -> Option<Vec<Self>> {
            take(Some(MAGIC.len())).filter(|magic| magic == MAGIC)?;
            let length = u32::from_le_bytes(take(Some(4))?.try_into().ok()?);
            let header: Header = parse::json::from_slice(take(Some(length as usize))?).ok()?;
            let (mut textures, mut meshes) = (Vec::new(), Vec::new());
            for &[width, height] in &header.textures {
                let size = (width as usize).checked_mul(height as usize);
                textures.push(Arc::new(Texture {
                    name: String::new(),
                    width,
                    height,
                    rgba: take(size.and_then(|n| n.checked_mul(4)))?.to_vec(),
                }));
            }
            for &[corners, indices] in &header.meshes {
                let vertices = take(corners.checked_mul(4 * FLOATS))?;
                let indices = take(indices.checked_mul(4))?;
                meshes.push(Arc::new(MeshData {
                    vertices: vertices.as_chunks().0.iter().map(corner).collect(),
                    indices: words(indices).map(u32::from_le_bytes).collect(),
                }));
            }
            let size = header.sky[0].checked_mul(header.sky[1]);
            let sky = take(size.and_then(|n| n.checked_mul(12)))?;
            let sky = Arc::new(words(sky).map(f32::from_le_bytes).collect());
            let shot = |mut frame: Frame| {
                let (mut used, mut pictures) = (Shared::new(), Shared::new());
                for thing in &mut frame.things {
                    thing.mesh = used.number(meshes.get(thing.mesh)?);
                    if let Some((mesh, _)) = &mut thing.later {
                        *mesh = used.number(meshes.get(*mesh)?);
                    }
                    for map in thing.surface.maps.iter_mut().flatten() {
                        *map = pictures.number(textures.get(*map)?);
                    }
                }
                Some(Self {
                    frame,
                    options: header.options.clone(),
                    textures: pictures.list,
                    meshes: used.list,
                    sky_size: header.sky,
                    sky: Arc::clone(&sky),
                })
            };
            header.frames.into_iter().map(shot).collect()
        };
        read().ok_or_else(|| DAMAGED.into())
    }

    // ---- The picture

    /// The settings of the scene, with `own` ones that win over them.
    pub fn options(&self, own: &Value) -> Result<Options, String> {
        Options::read(&self.options, own)
    }

    /// Prepares the picture. `options` win over the settings of the scene.
    pub fn start(&self, options: &Value) -> Result<Job, String> {
        let start = clock::now();
        let options = self.options(options)?;
        let mut look = self.frame.look.clone();
        options.change(&mut look)?;
        let text = |e: TraceError| e.to_string();
        let mut scene = TraceScene::new();
        for t in &self.textures {
            (scene.add_texture(t.width as usize, t.height as usize, &t.rgba)).map_err(text)?;
        }
        for thing in &self.frame.things {
            let mesh = &self.meshes[thing.mesh];
            let material = material(&thing.surface, thickness(mesh, &thing.transform));
            let material = scene.add_material(material).map_err(text)?;
            let later = thing.later.as_ref();
            let later = later.map(|(mesh, place)| (&*self.meshes[*mesh], *place));
            add_mesh(&mut scene, mesh, later, thing, material).map_err(text)?;
        }
        for lamp in &self.frame.lamps {
            scene.add_light(light(lamp)).map_err(text)?;
        }
        if !self.sky.is_empty() {
            let [width, height] = self.sky_size;
            let sky = Surroundings::new(width, height, self.sky.to_vec());
            let sky = sky.map_err(|e| e.to_string())?;
            (scene.set_sky(&sky, look.sky_strength, look.sky_turn)).map_err(text)?;
        }
        let camera = TraceCamera {
            position: look.position,
            target: look.target,
            up: look.up,
            height: look.height,
            orthographic: look.orthographic,
            aperture: options.aperture,
            focus: options.focus,
        };
        let backdrop = look.backdrop.filter(|_| !options.transparent);
        let settings = TraceSettings {
            transparent: options.transparent || backdrop.is_some(),
            ..options.settings()?
        };
        let whole = [options.width, options.height].map(|v| v as usize);
        let part = options.part()?;
        let tracer = Tracer::part(scene, camera, settings, whole, part).map_err(text)?;
        let ids = self.frame.things.iter().map(|thing| thing.id).collect();
        let spent = clock::now() - start;
        Ok(Job::new(tracer, &options, &look, backdrop, ids, spent))
    }
}

fn thing(item: &Item, meshes: &mut Shared<MeshData>, textures: &mut Shared<Texture>) -> Thing {
    let mut map = |image: &Option<Image>| Some(textures.number(&image.as_ref()?.texture));
    let maps = [&item.base_map, &item.normal_map, &item.orm_map].map(&mut map);
    let m = &item.material;
    Thing {
        id: item.id,
        mesh: meshes.number(&item.mesh),
        transform: item.transform,
        later: None,
        lift: if item.decal { LIFT } else { 0.0 },
        surface: Surface {
            base_color: m.base_color,
            metallic: m.metallic,
            roughness: m.roughness,
            emissive: m.emissive,
            clearcoat: [m.clearcoat, m.clearcoat_roughness],
            normal_strength: m.normal_strength,
            refraction: if item.decal { 1.0 } else { m.refraction },
            uv_scale: m.uv_scale,
            maps,
        },
    }
}

/// The smallest side of a body.
fn thickness(mesh: &MeshData, transform: &Matrix) -> f32 {
    let corners = mesh.vertices.iter().map(|v| v.position);
    let start = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    let [low, high] = corners.fold(start, |[low, high], p| {
        let pick = |of: fn(f32, f32) -> f32, a: Vec3| [0, 1, 2].map(|k| of(a[k], p[k]));
        [pick(f32::min, low), pick(f32::max, high)]
    });
    let side = |k: usize| {
        let [x, y, z, _] = transform[k];
        (high[k] - low[k]) * length([x, y, z])
    };
    side(0).min(side(1)).min(side(2)).max(0.0)
}

/// The renderer of the viewport shows glass by its opacity. Here, light really passes through it,
/// and a body as thick as `thickness` has the color of its material.
fn material(s: &Surface, thickness: f32) -> TraceMaterial {
    let mut base_color = s.base_color.map(|v| v.clamp(0.0, 1.0));
    let mut transmission = 0.0;
    if s.refraction > 1.0 {
        transmission = ((1.0 - base_color[3]) / 0.95).min(1.0);
        base_color[3] = 1.0;
    }
    TraceMaterial {
        base_color,
        metallic: s.metallic.clamp(0.0, 1.0),
        roughness: s.roughness.clamp(0.0, 1.0),
        emissive: s.emissive,
        clearcoat: s.clearcoat[0].clamp(0.0, 1.0),
        clearcoat_roughness: s.clearcoat[1].clamp(0.0, 1.0),
        transmission,
        ior: if transmission > 0.0 {
            s.refraction.clamp(1.01, 4.0)
        } else {
            1.5
        },
        // Sheets have no inside.
        depth: if thickness > 1e-3 { thickness } else { 0.0 },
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
    later: Option<(&MeshData, Matrix)>,
    thing: &Thing,
    material: usize,
) -> Result<(), TraceError> {
    let lists = |mesh: &MeshData| -> (Vec<Vec3>, Vec<Vec3>) {
        let lifted = |v: &MeshVertex| add(v.position, scale(v.normal, thing.lift));
        let corners = mesh.vertices.iter();
        corners.map(|v| (lifted(v), v.normal)).unzip()
    };
    let (positions, normals) = lists(mesh);
    let uvs: Vec<_> = mesh.vertices.iter().map(|v| v.uv).collect();
    let colors: Vec<_> = mesh.vertices.iter().map(|v| v.color).collect();
    let (triangles, _) = mesh.indices.as_chunks::<3>();
    let (moved, turned) = match later {
        Some((end, _)) if !std::ptr::eq(end, mesh) => lists(end),
        _ => (Vec::new(), Vec::new()),
    };
    let mesh = TraceMesh {
        positions: &positions,
        normals: &normals,
        uvs: &uvs,
        colors: &colors,
        triangles,
        transform: thing.transform,
        later: later.map(|(_, transform)| TraceLater {
            positions: &moved,
            normals: &turned,
            transform,
        }),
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

/// An octahedron whose edges are split: 18 corners and 32 triangles after one time, 66 and 128 after
/// two.
fn ball(splits: u32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let mut corners: Vec<Vec3> = Vec::new();
    let mut number = |p: Vec3| {
        let p = scale(p, 1.0 / length(p));
        let known = corners.iter().position(|q| length(sub(*q, p)) < 1e-4);
        known.unwrap_or_else(|| {
            corners.push(p);
            corners.len() - 1
        }) as u32
    };
    let mut faces: Vec<[Vec3; 3]> = Vec::new();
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
        faces.push(tips);
    }
    for _ in 0..splits {
        let split = |[a, b, c]: [Vec3; 3]| {
            let half = |p: Vec3, q: Vec3| {
                let sum = add(p, q);
                scale(sum, 1.0 / length(sum))
            };
            let [ab, bc, ca] = [half(a, b), half(b, c), half(c, a)];
            [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
        };
        faces = faces.into_iter().flat_map(split).collect();
    }
    let triangles = faces
        .into_iter()
        .map(|face| face.map(&mut number))
        .collect();
    (corners, triangles)
}
