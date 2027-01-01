//! Terrain: noise in the shape of a land, rain that carves it, and what was raised or dug by hand.

use super::Solid;
use super::build::Place;
use super::document::{Document, Kind, Node};
use super::shape::{Key, Surface, box_uvs};
use crate::command::Brush;
use crate::viewport::math::{Vec3, Y, cross, mix, sub, unit};
use algorithms::images::erosion::{Rain, Terrain};
use algorithms::images::noise::{NoiseKind, Recipe, noise};
use collision::HeightField;
use parse::json::{FromJson, JsonError, ToJson, Value, json};
use std::sync::Arc;

/// Most corners along a side.
pub const MOST: u32 = 256;
/// Drops for each corner in the strongest rain.
const DROPS: f32 = 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Land {
    #[default]
    Hills,
    Mountains,
    Dunes,
    Volcano,
    Island,
    Canyon,
    Flat,
}

/// Colors by height and slope, on top of the color of the material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Cover {
    None,
    #[default]
    Meadow,
    Snow,
    Desert,
    Ash,
}

/// What was raised by hand, in m for each corner. Clones share it.
#[derive(Clone)]
pub struct Hand(Arc<Raised>);

#[derive(Default)]
struct Raised {
    key: u64,
    count: [usize; 2],
    by: Vec<f32>,
}

#[derive(ToJson, FromJson)]
struct Written {
    count: [u32; 2],
    heights: Vec<f32>,
}

impl Default for Hand {
    fn default() -> Self {
        Self(Arc::new(Raised::default()))
    }
}

impl std::fmt::Debug for Hand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Hand({:x})", self.0.key)
    }
}

impl PartialEq for Hand {
    fn eq(&self, other: &Self) -> bool {
        self.0.key == other.0.key
    }
}

impl ToJson for Hand {
    fn to_json(&self) -> Value {
        let written = Written {
            count: self.0.count.map(|n| n as u32),
            heights: self.0.by.clone(),
        };
        written.to_json()
    }
}

impl FromJson for Hand {
    fn from_json(value: Value) -> Result<Self, JsonError> {
        let Written { count, heights } = Written::from_json(value)?;
        Self::new(count, heights).map_err(JsonError::new)
    }
}

impl Hand {
    fn new(count: [u32; 2], by: Vec<f32>) -> Result<Self, String> {
        let [nx, nz] = count.map(|n| n as usize);
        if nx < 2 || nz < 2 || nx.max(nz) > 4096 || nx * nz != by.len() {
            return Err(format!(
                "{} heights do not fit into a grid of {nx} × {nz}",
                by.len()
            ));
        }
        if !by.iter().all(|h| h.abs() < 1e5) {
            return Err("A height is not a number, or too large".into());
        }
        let mut key = Key::new();
        count.iter().for_each(|n| key.add(u64::from(*n)));
        by.iter().for_each(|h| key.number(*h));
        Ok(Self(Arc::new(Raised {
            key: key.done(),
            count: [nx, nz],
            by,
        })))
    }

    pub fn bytes(&self) -> usize {
        size_of_val(self.0.by.as_slice())
    }

    pub fn is_empty(&self) -> bool {
        self.0.by.is_empty()
    }

    /// The heights on another grid over the same land.
    fn over(&self, [nx, nz]: [usize; 2]) -> Vec<f32> {
        let Raised { count, by, .. } = &*self.0;
        if by.is_empty() || *count == [nx, nz] {
            return if by.is_empty() {
                vec![0.0; nx * nz]
            } else {
                by.clone()
            };
        }
        let split = |i: usize, n: usize, own: usize| {
            let at = i as f32 / (n - 1) as f32 * (own - 1) as f32;
            let low = (at as usize).min(own - 2);
            (low, at - low as f32)
        };
        (0..nx * nz)
            .map(|k| {
                let ((i, u), (j, v)) = (split(k % nx, nx, count[0]), split(k / nx, nz, count[1]));
                let at = |i: usize, j: usize| by[j * count[0] + i];
                let row = |j: usize| at(i, j) + u * (at(i + 1, j) - at(i, j));
                row(j) + v * (row(j + 1) - row(j))
            })
            .collect()
    }
}

