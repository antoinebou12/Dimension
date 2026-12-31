//! Liquids: their numbers, how they look, and the surface around their drops.

use super::Solid;
use super::document::{Color, FluidView, Kind, Material, Node};
use super::draw::{matrix, paint, tint};
use super::props::Options;
use super::shape::Key;
use super::store::{Store, limit};
use crate::space::{Drawing, Item};
use crate::viewport::math::{Vec3, add, length, scale};
use geometry::LiquidSurface;
use parse::json::Value;
use physics::{Flow, Fluid, Heat, LIQUIDS, Liquid, PhysicsWorld, RigidBody};
use render::studio::{MeshData, MeshVertex, Particle};
use std::ops::Range;
use std::sync::Arc;

/// Radius of a drop, in spacings.
pub const DROP: f32 = 0.55;
/// Below this, in °C, nothing glows.
const DARK: f32 = 480.0;
const ROOM: f32 = 20.0;
/// So many times as high as it was, a block may get where it has no room.
const HIGHEST: usize = 6;

pub const NAMES: Options = &[
    ("water", "Water", "water"),
    ("oil", "Oil", "oil"),
    ("honey", "Honey", "honey"),
    ("ketchup", "Ketchup", "bottle"),
    ("toothpaste", "Toothpaste", "tube"),
    ("starch", "Starch", "bowl"),
    ("concrete", "Concrete", "bricks"),
    ("lava", "Lava", "lava"),
];

/// The surface of one liquid, and the memory to build the next one.
#[derive(Default)]
pub struct Flowing {
    key: u64,
    mesh: Arc<MeshData>,
    surface: LiquidSurface,
}

pub fn named(name: &str) -> Option<&'static Liquid> {
    LIQUIDS.iter().find(|l| l.name == name)
}

/// A block of a liquid.
pub fn pool(liquid: &Liquid, count: [u32; 3], spacing: f32) -> Kind {
    let [temperature, decade] = liquid.hot.unwrap_or([ROOM, 0.0]);
    Kind::Water {
        count,
        spacing,
        density: liquid.density,
        viscosity: 0.01,
        thickness: liquid.flow.thickness,
        yield_stress: liquid.flow.yield_stress,
        power: liquid.flow.power,
        grip: liquid.grip,
        temperature,
        decade,
        cooling: if liquid.hot.is_some() { 0.3 } else { 0.0 },
        drops: false,
    }
}

pub fn material(name: &str) -> Material {
    let clear = |color: u32, clear: f32, ior: f32| Material {
        color: Color::of(color),
        roughness: 0.04,
        glass: 1.0,
        ior,
        clear,
        ..Material::default()
    };
    let thick = |color: u32, roughness: f32, coat: f32| Material {
        color: Color::of(color),
        roughness,
        coat,
        ..Material::default()
    };
    match name {
        "oil" => clear(0xf2cf4a, 0.35, 1.47),
        "honey" => clear(0xe99a1c, 0.1, 1.49),
        "ketchup" => thick(0xa5150a, 0.3, 0.6),
        "toothpaste" => thick(0x9fe3dc, 0.4, 0.3),
        "starch" => thick(0xf3ecdb, 0.35, 0.2),
        "concrete" => thick(0x8f8d88, 0.85, 0.0),
        "lava" => Material {
            glow: 9.0,
            glow_color: Color::of(0xff5512),
            ..thick(0x2b201c, 0.9, 0.0)
        },
        _ => clear(0x8fd3e6, 1.2, 1.33),
    }
}

/// The liquid with the numbers of this node.
pub fn name_of(kind: &Kind) -> Option<&'static str> {
    let Kind::Water { count, spacing, .. } = kind else {
        return None;
    };
    let same = |l: &&Liquid| {
        let mut own = pool(l, *count, *spacing);
        if let (
            Kind::Water {
                viscosity, drops, ..
            },
            Kind::Water {
                viscosity: to,
                drops: shown,
                ..
            },
        ) = (kind, &mut own)
        {
            (*to, *shown) = (*viscosity, *drops);
        }
        own == *kind
    };
    LIQUIDS.iter().find(same).map(|l| l.name)
}

