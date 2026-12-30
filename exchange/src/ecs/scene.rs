//! From a stage to a world and back.

use super::components::{
    self, Collider, Light, Material, Mesh, Name, Parent, RigidBody, Tags, Transform, Velocity,
    Visible,
};
use super::{Entity, World, resources};
use crate::ExchangeError;
use crate::check::check;
use crate::error::file;
use crate::gltf::shape_name;
use crate::stage::{self, Body, LightKind, Node, Shape, Stage};

impl World {
    /// Node `i` becomes entity `i`.
    pub fn from_stage(stage: &Stage) -> Result<Self, ExchangeError> {
        check(stage)?;
        let mut world = Self::new();
        for component in components::all() {
            world.register(component)?;
        }
        for node in &stage.nodes {
            let entity = world.spawn();
            world.add(entity, node, stage)?;
        }
        world.resources = resources::write(stage);
        Ok(world)
    }

    fn add(&mut self, entity: Entity, node: &Node, stage: &Stage) -> Result<(), ExchangeError> {
        let name = Name {
            value: node.name.clone(),
        };
        self.insert(entity, name)?;
        if let Some(parent) = node.parent {
            let parent = Entity {
                index: parent as u32,
                generation: 0,
            };
            self.insert(entity, Parent { entity: parent })?;
        }
        let place = Transform {
            translation: node.translation,
            rotation: node.rotation,
            scale: node.scale,
        };
        self.insert(entity, place)?;
        if let Some(mesh) = node.mesh {
            self.insert(entity, Mesh { index: mesh as u32 })?;
        }
        if let Some(material) = node.material {
            let index = material as u32;
            self.insert(entity, Material { index })?;
        }
        if let Some(light) = node.light {
            self.insert(entity, write_light(&stage.lights[light]))?;
        }
        if let Some(body) = &node.body {
            let Body {
                dynamic,
                mass,
                friction,
                restitution,
                ..
            } = *body;
            self.insert(entity, RigidBody { dynamic, mass })?;
            let size = match body.shape {
                Shape::Box { half } => half,
                Shape::Sphere { radius } => [radius, 0.0, 0.0],
                Shape::Capsule {
                    radius,
                    half_height,
                } => [radius, half_height, 0.0],
                Shape::Plane | Shape::Hull | Shape::Soft | Shape::Fluid => [0.0; 3],
            };
            let collider = Collider {
                shape: shape_name(&body.shape).into(),
                size,
                friction,
                restitution,
            };
            self.insert(entity, collider)?;
            if dynamic || body.velocity != [0.0; 3] {
                let linear = body.velocity;
                self.insert(entity, Velocity { linear })?;
            }
        }
        if node.visible {
            self.insert(entity, Visible {})?;
        }
        if !node.tags.is_empty() {
            let values = node.tags.clone();
            self.insert(entity, Tags { values })?;
        }
        Ok(())
    }

    /// Entities become nodes in the order of their numbers, but parents come before their children.
    /// Components that a stage does not know stay behind.
    pub fn to_stage(&self) -> Result<Stage, ExchangeError> {
        let entities = self.in_order()?;
        let mut node_of = vec![None; self.slots.len()];
        for (node, entity) in entities.iter().enumerate() {
            node_of[entity.index as usize] = Some(node);
        }
        let mut stage = Stage::default();
        for &entity in &entities {
            let place = self.get(entity).unwrap_or(Transform {
                translation: [0.0; 3],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
            });
            let parent = self
                .get(entity)
                .map(|parent: Parent| parent.entity.index as usize);
            let light = self
                .get(entity)
                .map(|light| read_light(&light))
                .transpose()?;
            stage.nodes.push(Node {
                name: self
                    .get(entity)
                    .map_or(String::new(), |name: Name| name.value),
                parent: parent.and_then(|parent| node_of[parent]),
                translation: place.translation,
                rotation: place.rotation,
                scale: place.scale,
                visible: self.get::<Visible>(entity).is_some(),
                mesh: self.get(entity).map(|mesh: Mesh| mesh.index as usize),
                material: self
                    .get(entity)
                    .map(|material: Material| material.index as usize),
                light: light.is_some().then_some(stage.lights.len()),
                body: self.body(entity)?,
                tags: self
                    .get(entity)
                    .map_or(Vec::new(), |tags: Tags| tags.values),
            });
            stage.lights.extend(light);
        }
        let node = |index: u32| node_of.get(index as usize).copied().flatten();
        resources::read(&self.resources, &mut stage, node)?;
        check(&stage)?;
        Ok(stage)
    }

