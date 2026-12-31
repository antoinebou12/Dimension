//! Rigid bodies of the plane: one position, one angle, and one number for the inertia.

use super::FlatError;
use super::math::{Bounds, Place, Rot, Vec2, turning};
use super::shape::{Part, Shape};
use std::sync::Arc;

/// What moves a body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Never moves.
    Static,
    /// Moves with its velocity, and nothing can push it.
    Kinematic,
    /// Forces and contacts move it.
    #[default]
    Dynamic,
}

/// Everything about a new body.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyDef {
    /// What moves it.
    pub kind: Kind,
    /// Where the origin of its frame starts. This is not always the center of mass.
    pub position: Vec2,
    /// Radians, counterclockwise.
    pub angle: f32,
    /// Speed of the center of mass in m/s.
    pub velocity: Vec2,
    /// Radians per second.
    pub spin: f32,
    /// Shapes in the frame of the body.
    pub shapes: Vec<Shape>,
    /// Kilograms per square meter.
    pub density: f32,
    /// Friction. A pair takes the geometric mean.
    pub friction: f32,
    /// Friction while the body slides towards its own -X, if it differs. A ski with skins, or a
    /// ratchet.
    pub backward_friction: Option<f32>,
    /// Bounce from 0 to 1. A pair takes the larger one.
    pub restitution: f32,
    /// Rolling resistance of round shapes, as a share of their radius.
    pub rolling: f32,
    /// Speed of the surface along its border, for a conveyor belt.
    pub belt: f32,
    /// Factor on gravity.
    pub gravity_scale: f32,
    /// Loss of speed per second.
    pub damping: f32,
    /// Loss of spin per second.
    pub spin_damping: f32,
    /// Bodies with the same number other than 0 pass through each other.
    pub group: u32,
    /// False lets it pass through everything. Joints and gravity still move it.
    pub collides: bool,
}

impl Default for BodyDef {
    fn default() -> Self {
        Self {
            kind: Kind::Dynamic,
            position: Vec2::ZERO,
            angle: 0.0,
            velocity: Vec2::ZERO,
            spin: 0.0,
            shapes: Vec::new(),
            density: 1000.0,
            friction: 0.6,
            backward_friction: None,
            restitution: 0.0,
            rolling: 0.0,
            belt: 0.0,
            gravity_scale: 1.0,
            damping: 0.0,
            spin_damping: 0.0,
            group: 0,
            collides: true,
        }
    }
}

/// Shapes with everything that follows from them. Bodies share it when a world is cloned.
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    /// Shapes in the frame of the body.
    pub shapes: Vec<Shape>,
    /// Convex parts, seen from the center of mass.
    pub parts: Vec<Part>,
    /// Center of mass in the frame of the body.
    pub center: Vec2,
    /// Area of all shapes.
    pub area: f32,
    /// Second moment of the area around the center.
    pub second: f32,
    /// Distance from the center to the farthest point.
    pub reach: f32,
}

impl Geometry {
    pub(super) fn new(shapes: Vec<Shape>) -> Result<Self, FlatError> {
        let shapes = shapes
            .into_iter()
            .map(Shape::checked)
            .collect::<Result<Vec<_>, _>>()?;
        Self::from_checked(shapes)
    }

    pub(super) fn from_checked(shapes: Vec<Shape>) -> Result<Self, FlatError> {
        let all: Vec<_> = shapes.iter().map(Shape::moments).collect();
        let area: f32 = all.iter().map(|m| m.area).sum();
        if area.is_nan() || area <= 0.0 {
            return Err(FlatError::Empty);
        }
        let center = all
            .iter()
            .fold(Vec2::ZERO, |sum, m| sum + m.center * (m.area / area));
        let second = all
            .iter()
            .map(|m| {
                let d = m.center - center;
                m.second + m.area * d.dot(d)
            })
            .sum();
        let parts: Vec<Part> = shapes.iter().flat_map(|s| s.parts(center)).collect();
        if parts.is_empty() {
            return Err(FlatError::Empty);
        }
        let reach = parts
            .iter()
            .flat_map(|part| part.points.iter().map(|p| p.length() + part.radius))
            .fold(0.0, f32::max);
        Ok(Self {
            shapes,
            parts,
            center,
            area,
            second,
            reach,
        })
    }
}

/// A body in a world. Its velocities and coefficients may be changed at any time.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    /// What moves it.
    pub kind: Kind,
    /// Center of mass in the world.
    pub position: Vec2,
    /// Radians, counterclockwise. It counts full turns.
    pub angle: f32,
    /// Speed of the center of mass.
    pub velocity: Vec2,
    /// Radians per second.
    pub spin: f32,
    /// Force for the next step in newtons.
    pub force: Vec2,
    /// Torque for the next step.
    pub torque: f32,
    /// Friction.
    pub friction: f32,
    /// Friction while the body slides towards its own -X, if it differs.
    pub backward_friction: Option<f32>,
    /// Bounce.
    pub restitution: f32,
    /// Rolling resistance.
    pub rolling: f32,
    /// Speed of the surface.
    pub belt: f32,
    /// Factor on gravity.
    pub gravity_scale: f32,
    /// Loss of speed per second.
    pub damping: f32,
    /// Loss of spin per second.
    pub spin_damping: f32,
    /// Bodies with the same number other than 0 pass through each other.
    pub group: u32,
    /// False lets it pass through everything. Joints and gravity still move it.
    pub collides: bool,
    /// Kilograms per square meter.
    pub density: f32,
    /// False after [`remove`](super::World::remove).
    pub present: bool,
    /// False while it sleeps.
    pub awake: bool,
    /// How long it has hardly moved, in seconds.
    pub still: f32,
    /// Shapes and parts.
    pub geometry: Arc<Geometry>,
}