pub fn choose(node: &mut Node, value: &Value) -> Result<(), String> {
    let Kind::Water {
        count,
        spacing,
        drops: shown,
        ..
    } = node.kind
    else {
        return Err(format!("water.liquid: {} is no liquid", node.name));
    };
    if value == "custom" {
        return Ok(());
    }
    let liquid = value.as_str().and_then(named).ok_or_else(|| {
        let names: Vec<&str> = LIQUIDS.iter().map(|l| l.name).collect();
        format!("water.liquid: {value} is not one of {}", names.join(", "))
    })?;
    node.kind = pool(liquid, count, spacing);
    if let Kind::Water { drops, .. } = &mut node.kind {
        *drops = shown;
    }
    node.material = material(liquid.name);
    Ok(())
}

/// Puts the drops that start inside of something fixed on top of the block, because they would burst
/// out of it. `up` goes from one layer to the next.
pub fn make_room(world: &mut PhysicsWorld, drops: Range<usize>, count: [usize; 3], up: Vec3) {
    let state = &mut world.state;
    let fixed: Vec<_> = state
        .rigid_bodies
        .iter()
        .filter(|b| b.inv_mass == 0.0)
        .map(RigidBody::world_shape)
        .collect();
    let drops = &mut state.particles[drops];
    let start: &Vec<Vec3> = &drops.iter().map(|p| p.x).collect();
    let least = 0.5 * drops.first().map_or(0.0, |p| p.radius);
    let is_free = |x: &Vec3| fixed.iter().all(|shape| shape.closest(*x).0 > least);
    let [wide, high, deep] = count;
    let mut above = (high..HIGHEST * high).flat_map(|layer| {
        let bottom = (0..wide * deep).map(|k| start[k / wide * high * wide + k % wide]);
        bottom.map(move |x| add(x, scale(up, layer as f32)))
    });
    for (drop, x) in drops.iter_mut().zip(start) {
        if !is_free(x) {
            let Some(place) = above.find(is_free) else {
                return;
            };
            drop.x = place;
        }
    }
}

/// Gives a fluid the numbers of its node.
pub fn fill(fluid: &mut Fluid, kind: &Kind) {
    let Kind::Water {
        viscosity,
        thickness,
        yield_stress,
        power,
        grip,
        temperature,
        decade,
        cooling,
        ..
    } = *kind
    else {
        return;
    };
    fluid.viscosity = viscosity;
    fluid.grip = grip;
    fluid.flow = (thickness > 0.0 || yield_stress > 0.0).then_some(Flow {
        yield_stress,
        thickness,
        power,
    });
    fluid.heat = (decade > 0.0).then(|| Heat {
        temperatures: vec![temperature; fluid.num_particles],
        air: ROOM,
        cooling,
        conduction: 1e-3,
        reference: temperature,
        decade,
    });
}

/// From dark blue over green and yellow to red.
fn heat_color(share: f32) -> [f32; 4] {
    const STOPS: [Vec3; 5] = [
        [0.02, 0.05, 0.5],
        [0.0, 0.45, 0.8],
        [0.05, 0.65, 0.15],
        [0.95, 0.65, 0.02],
        [0.8, 0.02, 0.01],
    ];
    let at = share.clamp(0.0, 1.0) * 4.0;
    let i = (at as usize).min(3);
    let t = at - i as f32;
    let [r, g, b] = [0, 1, 2].map(|k| STOPS[i][k] + t * (STOPS[i + 1][k] - STOPS[i][k]));
    [r, g, b, 1.0]
}