/// How this land looks at first.
pub fn usual(land: Land) -> Kind {
    let mut kind = Kind::Terrain {
        size: [24.0; 3],
        cells: 128,
        land,
        seed: 1,
        hills: 3.0,
        rough: 0.5,
        rain: 0.0,
        cover: Cover::Meadow,
        hand: Hand::default(),
    };
    dress(&mut kind);
    kind
}

/// Gives a terrain the relief, the rain and the colors that belong to its kind of land.
pub fn dress(kind: &mut Kind) {
    let Kind::Terrain {
        size,
        land,
        hills,
        rough,
        rain,
        cover,
        ..
    } = kind
    else {
        return;
    };
    let relief;
    (relief, *hills, *rough, *rain, *cover) = match land {
        Land::Hills => (0.12, 3.0, 0.42, 0.2, Cover::Meadow),
        Land::Mountains => (0.34, 3.0, 0.5, 0.6, Cover::Snow),
        Land::Dunes => (0.08, 3.0, 0.35, 0.0, Cover::Desert),
        Land::Volcano => (0.3, 5.0, 0.5, 0.3, Cover::Ash),
        Land::Island => (0.16, 3.0, 0.5, 0.4, Cover::Meadow),
        Land::Canyon => (0.2, 4.0, 0.5, 0.2, Cover::Desert),
        Land::Flat => (0.04, 3.0, 0.5, 0.0, Cover::Meadow),
    };
    size[1] = (10.0 * relief * size[0].max(size[2])).round() / 10.0;
}

pub fn take_hand(kind: &mut Kind) -> Option<Hand> {
    match kind {
        Kind::Terrain { hand, .. } => Some(std::mem::take(hand)),
        _ => None,
    }
}

pub fn give_hand(kind: &mut Kind, given: Option<Hand>) {
    if let (Kind::Terrain { hand, .. }, Some(given)) = (kind, given) {
        *hand = given;
    }
}

/// Equal for terrains with the same [`bare`] heights.
pub fn bare_key(kind: &Kind) -> u64 {
    let mut key = Key::new();
    if let Kind::Terrain {
        size,
        cells,
        land,
        seed,
        hills,
        rough,
        rain,
        ..
    } = kind
    {
        key.look(&(size[0], size[2], cells, land, seed, hills, rough, rain));
    }
    key.done()
}

/// Corners along x and z.
pub fn count(size: Vec3, cells: u32) -> [usize; 2] {
    let long = size[0].max(size[2]).max(1e-6);
    [size[0], size[2]].map(|side| {
        let cells = side / long * cells.clamp(2, MOST) as f32;
        (cells.round() as usize).max(2) + 1
    })
}

