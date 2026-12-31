//! A ball that breaks a solid when it hits it hard enough, for the page about fracture.
//!
//! `physics` tells how hard the hit was, and `geometry::shatter` cuts the solid into pieces.

use algorithms::mechanics::fracture::fracture_criterion;
use collision::vec3::{add, cross, dot, len, normalize_or, scale, sub};
use geometry::{TriMesh, break_points, shatter};
use physics::{CollisionShape, PhysicsWorld, RigidBody};
use wasm_bindgen::prelude::*;

const DT: f32 = 1.0 / 60.0;
const BALL: f32 = 0.3;
const BALL_MASS: f32 = 20.0;
const TARGET_MASS: f32 = 40.0;
/// Share of the speed of the hit that drives the pieces apart.
const BURST: f32 = 0.12;
/// How fast loose pieces get slower, by air and by rubbing on each other, in 1/s.
const DRAG: f32 = 1.0;

/// Triangles with corners of their own, seen from the center of mass of a body.
struct Part {
    body: usize,
    corners: Vec<[[f32; 3]; 3]>,
    /// Which triangles are where the solid broke.
    fresh: Vec<bool>,
}

/// The scene of one throw.
#[wasm_bindgen]
pub struct BreakingScene {
    world: PhysicsWorld,
    ball: usize,
    solid: TriMesh,
    parts: Vec<Part>,
    pieces: usize,
    strength: f32,
    hardest: f32,
    broken: bool,
}

#[wasm_bindgen]
impl BreakingScene {
    /// `shape` is `wall`, `column` or `ball`. The solid breaks when a hit changes its speed by
    /// more than `strength`, in m/s.
    #[wasm_bindgen(constructor)]
    pub fn new(shape: &str, pieces: usize, strength: f32, speed: f32) -> Result<Self, String> {
        let (solid, height) = match shape {
            "wall" => (TriMesh::cuboid([0.12, 0.9, 1.2]), 0.9),
            "column" => (TriMesh::cylinder(0.35, 0.9, 24), 0.9),
            "ball" => (TriMesh::icosphere(0.8, 3), 0.8),
            _ => return Err(format!("unknown shape {shape}")),
        };
        let density = TARGET_MASS / solid.volume();
        let mut whole = RigidBody::from_mesh(&solid.positions, &solid.indices, density)
            .ok_or("the solid is flat")?;
        whole.x[1] = height;
        let ball = RigidBody::new(
            [-3.2, 1.0, 0.15],
            BALL_MASS,
            CollisionShape::Sphere { radius: BALL },
        )
        .with_velocity([speed, 1.2, 0.0], [0.0; 3]);
        let mut world = PhysicsWorld::new();
        world.add_ground(0.0);
        let ball = world.add_body(ball.with_material(0.4, 0.2));
        let body = world.add_body(whole.with_material(0.6, 0.1));
        let part = Part {
            body,
            corners: corners(&solid),
            fresh: vec![false; solid.indices.len()],
        };
        Ok(Self {
            world,
            ball,
            solid,
            parts: vec![part],
            pieces: pieces.clamp(2, 60),
            strength,
            hardest: 0.0,
            broken: false,
        })
    }

    /// Goes on by 1/60 s.
    pub fn step(&mut self) {
        self.world.step(DT);
        if self.broken {
            return;
        }
        let target = self.parts[0].body;
        let mut push = [0.0; 3];
        let mut normal = [0.0; 3];
        let (mut place, mut weight) = ([0.0; 3], 0.0);
        for c in self.world.contact_points() {
            let side = match (c.a, c.b) {
                (a, b) if (a, b) == (target, self.ball) => 1.0,
                (a, b) if (a, b) == (self.ball, target) => -1.0,
                _ => continue,
            };
            let hit = dot(c.impulse, c.normal).abs();
            push = add(push, scale(c.impulse, side));
            normal = add(normal, scale(c.normal, hit));
            place = add(place, scale(c.point, hit));
            weight += hit;
        }
        if weight <= 0.0 {
            return;
        }
        let normal = normalize_or(normal, [1.0, 0.0, 0.0]);
        let along = dot(push, normal);
        let across = len(sub(push, scale(normal, along)));
        let speeds = [along.abs(), across].map(|v| f64::from(v / TARGET_MASS));
        let stress = fracture_criterion(speeds[0], speeds[1], f64::from(self.strength));
        self.hardest = self.hardest.max(stress.von_mises as f32);
        if stress.will_fracture {
            self.take_apart(push, scale(place, 1.0 / weight));
        }
    }

    /// Largest change of the speed of the solid by a hit, in m/s.
    #[wasm_bindgen(getter)]
    pub fn hardest(&self) -> f32 {
        self.hardest
    }

