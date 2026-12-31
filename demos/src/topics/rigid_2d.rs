//! Bindings of `physics::flat` for the page about rigid bodies in 2D.

use physics::flat::{
    Blade, Body, BodyDef, JointDef, Kind, Link, Manifold, Part, Place, Shape, Spring, Trace, Vec2,
    World, collide_with, vec2,
};
use std::f32::consts::{PI, TAU};
use wasm_bindgen::prelude::*;

fn ring(count: usize, radius: impl Fn(usize) -> f32, turn: f32) -> Shape {
    let at = |i: usize| {
        let (sin, cos) = (turn + TAU * i as f32 / count as f32).sin_cos();
        vec2(cos, sin) * radius(i)
    };
    Shape::Polygon {
        points: (0..count).map(at).collect(),
    }
}

fn polygon(points: &[[f32; 2]]) -> Shape {
    Shape::Polygon {
        points: points.iter().map(|&p| p.into()).collect(),
    }
}

fn shape(name: &str) -> Result<Shape, String> {
    Ok(match name {
        "box" => Shape::rectangle(vec2(0.8, 0.55)),
        "plank" => Shape::rectangle(vec2(1.7, 0.3)),
        "triangle" => ring(3, |_| 0.95, 0.5 * PI),
        "hexagon" => ring(6, |_| 0.8, 0.0),
        "capsule" => Shape::Capsule {
            a: vec2(-0.7, 0.0),
            b: vec2(0.7, 0.0),
            radius: 0.35,
        },
        "circle" => Shape::Circle {
            center: Vec2::ZERO,
            radius: 0.7,
        },
        _ => return Err(format!("unknown shape {name}")),
    })
}

fn flat(points: impl IntoIterator<Item = Vec2>) -> Vec<f32> {
    points.into_iter().flat_map(|p| [p.x, p.y]).collect()
}

/// The search for the contact of two convex shapes, step by step.
#[wasm_bindgen]
pub struct FlatContact {
    parts: [(Shape, Part); 2],
    places: [Place; 2],
    trace: Trace,
    manifold: Manifold,
}

#[wasm_bindgen]
impl FlatContact {
    #[wasm_bindgen(constructor)]
    pub fn new(first: &str, second: &str) -> Result<Self, String> {
        let part = |name: &str| -> Result<(Shape, Part), String> {
            let shape = shape(name)?;
            let mut world = World::default();
            let body = world
                .add(solid([0.0; 2], vec![shape.clone()]))
                .map_err(|e| e.to_string())?;
            Ok((shape, world.bodies[body].geometry.parts[0].clone()))
        };
        Ok(Self {
            parts: [part(first)?, part(second)?],
            places: [Place::default(); 2],
            trace: Trace::default(),
            manifold: Manifold::default(),
        })
    }

    /// Finds the contact. A place is x, y and an angle, and points farther apart than `margin` do
    /// not count.
    pub fn collide(&mut self, first: &[f32], second: &[f32], margin: f32) -> Result<(), String> {
        let place = |v: &[f32]| match v {
            &[x, y, angle] if x.is_finite() && y.is_finite() && angle.is_finite() => {
                Ok(Place::new(vec2(x, y), angle))
            }
            _ => Err(String::from("a place has three finite numbers")),
        };
        self.places = [place(first)?, place(second)?];
        self.trace = Trace::default();
        let [(_, a), (_, b)] = &self.parts;
        let [at_a, at_b] = self.places;
        self.manifold = collide_with(a, at_a, b, at_b, margin, Some(&mut self.trace));
        Ok(())
    }

    /// Border of a shape in the world, 0 or 1.
    pub fn outline(&self, which: usize) -> Vec<f32> {
        let which = which.min(1);
        flat(
            self.parts[which]
                .0
                .outline()
                .into_iter()
                .map(|p| self.places[which].apply(p)),
        )
    }

