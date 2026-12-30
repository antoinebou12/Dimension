//! The 2D scene as thin plates, for glTF, USD and the other files.

use super::document::{Document, Link, Node};
use super::paint::{Mesh, Triangle, disc};
use super::sim::{Chain, Item, Part, Pose, Sim};
use exchange::stage::{Body, Clip, Material, Mesh as Plate, Node as Object, Shape, Stage, Track};
use physics::flat::{Kind as Motion, Place, Rot, Vec2, vec2};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Half of the thickness of a plate in meters.
const HALF: f32 = 0.05;

/// One object of the stage. After a cut, pieces are other objects than the body before.
struct Actor {
    /// Number of the item in the simulation of `base`.
    item: usize,
    /// Which small body of a rope, or 0.
    link: usize,
}

type Key = (u32, usize, usize);

fn key(item: &Item, link: usize) -> Key {
    let shape = match (&item.part, &item.mesh) {
        (_, Some(mesh)) => Arc::as_ptr(mesh) as usize,
        (Part::Soft(soft), _) => *soft,
        _ => 0,
    };
    (item.node.id, shape, link)
}

pub fn stage(doc: &Document, sim: &Sim, only: Option<&[u32]>, clip: &[(f32, &Pose)]) -> Stage {
    let wanted: Option<HashSet<u32>> =
        only.map(|ids| ids.iter().flat_map(|&id| doc.family(id)).collect());
    let mut stage = Stage {
        name: doc.name.clone(),
        gravity: [doc.world.gravity[0], doc.world.gravity[1], 0.0],
        ..Stage::default()
    };
    let mut known: HashMap<Key, usize> = HashMap::new();
    // The present state first, then what only older frames have.
    collect(doc, sim, wanted.as_ref(), &mut stage, &mut known, true);
    let mut look = sim.clone();
    let mut bases = vec![Arc::as_ptr(&sim.base)];
    for (_, pose) in clip {
        if !bases.contains(&Arc::as_ptr(pose.base())) {
            bases.push(Arc::as_ptr(pose.base()));
            look.show(pose);
            collect(doc, &look, wanted.as_ref(), &mut stage, &mut known, false);
        }
    }
    if clip.len() > 1 {
        stage.clip = Some(animate(
            doc,
            &mut look,
            wanted.as_ref(),
            clip,
            &stage,
            &known,
        ));
    }
    stage
}

fn actors(sim: &Sim, doc: &Document, wanted: Option<&HashSet<u32>>) -> Vec<Actor> {
    let mut out = Vec::new();
    for (i, item) in sim.items().iter().enumerate() {
        let node = doc.node(item.node.id).unwrap_or(&item.node);
        if !doc.is_shown(node) || wanted.is_some_and(|w| !w.contains(&node.id)) {
            continue;
        }
        let links = match &item.part {
            Part::Chain(chain) => chain.bodies.len(),
            Part::Joint(None) => 0,
            _ => 1,
        };
        out.extend((0..links).map(|link| Actor { item: i, link }));
    }
    out
}

fn collect(
    doc: &Document,
    sim: &Sim,
    wanted: Option<&HashSet<u32>>,
    stage: &mut Stage,
    known: &mut HashMap<Key, usize>,
    visible: bool,
) {
    let mut paints: HashMap<u32, usize> = HashMap::new();
    for Actor { item, link } in actors(sim, doc, wanted) {
        let item = &sim.items()[item];
        let node = doc.node(item.node.id).unwrap_or(&item.node);
        let key = key(item, link);
        if known.contains_key(&key) {
            continue;
        }
        let material = *paints.entry(node.id).or_insert_with(|| {
            let [r, g, b] = node.material.color.linear();
            stage.materials.push(Material {
                name: node.name.clone(),
                base_color: [r, g, b, node.material.opacity],
                roughness: 0.5,
                ..Material::default()
            });
            stage.materials.len() - 1
        });
        let mut plate = plate(sim, item, 0.05 * f32::from(node.group() == "joint"));
        plate.name.clone_from(&node.name);
        stage.meshes.push(plate);
        let place = place(sim, item, link);
        let object = Object {
            name: if link > 0 {
                format!("{} {}", node.name, link + 1)
            } else {
                node.name.clone()
            },
            translation: [place.position.x, place.position.y, 0.0],
            rotation: turn(place.rotation),
            visible,
            mesh: Some(stage.meshes.len() - 1),
            material: Some(material),
            body: body(sim, node, item, link),
            ..Object::default()
        };
        stage.nodes.push(object);
        known.insert(key, stage.nodes.len() - 1);
    }
}

