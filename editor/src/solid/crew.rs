//! The robots of a scene while the simulation runs: who steers, what the sensors see, and what each
//! robot with SLAM makes of it.
//!
//! What moves in here is part of every recorded pose, so an older moment shows the map of that moment.
//! All settings are in the document. A sensor rides on what it hangs below in the tree.

use super::Solid;
use super::build::{Cast, Place, extent};
use super::catalog;
use super::document::{Document, Kind, Node, Sensor};
use super::draw::{matrix, paint, tint};
use super::lines::{BLUE, GREEN, Ink, RED, YELLOW};
use super::mapping::{MapReport, Mind, settings};
use super::sensors::{Eye, Obstacles, case};
use super::shape::Key;
use super::store::{Store, limit};
use super::vehicle::{self, Driver};
use crate::space::{Drawing, Item};
use crate::viewport::math::{Vec3, X, Y, Z, add, dot, scale, turn};
use render::studio::Particle;
use std::sync::Arc;

/// Fastest change of the speed of a vehicle, in m/s².
const PUSH: f32 = 5.0;
/// Radius of a drawn point of a scan, in meters.
const POINT: f32 = 0.022;

#[derive(Clone, Debug, Default)]
pub struct Crew {
    pub drivers: Vec<Driver>,
    pub eyes: Vec<Eye>,
    pub minds: Vec<Mind>,
}

impl Crew {
    /// Memory that a copy does not share with the one from a step before.
    pub fn bytes(&self) -> usize {
        let fresh = |id: u32| self.eyes.iter().any(|e| e.id == id && e.fresh);
        let seen = self.eyes.iter().filter(|e| e.fresh).map(Eye::bytes);
        let known = self.minds.iter().filter(|m| fresh(m.eye)).map(Mind::bytes);
        seen.chain(known).sum()
    }
}

/// Whether the simulation has to know about a change of it, although it has no body.
pub fn is_crew(kind: &Kind) -> bool {
    kind.measures() || matches!(kind, Kind::Vehicle { .. } | Kind::Slam { .. })
}

/// Where a sensor goes on something with this corner: on top, the camera in front.
pub fn spot(kind: &Kind, [x, y, _]: Vec3) -> Vec3 {
    match kind {
        Kind::Slam { .. } => [0.0; 3],
        Kind::Camera { .. } => [0.34 * x, y + 0.055, 0.0],
        _ => [-0.12 * x, y + 0.045, 0.0],
    }
}

/// Whether the simulation can go on when one becomes the other.
pub fn is_tuned(a: &Kind, b: &Kind) -> bool {
    match (a, b) {
        (Kind::Lidar { .. }, Kind::Lidar { .. })
        | (Kind::Slam { .. }, Kind::Slam { .. })
        | (Kind::Camera { .. }, Kind::Camera { .. }) => true,
        (Kind::Vehicle { .. }, Kind::Vehicle { .. }) => vehicle::hull(a) == vehicle::hull(b),
        _ => false,
    }
}

impl Solid {
    // ---- Who is where

    /// How far that has moved which carries this object, if anything does.
    fn ride(&self, id: u32) -> Option<Place> {
        let carrier = self.carrier(id).filter(|_| self.is_away(id));
        carrier.filter(|c| c.0 != id).map(|c| c.1)
    }

    /// The point that a camera looks at now. It moves along with what carries the camera.
    pub(super) fn aim(&self, node: &Node) -> Option<Vec3> {
        let Kind::Camera { target, .. } = node.kind else {
            return None;
        };
        Some(self.ride(node.id).map_or(target, |way| way.apply(target)))
    }

    /// The point in the document of something that a camera looks at now.
    pub(super) fn aim_from_start(&self, id: u32, aim: Vec3) -> Vec3 {
        self.ride(id).map_or(aim, |way| way.back().apply(aim))
    }