    /// Radius of the round corners of a shape.
    pub fn radius(&self, which: usize) -> f32 {
        self.parts[which.min(1)].1.radius
    }

    /// For each tested edge: owner, both ends, normal and gap.
    pub fn axes(&self) -> Vec<f32> {
        let axes = self.trace.axes.iter().flat_map(|axis| {
            let points = &self.parts[axis.owner].1.points;
            let ends = [axis.edge, (axis.edge + 1) % points.len()];
            let [a, b] = ends.map(|i| self.places[axis.owner].apply(points[i]));
            let n = axis.normal;
            [
                axis.owner as f32,
                a.x,
                a.y,
                b.x,
                b.y,
                n.x,
                n.y,
                axis.separation,
            ]
        });
        axes.collect()
    }

    /// Owner of the reference edge, whether two corners meet, and then the ends of the reference
    /// edge, of the opposite edge, and of what is left of it. Empty if the shapes are far apart.
    pub fn edges(&self) -> Vec<f32> {
        if self.trace.axes.is_empty() || self.manifold.count == 0 {
            return Vec::new();
        }
        let t = &self.trace;
        let points = t.reference.into_iter().chain(t.incident).chain(t.clipped);
        [t.owner as f32, f32::from(t.corner)]
            .into_iter()
            .chain(flat(points))
            .collect()
    }

    /// The normal, and then x, y and the gap of each point.
    pub fn contact(&self) -> Vec<f32> {
        if self.manifold.count == 0 {
            return Vec::new();
        }
        let points = self.manifold.touches().iter();
        let points = points.flat_map(|p| [p.point.x, p.point.y, p.separation]);
        flat([self.manifold.normal])
            .into_iter()
            .chain(points)
            .collect()
    }
}

/// A small world to throw and to cut things in.
#[wasm_bindgen]
pub struct FlatWorld {
    world: World,
    /// Number of the color of each body.
    paint: Vec<u32>,
    pull: Option<usize>,
}

fn solid(position: [f32; 2], shapes: Vec<Shape>) -> BodyDef {
    BodyDef {
        position: position.into(),
        shapes,
        ..BodyDef::default()
    }
}

fn fixed(position: [f32; 2], half: [f32; 2]) -> BodyDef {
    BodyDef {
        kind: Kind::Static,
        ..solid(position, vec![Shape::rectangle(half.into())])
    }
}

/// Its hole lies a little too high, so the bridge to it is easy to see.
fn letter_o() -> Shape {
    let (Shape::Polygon { points }, Shape::Polygon { points: mut hole }) =
        (ring(20, |_| 0.82, 0.0), ring(12, |_| 0.42, 0.1))
    else {
        unreachable!("a ring is a polygon")
    };
    hole.iter_mut().for_each(|p| p.y += 0.06);
    Shape::Region {
        points,
        holes: vec![hole],
    }
}

fn letters() -> Vec<BodyDef> {
    let c = [
        [-0.7, -0.8],
        [0.7, -0.8],
        [0.7, -0.35],
        [-0.2, -0.35],
        [-0.2, 0.35],
        [0.7, 0.35],
        [0.7, 0.8],
        [-0.7, 0.8],
    ];
    let u = [
        [-0.7, -0.8],
        [0.7, -0.8],
        [0.7, 0.8],
        [0.25, 0.8],
        [0.25, -0.35],
        [-0.25, -0.35],
        [-0.25, 0.8],
        [-0.7, 0.8],
    ];
    let t = [
        [-0.23, -0.8],
        [0.23, -0.8],
        [0.23, 0.35],
        [0.75, 0.35],
        [0.75, 0.8],
        [-0.75, 0.8],
        [-0.75, 0.35],
        [-0.23, 0.35],
    ];
    let star = ring(10, |i| if i % 2 == 0 { 0.95 } else { 0.42 }, 0.5 * PI);
    vec![
        solid([-1.9, 0.8], vec![polygon(&c)]),
        solid([0.0, 0.8], vec![polygon(&u)]),
        solid([1.9, 0.8], vec![polygon(&t)]),
        solid([-0.9, 2.6], vec![star]),
        solid([1.2, 2.5], vec![letter_o()]),
    ]
}