fn turn(rotation: Rot) -> [f32; 4] {
    // Half of the angle, from its sine and cosine.
    let cos = (0.5 * (1.0 + rotation.cos)).max(0.0).sqrt();
    let sin = (0.5 * (1.0 - rotation.cos))
        .max(0.0)
        .sqrt()
        .copysign(rotation.sin);
    [0.0, 0.0, sin, cos]
}

/// Frame of the object. Soft bodies, water and lines have their corners in the world.
fn place(sim: &Sim, item: &Item, link: usize) -> Place {
    match &item.part {
        Part::Body { body, origin } => sim.place(*body, *origin),
        Part::Chain(chain) => sim.world.bodies[chain.bodies[link]].frame(),
        Part::Joint(joint) => match sim.anchors(*joint) {
            Some([a, b]) if (b - a).length() > 1e-3 => {
                let way = (b - a).unit();
                Place {
                    position: a.lerp(b, 0.5),
                    rotation: Rot {
                        cos: way.x,
                        sin: way.y,
                    },
                }
            }
            Some([_, b]) => Place {
                position: b,
                ..Place::default()
            },
            None => Place::default(),
        },
        _ => Place::default(),
    }
}

fn body(sim: &Sim, node: &Node, item: &Item, link: usize) -> Option<Body> {
    let number = match &item.part {
        Part::Body { body, .. } => *body,
        Part::Chain(chain) => chain.bodies[link],
        Part::Soft(_) | Part::Water { .. } => {
            let water = matches!(item.part, Part::Water { .. });
            return Some(Body {
                shape: if water { Shape::Fluid } else { Shape::Soft },
                dynamic: true,
                mass: sim.mass(item).unwrap_or(0.0),
                friction: node.physics.friction,
                restitution: 0.0,
                velocity: [node.physics.velocity[0], node.physics.velocity[1], 0.0],
            });
        }
        Part::Joint(_) => return None,
    };
    let own = &sim.world.bodies[number];
    Some(Body {
        shape: Shape::Hull,
        dynamic: own.kind == Motion::Dynamic,
        mass: own.mass(),
        friction: own.friction,
        restitution: own.restitution,
        velocity: [own.velocity.x, own.velocity.y, 0.0],
    })
}

fn animate(
    doc: &Document,
    sim: &mut Sim,
    wanted: Option<&HashSet<u32>>,
    clip: &[(f32, &Pose)],
    stage: &Stage,
    known: &HashMap<Key, usize>,
) -> Clip {
    let count = clip.len();
    let mut tracks: Vec<Track> = (0..stage.nodes.len())
        .map(|node| Track {
            node,
            translations: vec![stage.nodes[node].translation; count],
            rotations: vec![stage.nodes[node].rotation; count],
            visible: vec![false; count],
            positions: Vec::new(),
        })
        .collect();
    for (k, (_, pose)) in clip.iter().enumerate() {
        sim.show(pose);
        for Actor { item, link } in actors(sim, doc, wanted) {
            let item = &sim.items()[item];
            let Some(&node) = known.get(&key(item, link)) else {
                continue;
            };
            let place = place(sim, item, link);
            let track = &mut tracks[node];
            track.translations[k] = [place.position.x, place.position.y, 0.0];
            track.rotations[k] = turn(place.rotation);
            track.visible[k] = !matches!(item.part, Part::Joint(j) if sim.anchors(j).is_none());
            if corners_move(item) {
                let rest = &stage.meshes[stage.nodes[node].mesh.unwrap_or(0)].positions;
                if track.positions.is_empty() {
                    track.positions = vec![rest.clone(); count];
                }
                let now = plate(sim, item, 0.05 * f32::from(item.node.group() == "joint"));
                if now.positions.len() == rest.len() {
                    track.positions[k] = now.positions;
                }
            }
        }
    }
    for track in &mut tracks {
        let still = |t: &[f32; 3]| *t == track.translations[0];
        if track.translations.iter().all(still) {
            track.translations.clear();
        }
        if track.rotations.iter().all(|r| *r == track.rotations[0]) {
            track.rotations.clear();
        }
        let shown = stage.nodes[track.node].visible;
        if track.visible.iter().all(|v| *v == shown) {
            track.visible.clear();
        }
    }
    tracks.retain(|t| {
        !(t.translations.is_empty()
            && t.rotations.is_empty()
            && t.visible.is_empty()
            && t.positions.is_empty())
    });
    Clip {
        name: "Simulation".into(),
        times: clip.iter().map(|(time, _)| *time).collect(),
        tracks,
    }
}