    /// The robot that a sensor belongs to: what carries it, or else what it hangs below.
    fn robot_of(&self, doc: &Document, id: u32) -> Option<u32> {
        let carrier = self.carrier(id).map(|c| c.0).filter(|c| *c != id);
        carrier.or(doc.node(id)?.parent)
    }

    /// The sensor that a brain uses: one of the wanted kind on the same robot, or any other.
    fn sensor_of(&self, doc: &Document, brain: &Node) -> Option<u32> {
        let Kind::Slam { sensor, .. } = brain.kind else {
            return None;
        };
        let robot = self.robot_of(doc, brain.id)?;
        let all = doc.nodes.iter().filter(|n| n.kind.measures());
        let own: Vec<_> = all
            .filter(|n| self.robot_of(doc, n.id) == Some(robot))
            .collect();
        let wanted = |n: &&&Arc<Node>| {
            matches!(
                (sensor, &n.kind),
                (Sensor::Lidar, Kind::Lidar { .. }) | (Sensor::Camera, Kind::Camera { .. })
            )
        };
        own.iter().find(wanted).or(own.first()).map(|n| n.id)
    }

    // ---- The simulation

    /// Brings the robots in line with the document. What is still the same goes on as it was.
    pub(super) fn man_robots(&mut self) {
        let old = std::mem::take(&mut self.crew);
        let cast = Arc::clone(&self.cast);
        let mut crew = Crew::default();
        for node in cast.doc.nodes.iter().filter(|n| is_crew(&n.kind)) {
            let id = node.id;
            if let Kind::Vehicle { .. } = node.kind {
                let known = old.drivers.iter().find(|d| d.id == id).cloned();
                crew.drivers.push(known.unwrap_or_else(|| Driver::new(id)));
            } else if node.kind.measures() {
                let known = old.eyes.iter().find(|e| e.id == id).cloned();
                let mut eye = known.unwrap_or_else(|| Eye::new(id));
                self.measure(&cast, &mut eye);
                eye.hurry();
                crew.eyes.push(eye);
            } else if let Some(eye) = self.sensor_of(&cast.doc, node)
                && let Some(sensor) = cast.doc.node(eye)
            {
                let settings = settings(&node.kind, &sensor.kind);
                let fresh = Mind {
                    id,
                    eye,
                    settings,
                    known: None,
                };
                let same = |m: &&Mind| (m.id, m.eye, m.settings) == (id, eye, settings);
                let known = old.minds.iter().find(same).filter(|_| self.steps > 0);
                crew.minds.push(known.cloned().unwrap_or(fresh));
            }
        }
        // The first scan is on the map before anything moves.
        for mind in crew.minds.iter_mut().filter(|m| m.known.is_none()) {
            if let Some(eye) = crew.eyes.iter().find(|e| e.id == mind.eye) {
                mind.think(eye, 0.0, self.floor_below(mind.id));
            }
        }
        self.crew = crew;
    }

    /// Turns the wheels. Comes before the step of the physics.
    pub(super) fn drive_vehicles(&mut self, dt: f32) {
        let mut drivers = std::mem::take(&mut self.crew.drivers);
        let cast = Arc::clone(&self.cast);
        for driver in &mut drivers {
            let Some(kind) = cast.doc.node(driver.id).map(|n| vehicle::grown(n)) else {
                continue;
            };
            let (
                Kind::Vehicle {
                    chassis,
                    size,
                    wheel,
                    speed: most,
                    turning,
                    ..
                },
                Some(part),
            ) = (&kind, cast.actor(driver.id).and_then(|a| a.parts.first()))
            else {
                continue;
            };
            let body = &self.world.state.rigid_bodies[part.body];
            let place = Place::of_body(body);
            let [ahead, up] = [X, Y].map(|axis| turn(place.q, axis));
            // Who lies on the side, falls or is fixed cannot drive.
            if body.inv_mass == 0.0 || up[1] < 0.4 || body.v[1].abs() > 2.0 {
                continue;
            }
            let near = |range| Obstacles::around(&self.world, &[part.body], place.at, range);
            let wish = driver.decide(&kind, &place, cast.track(driver.id), near, dt);
            let body = &mut self.world.state.rigid_bodies[part.body];
            if wish != [0.0; 2] {
                body.wake();
            } else if body.sleeping {
                continue;
            }
            let now = dot(body.v, ahead);
            let speed = now + (wish[0] * most - now).clamp(-PUSH * dt, PUSH * dt);
            // Wheels roll ahead, but they do not slide to the side.
            body.v = [speed * ahead[0], body.v[1], speed * ahead[2]];
            let fastest = vehicle::sharpest(*chassis, size[0], speed).min(turning.to_radians());
            let tumble = vehicle::across(body.omega, up);
            body.omega = add(tumble, scale(up, wish[1] * fastest));
            driver.roll(speed * dt, *wheel);
        }
        self.crew.drivers = drivers;
    }