    /// Number of loose pieces. A whole solid is one.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.parts.len()
    }

    /// Speed of the ball in m/s.
    #[wasm_bindgen(getter, js_name = ballSpeed)]
    pub fn ball_speed(&self) -> f32 {
        len(self.world.state.rigid_bodies[self.ball].v)
    }

    /// Volume of all pieces together, as a share of the whole solid.
    #[wasm_bindgen(getter)]
    pub fn volume(&self) -> f32 {
        let six = |t: &[[f32; 3]; 3]| dot(t[0], cross(t[1], t[2]));
        let all = self.parts.iter().flat_map(|p| &p.corners).map(six);
        all.sum::<f32>() / 6.0 / self.solid.volume()
    }

    /// Corners of all triangles in the world, three for each, first those of the ball. `apart`
    /// moves the pieces away from their middle.
    pub fn positions(&self, apart: f32) -> Vec<f32> {
        let bodies = &self.world.state.rigid_bodies;
        let ball = bodies[self.ball].x;
        let mut out: Vec<[f32; 3]> = ball_corners().map(|p| add(p, ball)).collect();
        let centers = self.parts.iter().map(|p| bodies[p.body].x);
        let middle = scale(centers.fold([0.0; 3], add), 1.0 / self.parts.len() as f32);
        for part in &self.parts {
            let body = &bodies[part.body];
            let shift = scale(sub(body.x, middle), apart);
            let moved = part.corners.iter().flatten().map(|p| body.to_world(*p));
            out.extend(moved.map(|p| add(p, shift)));
        }
        out.into_flattened()
    }

    /// What each corner belongs to: 1 for the ball, 0.5 where the solid broke, 0 for its old
    /// surface.
    pub fn kinds(&self) -> Vec<f32> {
        let ball = ball_corners().map(|_| 1.0);
        let kind = |fresh: &bool| [if *fresh { 0.5 } else { 0.0 }; 3];
        let solid = self.parts.iter().flat_map(|p| &p.fresh).flat_map(kind);
        ball.chain(solid).collect()
    }
}

impl BreakingScene {
    fn take_apart(&mut self, push: [f32; 3], at: [f32; 3]) {
        let old = &self.world.state.rigid_bodies;
        let mut whole = old[self.parts[0].body].clone();
        let mut ball = old[self.ball].clone();
        let hit = whole.to_local(at);
        let points = break_points(&self.solid, self.pieces, 7, Some(hit));
        let Ok(cells) = shatter(&self.solid, &points) else {
            return;
        };
        // It gave way when its strength was used up. The rest of the push never happened.
        let speed = len(push) / TARGET_MASS;
        let undone = 1.0 - (self.strength / speed).min(1.0);
        whole.apply_impulse(scale(push, -undone), at);
        ball.apply_impulse(scale(push, undone), at);

        let mut world = PhysicsWorld::new();
        world.add_ground(0.0);
        self.ball = world.add_body(ball);
        let density = TARGET_MASS / self.solid.volume();
        let mut parts = Vec::with_capacity(cells.len());
        for cell in cells {
            let Some(mut body) = whole.piece(&cell.mesh.positions, &cell.mesh.indices, density)
            else {
                continue;
            };
            body.damping = [DRAG; 2];
            let center = whole.to_local(body.x);
            let on_plane = |t: &[[f32; 3]; 3]| {
                let near = |(n, offset): &([f32; 3], f32)| {
                    t.iter().all(|p| (dot(*n, *p) - offset).abs() < 1e-4)
                };
                cell.planes.iter().any(near)
            };
            let sides = corners(&cell.mesh);
            parts.push(Part {
                fresh: sides.iter().map(on_plane).collect(),
                corners: sides.iter().map(|t| t.map(|p| sub(p, center))).collect(),
                body: world.add_body(body),
            });
        }
        // The burst pushes no piece more than the others push back.
        let bodies = &mut world.state.rigid_bodies;
        let away = |b: &RigidBody| normalize_or(sub(b.x, at), [0.0, 1.0, 0.0]);
        let way = |b: &RigidBody| scale(away(b), BURST * undone * speed);
        let mass = |b: &RigidBody| 1.0 / b.inv_mass;
        let all = parts.iter().map(|p| &bodies[p.body]);
        let sum = all.fold([0.0; 3], |sum, b| add(sum, scale(way(b), mass(b))));
        for part in &parts {
            let body = &mut bodies[part.body];
            body.v = add(body.v, sub(way(body), scale(sum, 1.0 / TARGET_MASS)));
        }
        (self.world, self.parts, self.broken) = (world, parts, true);
    }
}

fn corners(mesh: &TriMesh) -> Vec<[[f32; 3]; 3]> {
    (0..mesh.num_triangles())
        .map(|i| mesh.triangle(i))
        .collect()
}

fn ball_corners() -> impl Iterator<Item = [f32; 3]> {
    corners(&TriMesh::icosphere(BALL, 2)).into_iter().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn throw(shape: &str, strength: f32, speed: f32) -> BreakingScene {
        let mut scene = BreakingScene::new(shape, 16, strength, speed).unwrap();
        (0..90).for_each(|_| scene.step());
        scene
    }

    #[test]
    fn only_a_hard_hit_breaks_it_and_nothing_is_lost() {
        for shape in ["wall", "column", "ball"] {
            let [soft, hard] = [3.0, 14.0].map(|speed| throw(shape, 2.5, speed));
            assert_eq!(soft.count(), 1, "{shape}: {}", soft.hardest());
            assert!(hard.count() > 8, "{shape}: {}", hard.count());
            assert!((hard.volume() - 1.0).abs() < 1e-3, "{shape}");
            assert_eq!(hard.positions(0.0).len(), 3 * hard.kinds().len());
            assert!(hard.kinds().contains(&0.5));
            // A wall that breaks takes less speed from the ball than one that holds.
            let holds = throw(shape, 1e3, 14.0);
            assert!(hard.ball_speed() > holds.ball_speed(), "{shape}");
        }
    }

    #[test]
    fn the_pieces_come_to_rest() {
        for shape in ["wall", "column", "ball"] {
            let mut scene = throw(shape, 2.5, 14.0);
            (0..150).for_each(|_| scene.step());
            let awake = |scene: &BreakingScene| {
                let bodies = &scene.world.state.rigid_bodies;
                let moves = |p: &&Part| !bodies[p.body].sleeping;
                scene.parts.iter().filter(moves).count()
            };
            assert!(awake(&scene) <= 2, "{shape}: {} still move", awake(&scene));
            assert!(scene.world.deepest_overlap() < 2e-3, "{shape}");
        }
    }
}