fn towers() -> Vec<BodyDef> {
    let mut bodies = Vec::new();
    for (k, count) in [5, 4, 3].into_iter().enumerate() {
        let x = -2.7 + 2.0 * k as f32;
        for i in 0..count {
            let half = vec2(0.42, 0.28);
            bodies.push(solid(
                [x, 0.28 + 0.56 * i as f32],
                vec![Shape::rectangle(half)],
            ));
        }
    }
    let ball = Shape::Circle {
        center: Vec2::ZERO,
        radius: 0.36,
    };
    bodies.push(solid([3.0, 0.36], vec![ball]));
    bodies
}

impl FlatWorld {
    fn rings(&self, body: usize, of: impl Fn(&Body) -> Vec<Vec<Vec2>>) -> Vec<f32> {
        let body = self.world.bodies.get(body).filter(|b| b.present);
        let rings = body.map(of).unwrap_or_default().into_iter();
        rings
            .flat_map(|r| [r.len() as f32].into_iter().chain(flat(r)))
            .collect()
    }
}

#[wasm_bindgen]
impl FlatWorld {
    /// `letters`, `towers` or `bridge`.
    #[wasm_bindgen(constructor)]
    pub fn new(scene: &str) -> Result<Self, String> {
        let mut world = World::default();
        let mut add = |def: BodyDef| world.add(def).map_err(|e| e.to_string());
        for def in [
            fixed([0.0, -0.5], [20.0, 0.5]),
            fixed([-4.6, 2.5], [0.2, 4.0]),
            fixed([4.6, 2.5], [0.2, 4.0]),
        ] {
            add(def)?;
        }
        let bodies = match scene {
            "letters" => letters(),
            "towers" => towers(),
            "bridge" => vec![
                fixed([-3.6, 0.8], [0.8, 0.8]),
                fixed([3.6, 0.8], [0.8, 0.8]),
                solid([-1.0, 2.6], vec![shape("hexagon")?]),
                solid([1.1, 2.9], vec![shape("box")?]),
            ],
            _ => return Err(format!("unknown scene {scene}")),
        };
        for def in bodies {
            add(def)?;
        }
        if scene == "bridge" {
            let count = 11;
            let long = 5.6 / count as f32;
            let mut last = None;
            for i in 0..=count {
                let x = -2.8 + long * i as f32;
                let plank = if i < count {
                    let half = vec2(0.47 * long, 0.07);
                    let def = solid([x + 0.5 * long, 1.5], vec![Shape::rectangle(half)]);
                    Some(world.add(def).map_err(|e| e.to_string())?)
                } else {
                    None
                };
                let link = |at| Link::Hinge {
                    at,
                    limits: None,
                    motor: None,
                    spring: None,
                };
                let def = match (last, plank) {
                    (a, Some(b)) => JointDef::new(a, b, link(vec2(x, 1.5))),
                    (Some(a), None) => JointDef::new(None, a, link(vec2(x, 1.5))),
                    (None, None) => continue,
                };
                world.join(def).map_err(|e| e.to_string())?;
                last = plank;
            }
        }
        let paint = (0..world.bodies.len() as u32).collect();
        Ok(Self {
            world,
            paint,
            pull: None,
        })
    }

    pub fn step(&mut self, dt: f32) {
        self.world.step(dt);
    }