    /// Lets the sensors measure and the robots think. Comes after the step of the physics.
    pub(super) fn sense(&mut self, dt: f32) {
        if self.crew.eyes.is_empty() {
            return;
        }
        let mut crew = std::mem::take(&mut self.crew);
        let cast = Arc::clone(&self.cast);
        for eye in &mut crew.eyes {
            let kind = cast.doc.node(eye.id).map(|n| &n.kind);
            if kind.is_some_and(|kind| eye.is_due(kind, dt)) {
                self.measure(&cast, eye);
            }
        }
        for mind in &mut crew.minds {
            let eye = crew.eyes.iter().find(|e| e.id == mind.eye && e.fresh);
            let brain = cast.doc.node(mind.id).map(|n| &n.kind);
            if let (Some(eye), Some(Kind::Slam { wheel_error, .. })) = (eye, brain) {
                mind.think(eye, *wheel_error, self.floor_below(mind.id));
            }
        }
        self.crew = crew;
    }

    /// Height of the lowest point of the robot that a brain belongs to.
    fn floor_below(&self, brain: u32) -> f32 {
        let robot = self.robot_of(&self.cast.doc, brain);
        let corners = robot.and_then(|robot| self.corners(robot));
        corners.map_or(0.0, |[low, _]| low[1])
    }

    fn measure(&self, cast: &Cast, eye: &mut Eye) {
        let Some(node) = cast.doc.node(eye.id) else {
            return;
        };
        let range = match node.kind {
            Kind::Lidar { range, .. } => range,
            Kind::Camera { depth, .. } => depth,
            _ => return,
        };
        let start = Place::of(&node.transform);
        let place = self.carrier(node.id).map_or(start, |c| c.1.after(&start));
        let mut own = Vec::new();
        if let Some((carrier, _)) = self.carrier(node.id) {
            let riders = cast.rider(carrier).into_iter().flat_map(|r| &r.bodies);
            for actor in riders.chain([&carrier]).filter_map(|id| cast.actor(*id)) {
                own.extend(actor.parts.iter().map(|part| part.body));
            }
        }
        let obstacles = Obstacles::around(&self.world, &own, place.at, range);
        eye.measure(&node.kind, &place, self.aim(node), &obstacles);
    }

    // ---- New ones

    /// On which object a new sensor goes: the one under `at`, or the selected one.
    fn robot_for(&self, kind: &str, at: Option<Vec3>, selection: &[u32]) -> Option<u32> {
        let moves = |id: u32| {
            let parts = self
                .cast
                .actor(id)
                .map(|a| &a.parts[..])
                .unwrap_or_default();
            let bodies = &self.world.state.rigid_bodies;
            let is_link = self.cast.robots.iter().any(|r| r.links().any(|l| l == id));
            let loose = parts.iter().any(|p| bodies[p.body].inv_mass > 0.0);
            is_link || kind != "camera" && loose
        };
        let is_vehicle = |node: &Node| matches!(node.kind, Kind::Vehicle { .. });
        let mut next = match at {
            Some(at) => self.surface_at(at),
            None => selection.first().copied(),
        };
        let hand = |id: u32| self.cast.robots.iter().find(|r| r.id == id)?.links().last();
        next = next.map(|id| hand(id).unwrap_or(id));
        while let Some(node) = next.and_then(|id| self.doc.node(id)) {
            if is_vehicle(node) || moves(node.id) {
                return Some(node.id);
            }
            next = node.parent;
        }
        let mut vehicles = self.doc.nodes.iter().filter(|n| is_vehicle(n));
        let anywhere = kind == "slam" || kind == "lidar" && at.is_none();
        vehicles.next().filter(|_| anywhere).map(|n| n.id)
    }

