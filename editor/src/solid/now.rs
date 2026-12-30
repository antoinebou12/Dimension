//! Where everything is at this step, as numbers.

use super::Solid;
use super::build::Place;
use crate::space::{Moving, middle};

impl Solid {
    pub(super) fn moving(&self) -> Vec<Moving> {
        let state = &self.world.state;
        let islands = self.world.islands();
        let mut out = Vec::new();
        for actor in &self.cast.actors {
            let name = self
                .scene()
                .node(actor.id)
                .map_or(String::new(), |n| n.name.clone());
            let bodies = actor.parts.iter().map(|part| part.body);
            for i in bodies.filter(|i| state.rigid_bodies[*i].inv_mass > 0.0) {
                let body = &state.rigid_bodies[i];
                let own = if actor.parts.len() == 1 {
                    self.place(actor.id)
                } else {
                    None
                };
                let place = own.unwrap_or_else(|| Place::of_body(body));
                out.push(Moving {
                    id: actor.id,
                    name: name.clone(),
                    position: place.at,
                    rotation: place.q,
                    velocity: body.v,
                    spin: body.omega,
                    awake: !body.sleeping,
                    island: islands.of_body.get(i).copied().flatten(),
                });
            }
            if let Some(range) = &actor.particles {
                let particles = &state.particles[range.clone()];
                out.push(Moving {
                    id: actor.id,
                    name,
                    position: middle(particles.iter().map(|p| p.x)),
                    velocity: middle(particles.iter().map(|p| p.v)),
                    awake: true,
                    ..Moving::default()
                });
            }
        }
        out
    }
}