impl Body {
    pub(super) fn new(def: BodyDef) -> Result<Self, FlatError> {
        let numbers = [
            def.angle,
            def.spin,
            def.friction,
            def.backward_friction.unwrap_or(0.0),
            def.restitution,
            def.rolling,
            def.belt,
            def.gravity_scale,
            def.damping,
            def.spin_damping,
        ];
        let finite = def.position.is_finite()
            && def.velocity.is_finite()
            && numbers.iter().all(|v| v.is_finite());
        if !finite {
            return Err(FlatError::NotFinite("body"));
        }
        if !(def.density.is_finite() && def.density > 0.0) {
            return Err(FlatError::BadDensity);
        }
        let geometry = Geometry::new(def.shapes)?;
        let position = def.position + Rot::new(def.angle).apply(geometry.center);
        Ok(Self {
            kind: def.kind,
            position,
            angle: def.angle,
            velocity: def.velocity,
            spin: def.spin,
            force: Vec2::ZERO,
            torque: 0.0,
            friction: def.friction.max(0.0),
            backward_friction: def.backward_friction.map(|f| f.max(0.0)),
            restitution: def.restitution.clamp(0.0, 1.0),
            rolling: def.rolling.max(0.0),
            belt: def.belt,
            gravity_scale: def.gravity_scale,
            damping: def.damping.max(0.0),
            spin_damping: def.spin_damping.max(0.0),
            group: def.group,
            collides: def.collides,
            density: def.density,
            present: true,
            awake: true,
            still: 0.0,
            geometry: Arc::new(geometry),
        })
    }

    /// Mass in kilograms, as if it could move.
    pub fn mass(&self) -> f32 {
        self.density * self.geometry.area
    }

    /// Moment of inertia around the center of mass.
    pub fn inertia(&self) -> f32 {
        self.density * self.geometry.second
    }

    pub(super) fn is_dynamic(&self) -> bool {
        self.present && self.kind == Kind::Dynamic
    }

    /// Whether it moves now or can be moved by a touch.
    pub(super) fn is_active(&self) -> bool {
        self.present
            && match self.kind {
                Kind::Static => false,
                Kind::Kinematic => self.velocity != Vec2::ZERO || self.spin != 0.0,
                Kind::Dynamic => self.awake,
            }
    }

    /// Place of the center of mass, in which the parts are given.
    pub fn center(&self) -> Place {
        Place::new(self.position, self.angle)
    }

    /// Place of the frame in which the shapes are given.
    pub fn frame(&self) -> Place {
        let rotation = Rot::new(self.angle);
        Place {
            position: self.position - rotation.apply(self.geometry.center),
            rotation,
        }
    }

    /// Moves the frame of the body without giving it speed.
    pub fn set_frame(&mut self, position: Vec2, angle: f32) {
        self.angle = angle;
        self.position = position + Rot::new(angle).apply(self.geometry.center);
        self.wake();
    }

    /// Wakes the body up.
    pub fn wake(&mut self) {
        self.awake = true;
        self.still = 0.0;
    }

    /// Friction while the body slides along a direction of the world.
    pub(super) fn friction_along(&self, direction: Vec2) -> f32 {
        match self.backward_friction {
            Some(back) if Rot::new(self.angle).undo(direction).x < 0.0 => back,
            _ => self.friction,
        }
    }

    /// Speed of the material at a point of the world.
    pub fn velocity_at(&self, point: Vec2) -> Vec2 {
        self.velocity + turning(self.spin, point - self.position)
    }

    /// A sudden push at a point of the world, in newton seconds.
    pub fn push(&mut self, impulse: Vec2, at: Vec2) {
        if self.kind == Kind::Dynamic {
            self.velocity += impulse * (1.0 / self.mass());
            self.spin += (at - self.position).cross(impulse) / self.inertia();
            self.wake();
        }
    }

    /// Box around the body.
    pub fn bounds(&self) -> Bounds {
        let place = self.center();
        self.geometry
            .parts
            .iter()
            .fold(Bounds::EMPTY, |b, part| b.union(part.bounds(place)))
    }

    /// Whether a point of the world lies in the body.
    pub fn contains(&self, point: Vec2) -> bool {
        let local = self.frame().undo(point);
        self.present
            && self
                .geometry
                .shapes
                .iter()
                .any(|s| s.distance(local) <= 0.0)
    }
}