    /// Adds a LiDAR, a camera or a brain, on a robot if there is one. A brain brings what it needs.
    pub(super) fn add_sensor(
        &self,
        doc: &mut Document,
        store: &mut Store,
        kind: &str,
        at: Option<Vec3>,
        (landing, name, selection): (Vec3, Option<&str>, &[u32]),
    ) -> Result<Vec<u32>, String> {
        let mut robot = self.robot_for(kind, at, selection);
        let mut made = catalog::add(doc, store, kind, landing, name)?;
        if kind == "slam" && robot.is_none() {
            let rover = catalog::add(doc, store, "rover", landing, None)?;
            robot = rover.first().copied();
            made.extend(rover);
        }
        let Some(robot) = robot else {
            return Ok(made);
        };
        self.mount(doc, store, made[0], robot, at);
        let family = doc.family(robot);
        let mut own = family.iter().filter_map(|id| doc.node(*id));
        if kind == "slam" && !own.any(|n| n.kind.measures()) {
            let lidar = catalog::add(doc, store, "lidar", landing, None)?;
            self.mount(doc, store, lidar[0], robot, None);
            made.extend(lidar);
        }
        Ok(made)
    }

    fn mount(&self, doc: &mut Document, store: &mut Store, id: u32, robot: u32, at: Option<Vec3>) {
        let Some(carrier) = doc.node(robot) else {
            return;
        };
        let now = self.place(robot).unwrap_or(Place::of(&carrier.transform));
        let [_, high] = extent(carrier, store).unwrap_or_default();
        let Some(node) = doc.node_mut(id) else {
            return;
        };
        let here = match at {
            Some(at) if !matches!(node.kind, Kind::Slam { .. }) => {
                add(at, scale(turn(now.q, Y), 0.05))
            }
            _ => now.apply(spot(&node.kind, high)),
        };
        let start = self.to_start(robot, &Place { at: here, q: now.q });
        node.parent = Some(robot);
        start.write(&mut node.transform);
        if let Kind::Camera { target, .. } = &mut node.kind {
            *target = start.apply([3.0, -0.25, 0.0]);
        }
    }

    // ---- The picture

    /// Which part of the way around the wheels of a vehicle have rolled.
    pub(super) fn rolled(&self, id: u32) -> f32 {
        let driver = self.crew.drivers.iter().find(|d| d.id == id);
        driver.map_or(0.0, |d| d.rolled)
    }

    /// The case of a sensor and its place.
    pub(super) fn sensor_case(&self, node: &Node) -> Option<(Kind, Place)> {
        case(&node.kind, &self.place(node.id)?, self.aim(node))
    }