    fn body(&self, entity: Entity) -> Result<Option<Body>, ExchangeError> {
        let body: Option<RigidBody> = self.get(entity);
        let collider: Option<Collider> = self.get(entity);
        if body.is_none() && collider.is_none() {
            return Ok(None);
        }
        // A shape alone stands still, and a body alone has the shape of its mesh.
        let body = body.unwrap_or(RigidBody {
            dynamic: false,
            mass: 0.0,
        });
        let collider = collider.unwrap_or(Collider {
            shape: "hull".into(),
            size: [0.0; 3],
            friction: 0.5,
            restitution: 0.0,
        });
        let [x, y, _] = collider.size;
        let shape = match collider.shape.as_str() {
            "plane" => Shape::Plane,
            "box" => Shape::Box {
                half: collider.size,
            },
            "sphere" => Shape::Sphere { radius: x },
            "capsule" => Shape::Capsule {
                radius: x,
                half_height: y,
            },
            "hull" => Shape::Hull,
            "soft" => Shape::Soft,
            "fluid" => Shape::Fluid,
            other => return file(format!("unknown shape “{other}”")),
        };
        Ok(Some(Body {
            shape,
            dynamic: body.dynamic,
            mass: body.mass,
            friction: collider.friction,
            restitution: collider.restitution,
            velocity: self
                .get(entity)
                .map_or([0.0; 3], |velocity: Velocity| velocity.linear),
        }))
    }

    /// All living entities, each one after its parent.
    fn in_order(&self) -> Result<Vec<Entity>, ExchangeError> {
        let mut done = vec![false; self.slots.len()];
        let mut order = Vec::with_capacity(self.len());
        for entity in (0..self.slots.len()).filter_map(|index| self.at(index as u32)) {
            let mut chain = Vec::new();
            let mut next = Some(entity);
            while let Some(entity) = next.filter(|entity| !done[entity.index as usize]) {
                if chain.len() > self.slots.len() {
                    return file(format!("entity {} is above itself", entity.index));
                }
                chain.push(entity);
                let parent = self.get(entity).map(|parent: Parent| parent.entity);
                next = parent.filter(|&parent| self.place(parent).is_some());
            }
            for entity in chain.into_iter().rev() {
                done[entity.index as usize] = true;
                order.push(entity);
            }
        }
        Ok(order)
    }
}

fn write_light(light: &stage::Light) -> Light {
    let (kind, cone) = match light.kind {
        LightKind::Sun => ("sun", [0.0; 2]),
        LightKind::Point => ("point", [0.0; 2]),
        LightKind::Spot { inner, outer } => ("spot", [inner, outer]),
    };
    Light {
        kind: kind.into(),
        color: light.color,
        intensity: light.intensity,
        range: light.range,
        cone,
    }
}

fn read_light(light: &Light) -> Result<stage::Light, ExchangeError> {
    let [inner, outer] = light.cone;
    Ok(stage::Light {
        kind: match light.kind.as_str() {
            "sun" => LightKind::Sun,
            "point" => LightKind::Point,
            "spot" => LightKind::Spot { inner, outer },
            other => return file(format!("unknown light “{other}”")),
        },
        color: light.color,
        intensity: light.intensity,
        range: light.range,
    })
}