    /// For each body: x, y, angle, its color, its island or -1, and whether it is awake. Fixed
    /// bodies have the color -1.
    pub fn bodies(&self) -> Vec<f32> {
        let bodies = self.world.bodies.iter().enumerate();
        let rows = bodies.flat_map(|(i, b)| {
            let frame = b.frame();
            let color = if b.kind == Kind::Static {
                -1.0
            } else {
                self.paint[i] as f32
            };
            let island = self.world.island(i).map_or(-1.0, |k| k as f32);
            [
                frame.position.x,
                frame.position.y,
                b.angle,
                color,
                island,
                f32::from(b.awake),
            ]
        });
        rows.collect()
    }

    /// Borders of a body in its own frame. Each one starts with its number of corners. Outlines go
    /// counterclockwise, and the holes of each one follow it, clockwise.
    pub fn outlines(&self, body: usize) -> Vec<f32> {
        self.rings(body, |body| {
            body.geometry.shapes.iter().flat_map(Shape::rings).collect()
        })
    }

    /// The convex parts of a body, in the same way.
    pub fn parts(&self, body: usize) -> Vec<f32> {
        self.rings(body, |body| {
            let center = body.geometry.center;
            let corners = |p: &Part| p.points.iter().map(|&q| q + center).collect();
            body.geometry.parts.iter().map(corners).collect()
        })
    }

    /// For each contact point: x, y, the normal, and the force in newtons.
    pub fn contacts(&self, dt: f32) -> Vec<f32> {
        let substep = dt / self.world.settings.substeps.max(1) as f32;
        let mut out = Vec::new();
        for contact in self.world.contacts() {
            for (k, p) in contact.points().iter().enumerate() {
                if p.normal_impulse > 0.0 {
                    let (at, n) = (self.world.contact_at(contact, k), contact.normal);
                    out.extend([at.x, at.y, n.x, n.y, p.normal_impulse / substep]);
                }
            }
        }
        out
    }

    pub fn islands(&self) -> usize {
        self.world.island_count()
    }

    /// Takes the body at a point. Returns whether there is one that can move.
    pub fn grab(&mut self, x: f32, y: f32) -> bool {
        self.release();
        let at = vec2(x, y);
        let body = self
            .world
            .body_at(at)
            .filter(|&b| self.world.bodies[b].kind == Kind::Dynamic);
        let Some(body) = body else {
            return false;
        };
        let force = 400.0 * self.world.bodies[body].mass();
        let link = Link::Pull {
            at,
            target: at,
            spring: Spring {
                hertz: 5.0,
                damping: 0.8,
            },
            force,
        };
        self.pull = self.world.join(JointDef::new(None, body, link)).ok();
        self.pull.is_some()
    }

    pub fn drag(&mut self, x: f32, y: f32) {
        if let Some(joint) = self.pull
            && let Link::Pull { target, .. } = &mut self.world.joints[joint].link
        {
            *target = vec2(x, y);
        }
    }

    pub fn release(&mut self) {
        if let Some(joint) = self.pull.take() {
            self.world.joints[joint].broken = true;
        }
    }

    /// Cuts everything along a line, for a depth of 1 all the way through. Returns how many bodies
    /// fell apart, how many got a slit, and how many hinges the blade crossed.
    pub fn cut(&mut self, from: &[f32], to: &[f32], depth: f32) -> Result<Vec<u32>, String> {
        let (&[ax, ay], &[bx, by]) = (from, to) else {
            return Err("a point has two numbers".into());
        };
        self.release();
        let blade = Blade {
            from: vec2(ax, ay),
            to: vec2(bx, by),
            depth,
            kerf: 0.0,
        };
        let cut = self.world.cut(&blade, None).map_err(|e| e.to_string())?;
        for one in &cut.bodies {
            for &piece in &one.pieces[1..] {
                self.paint.resize(self.paint.len().max(piece + 1), 0);
                self.paint[piece] = piece as u32;
            }
        }
        let apart = cut.bodies.iter().filter(|b| b.pieces.len() > 1).count();
        Ok(vec![
            apart as u32,
            (cut.bodies.len() - apart) as u32,
            cut.joints.len() as u32,
        ])
    }
}