    pub(super) fn draw_crew(&self, store: &mut Store, chosen: &[u32], out: &mut Drawing) {
        let scene = self.scene();
        for old in scene.nodes.iter().filter(|n| is_crew(&n.kind)) {
            let node = self.doc.node(old.id).unwrap_or(old);
            if !scene.is_shown(node) {
                continue;
            }
            if let Some((shape, place)) = self.sensor_case(node)
                && let Some(form) = store.form(&shape)
            {
                let look = store.look(&form, &node.uv);
                out.items.push(Item {
                    id: node.id,
                    key: look.key,
                    mesh: look.mesh,
                    transform: matrix(&place, [1.0; 3]),
                    material: paint(&node.material, &node.uv, false),
                    base_map: None,
                    normal_map: None,
                    orm_map: None,
                    tint: tint(node.id),
                    casts_shadow: true,
                    decal: false,
                });
            }
            if out.bare {
                continue;
            }
            let chosen = chosen.contains(&node.id);
            if let Some(eye) = self.crew.eyes.iter().find(|e| e.id == node.id) {
                self.draw_scan(node, eye, chosen, out);
            }
            if let Some(mind) = self.crew.minds.iter().find(|m| m.id == node.id) {
                draw_map(store, node, mind, out);
            }
        }
    }

    fn draw_scan(&self, node: &Node, eye: &Eye, chosen: bool, out: &mut Drawing) {
        let shows = matches!(
            node.kind,
            Kind::Lidar { points: true, .. } | Kind::Camera { .. }
        );
        if !shows && !chosen {
            return;
        }
        let [r, g, b] = node.material.color.linear();
        let color = [r, g, b, 1.0];
        out.particles
            .extend(eye.points.iter().map(|center| Particle {
                center: *center,
                radius: POINT,
                color,
            }));
        if let Some(place) = self.place(node.id).filter(|_| chosen) {
            let mut ink = Ink(&mut out.lines);
            for point in eye.points.iter() {
                ink.line(place.at, *point, [r, g, b], 0.25);
            }
        }
    }

    // ---- Numbers for the page

    pub(super) fn map_reports(&self) -> Vec<MapReport> {
        let scene = self.scene();
        let report = |mind: &Mind| {
            let node = scene.node(mind.id)?;
            Some(MapReport {
                name: node.name.clone(),
                robot: self.robot_of(scene, mind.id),
                ..mind.report()?
            })
        };
        self.crew.minds.iter().filter_map(report).collect()
    }

    pub(super) fn known_map(&self, id: u32) -> Option<&super::mapping::Known> {
        let mind = self.crew.minds.iter().find(|m| m.id == id)?;
        mind.known.as_deref()
    }
}

/// The walls that the robot knows, its ways, and an arrow where it thinks it is.
fn draw_map(store: &mut Store, node: &Node, mind: &Mind, out: &mut Drawing) {
    let (Some(known), Some(report)) = (&mind.known, mind.report()) else {
        return;
    };
    let Kind::Slam { map, ways, .. } = node.kind else {
        return;
    };
    if map {
        let mut key = Key::new();
        key.add(u64::from(node.id));
        key.add(known.key());
        let key = key.done();
        limit(&mut store.maps);
        let make = || Arc::new(known.walls());
        let mesh = store.maps.entry(key).or_insert_with(make).clone();
        if !mesh.indices.is_empty() {
            let mut material = paint(&node.material, &node.uv, false);
            material.emissive = scale(node.material.color.linear(), 0.5);
            out.items.push(Item {
                // Nobody's, so that it gets no outline.
                id: 0,
                key,
                mesh,
                transform: matrix(&Place::HOME, [1.0; 3]),
                material,
                base_map: None,
                normal_map: None,
                orm_map: None,
                tint: tint(node.id),
                casts_shadow: false,
                decal: false,
            });
        }
    }
    let height = known.floor + 0.02;
    let mut ink = Ink(&mut out.lines);
    if ways {
        for [x1, z1, x2, z2, kind] in known.lines() {
            let color = [GREEN, RED, BLUE, YELLOW][kind as usize];
            ink.line([x1, height, z1], [x2, height, z2], color, 0.9);
        }
    }
    let [_, _, [x, z, angle]] = report.places;
    let at = [x, height + 0.01, z];
    let ahead = [0.45 * angle.cos(), 0.0, -0.45 * angle.sin()];
    ink.circle(at, [X, Z].map(|axis| scale(axis, 0.3)), BLUE, 1.0);
    ink.arrow(at, ahead, BLUE);
}