fn corners_move(item: &Item) -> bool {
    match &item.part {
        Part::Soft(_) | Part::Water { .. } => true,
        Part::Joint(_) => item.node.joint().is_some_and(|j| j.link.is_line()),
        _ => false,
    }
}

// ---- Plates

fn plate(sim: &Sim, item: &Item, lift: f32) -> Plate {
    let grains = &sim.world.grains;
    let mut plate = Plate::default();
    let front = HALF + lift;
    match &item.part {
        Part::Body { .. } => {
            if let Some(mesh) = &item.mesh {
                solid(&mut plate, mesh, front);
            }
        }
        Part::Chain(chain) => link_plate(&mut plate, chain, item, front),
        Part::Soft(soft) => {
            let soft = &grains.softs[*soft];
            let at = |i: usize| grains.position[soft.nodes[i]];
            for t in &soft.triangles {
                faces(&mut plate, &t.map(at), front);
            }
            let x = |g: usize| grains.position[g];
            let links = soft.links.iter().map(|l| l.map(|i| soft.nodes[i]));
            for [a, b] in soft.border().into_iter().chain(links) {
                bar(&mut plate, x(a), x(b), 2.0 * soft.radius, front);
            }
        }
        Part::Water { first, count } => {
            let radius = 0.62 * sim.world.settings.water.spacing;
            for center in &grains.position[*first..first + count] {
                prism(&mut plate, &disc(*center, radius, 6), front);
            }
        }
        Part::Joint(joint) => {
            let Some([a, b]) = sim.anchors(*joint) else {
                return plate;
            };
            let long = 0.5 * (b - a).length();
            if item.node.joint().is_some_and(|j| j.link == Link::Weld) {
                prism(&mut plate, &disc(Vec2::ZERO, 0.1, 4), front);
            } else if long > 1e-3 {
                bar(&mut plate, vec2(-long, 0.0), vec2(long, 0.0), 0.07, front);
            } else {
                prism(&mut plate, &disc(Vec2::ZERO, 0.1, 24), front);
            }
        }
    }
    plate
}

fn link_plate(plate: &mut Plate, chain: &Chain, item: &Item, front: f32) {
    let wide = item.node.joint().map_or(0.1, |j| j.thickness);
    let half = vec2(chain.half, 0.0);
    bar(plate, -half, half, wide, front);
}

fn point(plate: &mut Plate, p: Vec2, z: f32, normal: [f32; 3]) -> u32 {
    plate.positions.push([p.x, p.y, z]);
    plate.normals.push(normal);
    plate.uvs.push([p.x, p.y]);
    plate.positions.len() as u32 - 1
}

/// Front and back of a triangle or of a quad.
fn faces(plate: &mut Plate, points: &[Vec2], front: f32) {
    for (z, side) in [(front, 1.0), (-front, -1.0)] {
        let first: Vec<u32> = points
            .iter()
            .map(|&p| point(plate, p, z, [0.0, 0.0, side]))
            .collect();
        for i in 2..first.len() {
            let t = [first[0], first[i - 1], first[i]];
            plate
                .triangles
                .push(if side > 0.0 { t } else { [t[0], t[2], t[1]] });
        }
    }
}

fn sides(plate: &mut Plate, outline: &[Vec2], front: f32) {
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        let out = (b - a).unit().right();
        let normal = [out.x, out.y, 0.0];
        let [p, q, r, s] = [(a, -front), (b, -front), (b, front), (a, front)]
            .map(|(at, z)| point(plate, at, z, normal));
        plate.triangles.extend([[p, q, r], [p, r, s]]);
    }
}

fn prism(plate: &mut Plate, outline: &[Vec2], front: f32) {
    faces(plate, outline, front);
    sides(plate, outline, front);
}

fn bar(plate: &mut Plate, a: Vec2, b: Vec2, width: f32, front: f32) {
    let side = (b - a).unit().left() * (0.5 * width);
    prism(plate, &[a - side, b - side, b + side, a + side], front);
}

fn solid(plate: &mut Plate, mesh: &Mesh, front: f32) {
    for t in &mesh.fill {
        let t: &Triangle = t;
        faces(plate, t, front);
    }
    for ring in &mesh.rings {
        sides(plate, &ring.points, front);
    }
}