fn ramp(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The height of a land at a place from 0 to 1 along both sides. Only the differences count.
fn height(land: Land, seed: u32, hills: f32, rough: f32, [x, z]: [f32; 2]) -> f32 {
    let layer = |kind, scale: f32, shift: u32| {
        let recipe = Recipe {
            kind,
            seed: seed.wrapping_add(shift),
            layers: 6,
            gain: f64::from(rough),
            warp: 1.0,
        };
        let at = |v: f32| f64::from(scale * v) + 7.31;
        noise(&recipe, at(x), at(z)) as f32
    };
    let from_middle = (2.0 * x - 1.0).hypot(2.0 * z - 1.0);
    match land {
        Land::Flat => 1.0,
        Land::Hills => layer(NoiseKind::Layers, hills, 0),
        Land::Mountains => {
            let ridges = layer(NoiseKind::Ridges, 0.6 * hills, 0);
            ridges * (0.3 + layer(NoiseKind::Layers, 0.5 * hills, 1))
        }
        Land::Dunes => {
            // Wind pushes the sand up a long slope, and it slides down the short one behind.
            let at = 1.6 * hills * x + 1.3 * layer(NoiseKind::Perlin, 0.7 * hills, 0);
            let part = at.rem_euclid(1.0);
            let wave = ramp(0.0, 0.72, part) * (1.0 - ramp(0.72, 1.0, part));
            wave * (0.35 + 0.65 * layer(NoiseKind::Perlin, 0.6 * hills, 1))
        }
        Land::Volcano => {
            let gullies = layer(NoiseKind::Ridges, 1.4 * hills, 0) - 0.5;
            let r = from_middle * (1.0 + 0.12 * rough * gullies);
            let cone = (1.0 - r).max(0.0).powf(1.7);
            // The rim is lower on one side, where the lava leaves.
            let rim = 0.17;
            let crater = 0.5 * (1.0 - (r / rim).powi(2)).max(0.0);
            let notch = ramp(0.55, 0.95, (2.0 * z - 1.0) / from_middle.max(1e-3));
            let channel = 0.13 * notch * ramp(0.02, 0.1, from_middle) * ramp(0.9, 0.2, r);
            cone - crater - channel + 0.02 * layer(NoiseKind::Layers, 2.0 * hills, 1)
        }
        Land::Island => {
            let dome = ramp(1.0, 0.25, from_middle);
            dome * (0.25 + 0.75 * layer(NoiseKind::Layers, hills, 0))
        }
        Land::Canyon => {
            let bend = 0.3 * (layer(NoiseKind::Perlin, 0.5 * hills, 0) - 0.5);
            let side = (x - 0.5 - 0.13 * (4.5 * z).sin() - bend).abs();
            let wall = ramp(0.04, 0.3, side + 0.08 * layer(NoiseKind::Layers, hills, 1));
            // Hard layers of rock stay as steps.
            let steps = 5.0 * wall;
            let step = steps.floor() + ramp(0.55, 1.0, steps.fract());
            step / 5.0 + 0.06 * layer(NoiseKind::Layers, 2.0 * hills, 2)
        }
    }
}

/// What the noise and the rain make, from 0 to 1.
pub fn bare(kind: &Kind) -> Vec<f32> {
    let Kind::Terrain {
        size,
        cells,
        land,
        seed,
        hills,
        rough,
        rain,
        ..
    } = kind
    else {
        return Vec::new();
    };
    let [nx, nz] = count(*size, *cells);
    let long = size[0].max(size[2]).max(1e-6);
    // Round lands fill the sides, whatever the length of each. In the others, a hill is a hill.
    let whole = matches!(land, Land::Volcano | Land::Island | Land::Canyon);
    let share = [size[0], size[2]].map(|s| if whole { 1.0 } else { s / long });
    let at = |k: usize| {
        [
            share[0] * (k % nx) as f32 / (nx - 1) as f32,
            share[1] * (k / nx) as f32 / (nz - 1) as f32,
        ]
    };
    let heights = (0..nx * nz).map(|k| height(*land, *seed, *hills, *rough, at(k)));
    if *land == Land::Flat {
        return heights.collect();
    }
    let mut heights = spread(heights.collect());
    if *rain > 0.0 {
        let first = heights.iter().map(|h| f64::from(*h)).collect();
        let mut ground = Terrain::new(nx, nz, first, u64::from(*seed) + 1);
        let drops = DROPS * rain * (nx * nz) as f32;
        ground.rain(drops as usize, &Rain::default());
        heights = spread(ground.heights().iter().map(|h| *h as f32).collect());
    }
    heights
}

/// From 0 for the lowest to 1 for the highest.
fn spread(mut heights: Vec<f32>) -> Vec<f32> {
    let low = heights.iter().copied().fold(f32::MAX, f32::min);
    let high = heights.iter().copied().fold(f32::MIN, f32::max);
    let scale = 1.0 / (high - low).max(1e-6);
    heights.iter_mut().for_each(|h| *h = (*h - low) * scale);
    heights
}

const EARTH: Vec3 = [0.16, 0.115, 0.08];

/// The color of the ground at a share of the height, where `steep` is 0 for a flat place.
fn tone(cover: Cover, high: f32, steep: f32) -> Vec3 {
    let meadow = || {
        let grass = mix([0.10, 0.19, 0.035], [0.23, 0.27, 0.075], high);
        mix(grass, [0.24, 0.215, 0.19], ramp(0.1, 0.3, steep))
    };
    match cover {
        Cover::None => [1.0; 3],
        Cover::Meadow => meadow(),
        Cover::Snow => {
            let snow = ramp(0.42, 0.62, high) * (1.0 - ramp(0.25, 0.45, steep));
            mix(meadow(), [0.86, 0.89, 0.94], snow)
        }
        Cover::Desert => {
            let sand = mix([0.52, 0.31, 0.15], [0.74, 0.51, 0.29], high);
            mix(sand, [0.4, 0.17, 0.085], ramp(0.12, 0.4, steep))
        }
        Cover::Ash => {
            let ash = mix([0.075, 0.068, 0.065], [0.05, 0.043, 0.042], high);
            mix(ash, [0.17, 0.075, 0.05], ramp(0.72, 0.95, high))
        }
    }
}

/// The ground row after row, and then walls and a bottom, so that it is a closed block.
pub fn surface(kind: &Kind, bare: &[f32]) -> Option<Surface> {
    let Kind::Terrain {
        size,
        cells,
        cover,
        hand,
        ..
    } = kind
    else {
        return None;
    };
    let grid = count(*size, *cells);
    let heights = bare.iter().zip(hand.over(grid));
    let heights = heights.map(|(bare, hand)| bare * size[1] + hand).collect();
    let spacing = [0, 1].map(|k| size[2 * k] / (grid[k] - 1) as f32);
    let field = HeightField::new(grid, spacing, heights)?;
    let [nx, nz] = grid;
    let mut points: Vec<Vec3> = (0..nx * nz).map(|k| field.corner(k % nx, k / nx)).collect();
    let mut triangles: Vec<_> = field.triangles().map(|t| t.map(|i| i as u32)).collect();

    let bounds = field.aabb();
    let [low, high] = [bounds.min[1], bounds.max[1]];
    let normals = (0..nx * nz).map(|k| {
        let near = |i: usize, step: usize, n: usize| {
            let at = i / step % n;
            (
                i - step * usize::from(at > 0),
                i + step * usize::from(at + 1 < n),
            )
        };
        let ((a, b), (c, d)) = (near(k, 1, nx), near(k, nx, nz));
        let along = |from: usize, to: usize| sub(points[to], points[from]);
        unit(cross(along(c, d), along(a, b))).unwrap_or(Y)
    });
    let normals: Vec<Vec3> = normals.collect();
    let tones = points.iter().zip(&normals).map(|(p, normal)| {
        let share = (p[1] - low) / (high - low).max(1e-6);
        tone(*cover, share, 1.0 - normal[1])
    });
    let tones: Vec<Vec3> = tones.collect();
    let ground = triangles.len();

    let along_x = |j: usize| (0..nx - 1).map(move |i| j * nx + i);
    let along_z = |i: usize| (0..nz - 1).map(move |j| j * nx + i);
    let there = along_x(0).chain(along_z(nx - 1));
    let back = along_x(nz - 1).map(|k| k + 1).rev();
    let ring: Vec<usize> = there
        .chain(back)
        .chain(along_z(0).map(|k| k + nx).rev())
        .collect();
    let first = points.len() as u32;
    let floor = low.min(0.0) - 0.04 * size[0].max(size[2]);
    let n = ring.len() as u32;
    for (i, top) in ring.iter().enumerate() {
        let [x, _, z] = points[*top];
        points.push([x, floor, z]);
        let (i, next) = (i as u32, (i as u32 + 1) % n);
        let (a, b) = (*top as u32, ring[next as usize] as u32);
        let (c, d) = (first + i, first + next);
        triangles.extend([[a, b, d], [a, d, c], [c, d, first + n]]);
    }
    points.push([0.0, floor, 0.0]);
    let earth = if *cover == Cover::None {
        [1.0; 3]
    } else {
        EARTH
    };
    let mut surface = Surface {
        points,
        triangles,
        ..Surface::default()
    };
    for t in 0..surface.triangles.len() {
        let corners = surface.corners(t);
        if t < ground {
            // Seen from above, so that a texture has no seams.
            surface.uvs.push(corners.map(|[x, _, z]| [x, z]));
            let of = surface.triangles[t].map(|i| i as usize);
            surface.normals.push(of.map(|i| normals[i]));
            surface.tones.push(of.map(|i| tones[i]));
        } else {
            let [a, b, c] = corners;
            let normal = unit(cross(sub(b, a), sub(c, a))).unwrap_or(Y);
            surface.uvs.push(box_uvs(corners));
            surface.normals.push([normal; 3]);
            surface.tones.push([earth; 3]);
        }
    }
    Some(surface)
}

/// What things collide with: the same points as in the picture.
pub fn field(kind: &Kind, surface: &Surface, scale: Vec3) -> Option<HeightField> {
    let Kind::Terrain { size, cells, .. } = kind else {
        return None;
    };
    let grid = count(*size, *cells);
    let ground = surface.points.get(..grid[0] * grid[1])?;
    let spacing = [0, 1].map(|k| scale[2 * k] * size[2 * k] / (grid[k] - 1) as f32);
    HeightField::new(
        grid,
        spacing,
        ground.iter().map(|p| p[1] * scale[1]).collect(),
    )
}

/// Distance from a place to a line, both seen from above, and the height of the line there.
fn nearest(line: &[Vec3], [x, z]: [f32; 2]) -> (f32, f32) {
    let to = |[px, py, pz]: Vec3| ((px - x).hypot(pz - z), py);
    let first = to(line[0]);
    line.windows(2).fold(first, |best, ends| {
        let [a, b] = [ends[0], ends[1]];
        let way = sub(b, a);
        let long = way[0] * way[0] + way[2] * way[2];
        let t = ((x - a[0]) * way[0] + (z - a[2]) * way[2]) / long.max(1e-12);
        let found = to(mix(a, b, t.clamp(0.0, 1.0)));
        if found.0 < best.0 { found } else { best }
    })
}

impl Solid {
    pub(crate) fn terrain(&self, id: Option<u32>, selection: &[u32]) -> Result<Node, String> {
        let is_one = |id: &u32| {
            let node = self.scene().node(*id);
            node.is_some_and(|n| matches!(n.kind, Kind::Terrain { .. }))
        };
        let all = || {
            let ids: Vec<u32> = self
                .scene()
                .nodes
                .iter()
                .map(|n| n.id)
                .filter(is_one)
                .collect();
            <[u32; 1]>::try_from(ids).ok().map(|[id]| id)
        };
        let id = id.or_else(|| selection.iter().copied().find(is_one));
        let id = id.or_else(all).ok_or("Select a terrain first")?;
        if !is_one(&id) {
            return Err(format!("Object {id} is not a terrain"));
        }
        self.scene().get(id).map(|node| Node::clone(node))
    }

    pub(crate) fn reshape(&mut self, mut node: Node, by: Vec<f32>) -> Result<Value, String> {
        if node.locked {
            return Err("Unlock the terrain before editing it".into());
        }
        let id = node.id;
        if let Kind::Terrain {
            size, cells, hand, ..
        } = &mut node.kind
        {
            *hand = if by.is_empty() {
                Hand::default()
            } else {
                Hand::new(count(*size, *cells).map(|n| n as u32), by)?
            };
        }
        self.patch_terrain(vec![Arc::new(node)])?;
        Ok(json!({ "id": id }))
    }

    pub(crate) fn restore_terrain(&mut self, doc: &Document) -> Result<(), String> {
        let mut changes = Vec::new();
        for node in &doc.nodes {
            if matches!(node.kind, Kind::Terrain { .. })
                && self.scene().get(node.id)?.kind != node.kind
            {
                changes.push(node.clone());
            }
        }
        self.patch_terrain(changes)
    }

    fn patch_terrain(&mut self, nodes: Vec<Arc<Node>>) -> Result<(), String> {
        if nodes.is_empty() {
            return Ok(());
        }
        // A batch can include a terrain that has not been built yet.
        if matches!(self.gathers, Some(Some(_))) {
            for node in nodes {
                let slot = self.doc.index(node.id).ok_or("Missing terrain in batch")?;
                self.doc.nodes[slot] = node;
            }
            self.gathers = Some(Some(true));
            return Ok(());
        }
        let mut ready = Vec::new();
        for node in nodes {
            let form = self
                .store
                .get_mut()
                .form(&node.kind)
                .ok_or("Invalid terrain surface")?;
            let field = field(&node.kind, &form.surface, node.transform.scale)
                .ok_or("Invalid terrain collision grid")?;
            let actor = self
                .cast
                .actors
                .iter()
                .position(|a| a.id == node.id && a.parts.len() == 1)
                .ok_or("Terrain has no collision body")?;
            ready.push((node, actor, form, field));
        }
        // Branch from replay only once every replacement is valid.
        self.go_on();
        self.build += 1;
        self.structure += 1;
        let cast = Arc::make_mut(&mut self.cast);
        (cast.build, cast.structure) = (self.build, self.structure);
        for (node, actor, form, field) in ready {
            let part = &mut cast.actors[actor].parts[0];
            part.form = form;
            let body = part.body;
            let state = &mut self.world.state;
            let terrain = &mut state.rigid_bodies[body];
            let before = terrain.world_shape().aabb();
            terrain.shape = physics::CollisionShape::HeightField(Arc::new(field));
            if let (Some(old), Some(new)) = (before, terrain.world_shape().aabb()) {
                let bounds = old.union(&new).expand(state.config.contact_margin);
                for other in &mut state.rigid_bodies {
                    if !other.is_kinematic()
                        && other
                            .world_shape()
                            .aabb()
                            .is_some_and(|b| bounds.intersects(&b))
                    {
                        other.wake();
                    }
                }
            }
            self.world
                .integrator
                .rigid_contacts
                .retain(|c| c.body_a != body && c.body_b != body);
            self.world
                .integrator
                .particle_contacts
                .retain(|c| c.body != body);
            for doc in [&mut self.doc, &mut cast.doc] {
                if let Some(slot) = doc.index(node.id) {
                    Arc::make_mut(&mut doc.nodes[slot]).kind = node.kind.clone();
                }
            }
        }
        self.pulls.clear();
        *self.key.get_mut() = None;
        Ok(())
    }

    pub(crate) fn dab_terrain(
        &mut self,
        command: &crate::command::Command,
        selection: &[u32],
    ) -> Result<Value, String> {
        let crate::command::Command::Sculpt {
            id,
            points,
            brush,
            radius,
            amount,
        } = command
        else {
            return Err("Expected a 3D sculpt command".into());
        };
        self.sculpt((*id, selection), points, *brush, *radius, *amount, true)
    }

    /// Shapes the ground along a line in the world.
    pub(super) fn sculpt(
        &mut self,
        (id, selection): (Option<u32>, &[u32]),
        points: &[Vec3],
        brush: Brush,
        radius: Option<f32>,
        amount: Option<f32>,
        dabs: bool,
    ) -> Result<Value, String> {
        let node = self.terrain(id, selection)?;
        let Kind::Terrain {
            size, cells, hand, ..
        } = &node.kind
        else {
            return Err("This is not a terrain".into());
        };
        let radius = radius.unwrap_or(0.1 * size[0].max(size[2]));
        let gentle = matches!(brush, Brush::Smooth | Brush::Flatten);
        let amount = amount.unwrap_or(if gentle { 0.5 } else { 0.25 * radius });
        if !(radius > 0.0 && radius < 1e4 && amount.abs() < 1e4) {
            return Err("The radius and the amount of a brush are numbers above 0".into());
        }
        if points.is_empty() || points.len() > 1000 {
            return Err("A stroke has 1 to 1000 points".into());
        }
        if !points.iter().flatten().all(|x| x.is_finite()) {
            return Err("Brush coordinates must be finite".into());
        }
        let place = self.place(node.id).unwrap_or(Place::of(&node.transform));
        let scale = node.transform.scale;
        let back = place.back();
        let line: Vec<Vec3> = points.iter().map(|p| back.apply(*p)).collect();
        let grid = count(*size, *cells);
        let nx = grid[0];
        let form = self.store.get_mut().form(&node.kind);
        let form = form.ok_or("This terrain has no surface")?;
        let ground = &form.surface.points[..nx * grid[1]];
        let mut by = hand.over(grid);
        let mut levels: Vec<_> = ground.iter().map(|p| p[1]).collect();
        let mut changes = Vec::new();
        let width = if dabs { 1 } else { line.len() };
        for path in line.chunks(width) {
            // Every sample of a smoothing dab sees the same neighbouring heights.
            let range = |axis: usize, n: usize| {
                if !dabs {
                    return 0..n;
                }
                let origin = ground[0][axis] * scale[axis];
                let step = size[axis] * scale[axis] / (n - 1) as f32;
                let center = path[0][axis] - origin;
                let low = ((center - radius) / step).floor() as usize;
                let high = ((center + radius) / step).ceil() as usize;
                low..high.saturating_add(1).min(n)
            };
            for j in range(2, grid[1]) {
                for i in range(0, nx) {
                    let k = j * nx + i;
                    let p = ground[k];
                    let (gap, level) = nearest(path, [p[0] * scale[0], p[2] * scale[2]]);
                    let inner = 1.0 - (gap / radius).powi(2);
                    if inner <= 0.0 {
                        continue;
                    }
                    let share = inner * inner;
                    let delta = match brush {
                        Brush::Raise => share * amount / scale[1],
                        Brush::Lower => -share * amount / scale[1],
                        Brush::Flatten => {
                            (share * amount).min(1.0) * (level / scale[1] - levels[k])
                        }
                        Brush::Smooth => {
                            let mut sum = 0.0;
                            let mut total = 0.0;
                            for n in [
                                i.checked_sub(1).map(|_| k - 1),
                                (i + 1 < nx).then_some(k + 1),
                                j.checked_sub(1).map(|_| k - nx),
                                (j + 1 < grid[1]).then_some(k + nx),
                            ]
                            .into_iter()
                            .flatten()
                            {
                                sum += levels[n];
                                total += 1.0;
                            }
                            (share * amount).min(1.0) * (sum / total - levels[k])
                        }
                    };
                    changes.push((k, delta));
                }
            }
            for (k, delta) in changes.drain(..) {
                by[k] += delta;
                levels[k] += delta;
            }
        }
        self.reshape(node, by)
    }

    pub(super) fn set_profile_3d(
        &mut self,
        id: Option<u32>,
        selection: &[u32],
        heights: &[f32],
    ) -> Result<Value, String> {
        let id = match (id, selection) {
            (Some(id), _) => id,
            (None, [id]) => *id,
            _ => return Err("Select one terrain".into()),
        };
        let node = self.terrain(Some(id), selection)?;
        if node.locked {
            return Err("Unlock the terrain before editing it".into());
        }
        let Kind::Terrain { size, cells, .. } = &node.kind else {
            return Err("Select a terrain".into());
        };
        let [nx, nz] = count(*size, *cells);
        if heights.is_empty() {
            return self.reshape(node, Vec::new());
        }
        if heights.len() != nx * nz {
            return Err(format!(
                "Expected {nx} × {nz} heights, got {}",
                heights.len()
            ));
        }
        let by = heights
            .iter()
            .zip(bare(&node.kind))
            .map(|(y, b)| y - b * size[1])
            .collect();
        self.reshape(node, by)
    }

    /// Replaces the land by heights in m, row after row along x.
    pub(super) fn set_heights(
        &mut self,
        (id, selection): (Option<u32>, &[u32]),
        given: [u32; 2],
        heights: &[f32],
    ) -> Result<Value, String> {
        let mut node = self.terrain(id, selection)?;
        let new = Hand::new(given, heights.to_vec())?;
        let Kind::Terrain {
            size, cells, land, ..
        } = &mut node.kind
        else {
            return Err("This is not a terrain".into());
        };
        *land = Land::Flat;
        *cells = (given[0].max(given[1]) - 1).clamp(2, MOST);
        let mut by = new.over(count(*size, *cells));
        by.iter_mut().for_each(|h| *h -= size[1]);
        self.reshape(node, by)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;

    #[test]
    fn excavation_preserves_motion_and_branches_from_the_shown_ground() {
        let mut s = Solid::with(Document::sandbox());
        s.open_scene("excavation").unwrap();
        let restarts = s.restarts;
        let original = s.doc.clone();
        let land = s.terrain(None, &[]).unwrap().id;
        let ground = s.cast.actor(land).unwrap().parts[0].body;
        let ball = s
            .world
            .state
            .rigid_bodies
            .iter()
            .position(|b| !b.is_kinematic() && b.x[0] == 0.0)
            .unwrap();
        let height = |s: &Solid| {
            let physics::CollisionShape::HeightField(field) =
                &s.world.state.rigid_bodies[ground].shape
            else {
                panic!()
            };
            let [nx, nz] = field.count();
            field.corner(nx / 2, nz / 2)[1]
        };
        let touching = |s: &Solid| {
            s.world.integrator.rigid_contacts.iter().any(|c| {
                (c.body_a, c.body_b) == (ground, ball) || (c.body_b, c.body_a) == (ground, ball)
            })
        };
        for _ in 0..240 {
            s.advance_one();
        }
        assert!(touching(&s));
        let before = s.capture_pose();
        let dig = |amount| Command::Sculpt {
            id: Some(land),
            points: vec![[0.0, 1.5, 0.0]; 2],
            brush: Brush::Lower,
            radius: Some(1.5),
            amount: Some(amount),
        };
        let other = s
            .world
            .state
            .rigid_bodies
            .iter()
            .position(|b| !b.is_kinematic() && b.x[0] > 1.0)
            .unwrap();
        s.world.state.rigid_bodies[other].v = [0.0, 1.0, 0.0];
        let address = s.world.state.rigid_bodies.as_ptr();
        s.dab_terrain(&dig(0.25), &[]).unwrap();
        assert_eq!(address, s.world.state.rigid_bodies.as_ptr());
        assert_eq!(height(&s), 1.0);
        assert_eq!(s.world.state.rigid_bodies[other].v, [0.0, 1.0, 0.0]);
        assert!(!touching(&s));
        s.advance_one();
        assert!(s.world.state.rigid_bodies[ball].v[1] < 0.0);
        for _ in 0..240 {
            s.advance_one();
        }
        assert!(touching(&s));
        // It rolls off the center of the hollow. Measure the gap at its resting point.
        let physics::CollisionShape::HeightField(field) = &s.world.state.rigid_bodies[ground].shape
        else {
            unreachable!()
        };
        let position = s.world.state.rigid_bodies[ball].x;
        let (gap, _) = field.closest(position);
        assert!(
            position[1] < 1.5 && (gap - 0.4).abs() < 0.01,
            "{position:?}, {gap}"
        );
        let after = s.capture_pose();
        assert!(after.shared_bytes().1 > before.shared_bytes().1);
        let step = s.steps;
        s.restore_terrain(&original).unwrap();
        assert_eq!(height(&s), 1.5);
        assert_eq!(s.steps, step);
        s.show_pose(&after);
        assert_eq!(height(&s), 1.0);
        s.show_pose(&before);
        assert_eq!(height(&s), 1.5);
        assert!(s.dab_terrain(&dig(f32::NAN), &[]).is_err());
        assert!(s.shown.is_some());
        s.dab_terrain(&dig(0.125), &[]).unwrap();
        assert_eq!(height(&s), 1.25);
        assert_eq!(s.steps, before.step());
        assert_eq!(s.restarts, restarts);
    }
}