impl FluidView {
    /// What blue and red stand for.
    pub fn scale(self) -> &'static str {
        match self {
            Self::Off => "",
            Self::Speed => "0 – 3 m/s",
            Self::Crowding => "90 – 110 %",
            Self::Thickness => "0.001 – 1000 Pa·s",
            Self::Heat => "20 – 1200 °C",
        }
    }

    fn colors(self, fluid: &Fluid, particles: &[physics::Particle]) -> Vec<[f32; 4]> {
        let own = &particles[fluid.range()];
        let shares: Vec<f32> = match self {
            Self::Off => vec![0.0; own.len()],
            Self::Speed => own.iter().map(|p| length(p.v) / 3.0).collect(),
            Self::Crowding => {
                let all = fluid.densities(particles).into_iter();
                all.map(|d| (d - 0.9) / 0.2).collect()
            }
            Self::Thickness => (0..own.len())
                .map(|i| (fluid.viscosity_of(i).max(1e-3).log10() + 3.0) / 6.0)
                .collect(),
            Self::Heat => (0..own.len())
                .map(|i| (warmth(fluid, i) - ROOM) / (1200.0 - ROOM))
                .collect(),
        };
        shares.into_iter().map(heat_color).collect()
    }
}

fn warmth(fluid: &Fluid, i: usize) -> f32 {
    let all = fluid.heat.as_ref().map(|heat| &heat.temperatures);
    all.and_then(|t| t.get(i)).copied().unwrap_or(ROOM)
}

impl Solid {
    pub(super) fn draw_fluid(
        &self,
        store: &mut Store,
        node: &Node,
        index: usize,
        out: &mut Drawing,
    ) {
        let particles = &self.world.state.particles;
        let fluid = &self.world.state.fluids[index];
        let view = self.doc.debug.fluid;
        let as_drops = matches!(node.kind, Kind::Water { drops: true, .. });
        if view != FluidView::Off || as_drops {
            let [r, g, b] = node.material.color.linear();
            let colors = if view == FluidView::Off {
                vec![[r, g, b, node.material.opacity]; fluid.num_particles]
            } else {
                view.colors(fluid, particles)
            };
            let drops = particles[fluid.range()].iter().zip(colors);
            out.particles.extend(drops.map(|(p, color)| Particle {
                center: p.x,
                radius: DROP * fluid.spacing,
                color,
            }));
            return;
        }
        let (key, mesh) = flowing(store, node, fluid, particles);
        if mesh.indices.is_empty() {
            return;
        }
        out.items.push(Item {
            id: node.id,
            key,
            mesh,
            transform: matrix(&super::build::Place::HOME, [1.0; 3]),
            material: paint(&node.material, &node.uv, false),
            base_map: None,
            normal_map: None,
            orm_map: None,
            tint: tint(node.id),
            casts_shadow: true,
            decal: false,
        });
    }
}

/// The surface of a liquid as it is now. Hot parts glow with the alpha of their vertices.
fn flowing(
    store: &mut Store,
    node: &Node,
    fluid: &Fluid,
    particles: &[physics::Particle],
) -> (u64, Arc<MeshData>) {
    let own = &particles[fluid.range()];
    let mut key = Key::new();
    key.add(u64::from(node.id));
    own.iter().flat_map(|p| p.x).for_each(|v| key.number(v));
    let warm = fluid.heat.as_ref().map(|heat| &heat.temperatures[..]);
    let warm = warm.unwrap_or_default();
    warm.iter().for_each(|v| key.number(*v));
    let key = key.done();
    limit(&mut store.liquids);
    let flowing = store.liquids.entry(node.id).or_default();
    if flowing.key == key {
        return (key, flowing.mesh.clone());
    }
    let points: Vec<Vec3> = own.iter().map(|p| p.x).collect();
    let glow = |t: &f32| ((t - DARK) / (1200.0 - DARK)).clamp(0.0, 1.0).powi(2);
    let glows: Vec<[f32; 4]> = warm.iter().map(|t| [glow(t), 0.0, 0.0, 0.0]).collect();
    let surface = &mut flowing.surface;
    surface.build(&points, &glows, fluid.spacing);
    let corners = surface.mesh.positions.iter().zip(&surface.normals);
    let vertices = corners
        .enumerate()
        .map(|(i, (position, normal))| MeshVertex {
            position: *position,
            normal: *normal,
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: [0.0; 2],
            color: [1.0, 1.0, 1.0, surface.blends.get(i).map_or(1.0, |b| b[0])],
        })
        .collect();
    let indices = surface.mesh.indices.iter().flatten().copied().collect();
    flowing.key = key;
    flowing.mesh = Arc::new(MeshData { vertices, indices });
    (key, flowing.mesh.clone())
}
