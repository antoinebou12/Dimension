//! Commands that change what is in the scene.

use super::build::{Place, STILL};
use super::cut::Blade;
use super::document::{Curve, Joined, Kind, Node, Transform};
use super::live::Carry;
use super::route;
use super::tools::MeshTool;
use super::{Solid, catalog, props};
use crate::command::Command;
use crate::viewport::math::{Vec3, add, inverse, length, mul, scale, sub, turn, unit};
use parse::json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

/// Objects that a scene may have, so that a slip of the finger does not fill the memory.
const MOST: usize = 20_000;

fn only(id: Option<u32>, selection: &[u32]) -> Result<u32, String> {
    id.or(selection.first().copied())
        .ok_or_else(|| "Select an object first".into())
}

impl Solid {
    pub(super) fn add_kind(
        &mut self,
        kind: &str,
        at: Option<Vec3>,
        name: Option<&str>,
        selection: &[u32],
    ) -> Result<Vec<u32>, String> {
        if at.is_some_and(|at| at.iter().any(|v| !v.is_finite() || v.abs() > 1e4)) {
            return Err("at: the point is more than 10 km away".into());
        }
        self.go_on();
        self.keep_pieces();
        let wish = at;
        let at = at.unwrap_or_else(|| self.landing());
        let mut doc = self.doc.clone();
        let made = if ["lidar", "camera", "slam"].contains(&kind) {
            let mut store = self.store.take();
            let made = self.add_sensor(&mut doc, &mut store, kind, wish, (at, name, selection));
            self.store.replace(store);
            made?
        } else {
            catalog::add(&mut doc, self.store.get_mut(), kind, at, name)?
        };
        if kind == "decal" {
            let parent = self
                .surface_at(at)
                .ok_or("A decal needs a surface under it")?;
            let start = self.to_start(parent, &Place { at, q: STILL });
            if let Some(node) = made.first().and_then(|id| doc.node_mut(*id)) {
                node.parent = Some(parent);
                start.write(&mut node.transform);
            }
        }
        self.doc = doc;
        if self.is_physical(&made) || made.iter().any(|id| self.has_body(*id)) {
            self.rebuild(&Carry::default(), true);
        } else {
            self.show_change(&made);
        }
        Ok(made)
    }

    fn has_body(&self, id: u32) -> bool {
        self.doc.node(id).is_some_and(|n| {
            !matches!(
                n.kind,
                Kind::Group
                    | Kind::Light { .. }
                    | Kind::Camera { .. }
                    | Kind::Decal { .. }
                    | Kind::Cloud { .. }
                    | Kind::Path { .. }
                    | Kind::Lidar { .. }
                    | Kind::Slam { .. }
            )
        })
    }

    /// Adds points of the world to the end of a path, or makes a new path of them.
    fn draw_path(
        &mut self,
        points: &[Vec3],
        id: Option<u32>,
        close: bool,
    ) -> Result<Value, String> {
        let far = |p: &Vec3| p.iter().any(|v| !v.is_finite() || v.abs() > 1e4);
        if points.is_empty() || points.iter().any(far) {
            return Err("points: a path needs at least one point [x, y, z] nearby".into());
        }
        let id = match id {
            Some(id) => id,
            None => {
                let sum = points.iter().fold([0.0; 3], |sum, p| add(sum, *p));
                let kind = Kind::Path {
                    points: Vec::new(),
                    curve: Curve::Smooth,
                    closed: false,
                };
                let mut node = Node::new(self.doc.next_id(), self.doc.free_name("Path"), kind);
                node.transform.position = scale(sum, 1.0 / points.len() as f32);
                self.doc.nodes.push(Arc::new(node));
                self.doc.nodes[self.doc.nodes.len() - 1].id
            }
        };
        let mut node = Node::clone(self.doc.get(id)?);
        let place = Place::of(&node.transform).back();
        let size = node.transform.scale;
        let Kind::Path {
            points: all,
            closed,
            ..
        } = &mut node.kind
        else {
            return Err(format!("{} is not a path", node.name));
        };
        for p in points {
            let p = place.apply(*p);
            let p = [0, 1, 2].map(|k| p[k] / size[k]);
            // The second click of a double click.
            if all.last().is_none_or(|last| length(sub(*last, p)) > 1e-3) {
                all.push(p);
            }
        }
        if all.len() > route::MOST {
            return Err(format!("A path has at most {} points", route::MOST));
        }
        *closed |= close && all.len() > 2;
        if let Some(slot) = self.doc.index(id) {
            self.doc.nodes[slot] = Arc::new(node);
        }
        self.show_change(&[id]);
        Ok(json!({ "ids": [id] }))
    }

    /// Brings a change of objects without bodies to the picture, and to the world if it matters
    /// there.
    fn show_change(&mut self, ids: &[u32]) {
        if self.is_physical(ids) {
            self.rebuild(&Carry::default(), true);
        } else {
            self.structure += 1;
            let cast = Arc::make_mut(&mut self.cast);
            (cast.structure, cast.doc) = (self.structure, self.doc.clone());
        }
    }

    /// The place in the document of something that is carried by an object and is here now.
    pub(super) fn to_start(&self, carrier: u32, now: &Place) -> Place {
        match self.carrier(carrier).filter(|_| self.is_away(carrier)) {
            Some((_, shift)) => shift.back().after(now),
            None => *now,
        }
    }

    pub(super) fn set_transform(
        &mut self,
        id: u32,
        path: &str,
        value: &Value,
    ) -> Result<(), String> {
        self.go_on();
        if self.doc.node(id).is_none() {
            self.keep_pieces();
        }
        let mut wish = Node::clone(self.doc.get(id)?);
        let now = self.place(id).unwrap_or(Place::of(&wish.transform));
        if self.is_away(id) {
            now.write(&mut wish.transform);
        }
        let before = wish.transform;
        props::set_node(&mut wish, path, value)?;
        if let Some(rider) = self.cast.rider(id) {
            // It slides along its path, and turns against the direction of that.
            match path {
                "transform.position" => {
                    let start = rider.start_near(wish.transform.position, self.clock);
                    return self.set_one(id, "follow.start", &json!(start));
                }
                "transform.rotation" => {
                    let q = mul(inverse(rider.heading(self.clock)), wish.transform.turn());
                    if let Some(node) = self.doc.node_mut(id) {
                        node.transform.set_turn(q);
                    }
                    self.rebuild(&Carry::default(), false);
                    return Ok(());
                }
                _ => {}
            }
        }
        let way = match path {
            "transform.position" => Place {
                at: sub(wish.transform.position, before.position),
                q: STILL,
            },
            "transform.rotation" => {
                let q = mul(wish.transform.turn(), inverse(now.q));
                Place {
                    at: sub(now.at, turn(q, now.at)),
                    q,
                }
            }
            _ => return self.stretch(id, wish.transform.scale),
        };
        self.move_by(id, &way, &wish.transform);
        Ok(())
    }

    /// Moves an object with everything below it. `exact` is where the object itself comes to.
    fn move_by(&mut self, id: u32, way: &Place, exact: &Transform) {
        let mut family = self.doc.family(id);
        for node in &self.doc.nodes {
            if let Kind::Joint { a, b, .. } = node.kind {
                let mut ends = [a, b].into_iter().flatten().peekable();
                let all = ends.peek().is_some() && ends.all(|end| family.contains(&end));
                if all && !family.contains(&node.id) {
                    family.push(node.id);
                }
            }
        }
        let started = self.is_away(id);
        let changes: Vec<_> = family
            .iter()
            .filter_map(|f| {
                self.doc.node(*f)?;
                let Some((carrier, shift)) = self.carrier(*f).filter(|_| started) else {
                    return Some((*f, *way, true));
                };
                let change = way.after(&shift);
                let own = family.contains(&carrier);
                Some((
                    *f,
                    if own {
                        change
                    } else {
                        shift.back().after(&change)
                    },
                    own,
                ))
            })
            .collect();
        for (f, change, in_world) in changes {
            let Some(node) = self.doc.node_mut(f) else {
                continue;
            };
            let target = change.after(&Place::of(&node.transform));
            if f == id && in_world {
                node.transform.position = exact.position;
                node.transform.rotation = exact.rotation;
            } else {
                node.transform.position = target.at;
                if way.q != STILL || started {
                    node.transform.set_turn(target.q);
                }
            }
            match &mut node.kind {
                Kind::Robot { waypoints, .. } => {
                    waypoints.iter_mut().for_each(|p| *p = way.apply(*p));
                }
                Kind::Camera { target, .. } if f != id => *target = change.apply(*target),
                _ => {}
            }
        }
        if self.is_physical(&family) {
            let carry = Carry {
                moved: family.iter().map(|f| (*f, *way)).collect(),
                fresh: vec![id],
                ..Carry::default()
            };
            self.rebuild(&carry, false);
        }
    }

    /// Scales an object, and what belongs to it along with it.
    fn stretch(&mut self, id: u32, size: Vec3) -> Result<(), String> {
        let node = self.doc.get(id)?.clone();
        let group = matches!(node.kind, Kind::Group | Kind::Robot { .. });
        let ratio = [0, 1, 2].map(|k| size[k] / node.transform.scale[k]);
        let home = Place::of(&node.transform);
        for f in self.doc.family(id) {
            let Some(part) = self.doc.node_mut(f) else {
                continue;
            };
            if f == id {
                part.transform.scale = size;
                continue;
            }
            let sticks = matches!(part.kind, Kind::Decal { .. } | Kind::Joint { .. });
            if group || sticks {
                let local = home.back().apply(part.transform.position);
                part.transform.position = home.apply([0, 1, 2].map(|k| local[k] * ratio[k]));
            }
            if group && !sticks {
                let grown = [0, 1, 2].map(|k| part.transform.scale[k] * ratio[k]);
                part.transform.scale = grown.map(|v| v.clamp(0.001, 1000.0));
            }
        }
        if self.is_physical(&self.doc.family(id)) {
            self.rebuild(&Carry::default(), true);
        }
        Ok(())
    }

    pub(super) fn edit_one(
        &mut self,
        command: &Command,
        selection: &[u32],
    ) -> Result<Value, String> {
        let some = |ids: &Option<Vec<u32>>| {
            let ids = ids.clone().unwrap_or_else(|| selection.to_vec());
            if ids.is_empty() {
                Err("Select an object first".to_string())
            } else {
                Ok(ids)
            }
        };
        match command {
            Command::MixPreset { name, offset } => self.mix_preset(name, *offset),
            Command::Duplicate { ids } => self.duplicate(&some(ids)?),
            Command::Delete { ids } => self.delete(&some(ids)?),
            Command::Rename { id, name } => {
                self.set_one(*id, "name", &json!(name))?;
                Ok(json!({}))
            }
            Command::Show { id, value } => {
                self.set_one(*id, "visible", &json!(value))?;
                Ok(json!({}))
            }
            Command::Lock { id, value } => {
                self.set_one(*id, "locked", &json!(value))?;
                Ok(json!({}))
            }
            Command::Reparent { id, ids, parent } => {
                let ids = id.map(|id| vec![id]).or(ids.clone());
                self.reparent(&some(&ids)?, *parent)
            }
            Command::Path { points, id, closed } => {
                self.draw_path(points, *id, closed.unwrap_or(false))
            }
            Command::Sculpt {
                id,
                points,
                brush,
                radius,
                amount,
            } => self.sculpt((*id, selection), points, *brush, *radius, *amount, false),
            Command::SetProfile3d { id, heights } => self.set_profile_3d(*id, selection, heights),
            Command::Heights { id, count, heights } => {
                self.set_heights((*id, selection), *count, heights)
            }
            Command::Joint {
                a,
                b,
                kind,
                anchor,
                axis,
                limits,
            } => self.connect([*a, *b], kind, *anchor, *axis, *limits),
            Command::Texture { id, recipe, slot } => {
                let id = only(*id, selection)?;
                let decal = matches!(self.doc.get(id)?.kind, Kind::Decal { .. });
                let path = match slot.as_deref() {
                    None | Some("base" | "all") if decal => "decal.picture",
                    None | Some("base" | "all") => "material.texture",
                    Some(slot) => {
                        return Err(format!(
                            "There is no slot \"{slot}\". A recipe fills all maps"
                        ));
                    }
                };
                self.set_one(id, path, recipe)?;
                Ok(json!({}))
            }
            Command::Cut {
                origin,
                normal,
                into,
                depth,
                until,
                kerf,
                ids,
                ..
            } => {
                let blade = Blade::new(*origin, *normal, *into, *depth, *until, *kerf)?;
                let ids = ids
                    .as_deref()
                    .or((!selection.is_empty()).then_some(selection));
                self.cut(&blade, ids)
            }
            Command::Boolean { a, b, op } => self.combine(*a, *b, op),
            Command::Fracture { id, pieces, seed } => {
                self.fracture(only(*id, selection)?, *pieces, *seed)
            }
            Command::Unwrap { id, method } => self.lay_flat(only(*id, selection)?, method),
            Command::Smooth { id, amount } => {
                self.change_mesh(only(*id, selection)?, MeshTool::Smooth, *amount)
            }
            Command::Subdivide { id, amount } => {
                self.change_mesh(only(*id, selection)?, MeshTool::Subdivide, *amount)
            }
            Command::Decimate { id, amount } => {
                self.change_mesh(only(*id, selection)?, MeshTool::Decimate, *amount)
            }
            Command::Remesh { id, amount } => {
                self.change_mesh(only(*id, selection)?, MeshTool::Remesh, *amount)
            }
            Command::Tetrahedralize { id, amount } => self.soften(only(*id, selection)?, *amount),
            _ => Err("The 3D space has no such command".into()),
        }
    }

    fn mix_preset(&mut self, name: &str, offset: Vec3) -> Result<Value, String> {
        use crate::space::Space;
        if offset.iter().any(|v| !v.is_finite() || v.abs() > 1e4) {
            return Err(format!(
                "offset: {offset:?} must be within ±10000 m per axis"
            ));
        }
        let mut source = Solid::new();
        source.open_scene(name)?;
        let nodes = source.doc.nodes;
        if self.doc.nodes.len() + nodes.len() > MOST {
            return Err(format!("A scene can have {MOST} objects at most"));
        }
        let numbers: HashMap<_, _> = nodes
            .iter()
            .map(|n| n.id)
            .zip(self.doc.next_id()..)
            .collect();
        let ids: Vec<_> = nodes
            .iter()
            .filter(|n| n.parent.is_none())
            .map(|n| numbers[&n.id])
            .collect();
        for node in nodes {
            let mut copy = Arc::unwrap_or_clone(node);
            if let Kind::Camera { target, .. } = &mut copy.kind {
                *target = add(*target, offset);
            }
            self.insert_copy(copy, &numbers, offset);
        }
        self.rebuild(&Carry::default(), true);
        Ok(json!({ "ids": ids }))
    }

    fn insert_copy(&mut self, mut copy: Node, ids: &HashMap<u32, u32>, aside: Vec3) {
        let position = &mut copy.transform.position;
        *position = add(*position, aside);
        copy.id = ids[&copy.id];
        copy.name = self.doc.free_name(&copy.name);
        copy.parent = copy.parent.map(|p| ids.get(&p).copied().unwrap_or(p));
        let path = &mut copy.follow.path;
        *path = path.map(|p| ids.get(&p).copied().unwrap_or(p));
        match &mut copy.kind {
            Kind::Joint { a, b, .. } => {
                for end in [a, b] {
                    *end = end.map(|e| ids.get(&e).copied().unwrap_or(e));
                }
            }
            Kind::Robot { waypoints, .. } => {
                waypoints.iter_mut().for_each(|p| *p = add(*p, aside));
            }
            Kind::Vehicle { path, .. } => {
                *path = path.map(|p| ids.get(&p).copied().unwrap_or(p));
            }
            _ => {}
        }
        self.doc.nodes.push(Arc::new(copy));
    }

    fn duplicate(&mut self, ids: &[u32]) -> Result<Value, String> {
        let mut family = Vec::new();
        let mut tops = Vec::new();
        for id in ids {
            self.doc.get(*id)?;
            let mut below = self.doc.family(*id);
            if !family.contains(id) {
                tops.push(*id);
                below.retain(|f| !family.contains(f));
                family.extend(below);
            }
        }
        for node in &self.doc.nodes {
            if let Kind::Joint { a, b, .. } = node.kind {
                let inside = |end: Option<u32>| end.is_some_and(|e| family.contains(&e));
                if inside(a) && inside(b) && !family.contains(&node.id) {
                    family.push(node.id);
                }
            }
        }
        if self.doc.nodes.len() + family.len() > MOST {
            return Err(format!("A scene can have {MOST} objects at most"));
        }
        let first = self.doc.next_id();
        let ids: HashMap<u32, u32> = family.iter().copied().zip(first..).collect();
        let wide = tops
            .iter()
            .filter_map(|id| self.bounds_of_id(Some(*id)))
            .fold(0.0_f32, |wide, [_, half]| wide.max(2.0 * half[0]));
        let aside = [(wide + 0.1).min(5.0), 0.0, 0.0];
        for id in &family {
            let Some(node) = self.doc.node(*id) else {
                continue;
            };
            let mut copy = Node::clone(node);
            let place = self.place(*id).unwrap_or(Place::of(&copy.transform));
            if self.steps > 0 {
                place.write(&mut copy.transform);
            }
            if let Kind::Camera { target, .. } = &mut copy.kind
                && node.parent.is_some()
            {
                *target = add(self.aim(node).unwrap_or(*target), aside);
            }
            self.insert_copy(copy, &ids, aside);
        }
        self.rebuild(&Carry::default(), true);
        let tops: Vec<u32> = tops.iter().map(|id| ids[id]).collect();
        Ok(json!({ "ids": tops }))
    }

    fn delete(&mut self, ids: &[u32]) -> Result<Value, String> {
        let mut gone = Vec::new();
        for id in ids {
            self.doc.get(*id)?;
            gone.extend(self.doc.family(*id));
        }
        // A joint without one of its ends holds nothing.
        for node in &self.doc.nodes {
            if let Kind::Joint { a, b, .. } = node.kind
                && [a, b].into_iter().flatten().any(|end| gone.contains(&end))
            {
                gone.push(node.id);
            }
        }
        let before = self.doc.nodes.len();
        self.doc.nodes.retain(|n| !gone.contains(&n.id));
        for node in &mut self.doc.nodes {
            if node.follow.path.is_some_and(|path| gone.contains(&path)) {
                Arc::make_mut(node).follow.path = None;
            }
            if let Kind::Vehicle {
                path: Some(path), ..
            } = node.kind
                && gone.contains(&path)
                && let Kind::Vehicle { path, .. } = &mut Arc::make_mut(node).kind
            {
                *path = None;
            }
        }
        self.rebuild(&Carry::default(), true);
        Ok(json!({ "ids": [], "deleted": before - self.doc.nodes.len() }))
    }

    fn reparent(&mut self, ids: &[u32], parent: Option<u32>) -> Result<Value, String> {
        if let Some(parent) = parent {
            self.doc.get(parent)?;
        }
        let mut doc = self.doc.clone();
        for &id in ids {
            let name = &self.doc.get(id)?.name;
            if parent.is_some_and(|parent| self.doc.family(id).contains(&parent)) {
                return Err(format!("{name} cannot be below itself"));
            }
            let Some(node) = doc.node_mut(id) else {
                continue;
            };
            node.parent = parent;
            let carried = self.carrier(id).is_none_or(|(carrier, _)| carrier != id);
            if carried && self.steps > 0 {
                let place = self.place(id).unwrap_or(Place::HOME);
                let start = parent.map_or(place, |parent| self.to_start(parent, &place));
                start.write(&mut node.transform);
                let aim = self.doc.node(id).and_then(|n| self.aim(n));
                if let (Kind::Camera { target, .. }, Some(aim)) = (&mut node.kind, aim) {
                    *target = start.after(&place.back()).apply(aim);
                }
            }
        }
        doc.check()?;
        self.doc = doc;
        self.rebuild(&Carry::default(), true);
        Ok(json!({}))
    }

    fn connect(
        &mut self,
        [a, b]: [u32; 2],
        kind: &str,
        anchor: Option<Vec3>,
        axis: Option<Vec3>,
        limits: Option<[f32; 2]>,
    ) -> Result<Value, String> {
        let joint = match kind {
            "ball" => Joined::Ball,
            "hinge" => Joined::Hinge,
            "weld" | "fixed" => Joined::Weld,
            "motor" => Joined::Motor,
            "spring" => Joined::Spring,
            _ => {
                return Err(format!(
                    "There is no joint \"{kind}\", but ball, hinge, fixed, motor and spring"
                ));
            }
        };
        if a == b {
            return Err("A joint needs two different objects".into());
        }
        for id in [a, b] {
            let node = self.doc.get(id)?;
            if self
                .cast
                .actor(id)
                .is_none_or(|actor| actor.parts.is_empty())
            {
                return Err(format!(
                    "{} is no rigid body, so no joint can hold it",
                    node.name
                ));
            }
        }
        let numbers = anchor
            .iter()
            .chain(&axis)
            .flatten()
            .chain(limits.iter().flatten());
        if numbers.into_iter().any(|v| !v.is_finite() || v.abs() > 1e4) {
            return Err("The joint is too far away".into());
        }
        let axis = match axis {
            Some(axis) => unit(axis).ok_or("axis: it has no direction")?,
            None => [0.0, 0.0, 1.0],
        };
        let middle = || {
            let at = [a, b].map(|id| self.bounds_of_id(Some(id)).map_or([0.0; 3], |b| b[0]));
            scale(add(at[0], at[1]), 0.5)
        };
        let at = anchor.unwrap_or_else(middle);
        let start = self.to_start(a, &Place { at, q: STILL });
        let mut maker = catalog::Maker::new(&mut self.doc);
        let id = maker.joint(joint, [a, b], start.at, Some(a));
        maker.change(id, |node| {
            node.transform.set_turn(start.q);
            if let Kind::Joint {
                axis: way,
                limited,
                low,
                high,
                ..
            } = &mut node.kind
            {
                *way = axis;
                if let Some([from, to]) = limits {
                    *limited = true;
                    [*low, *high] = [from.min(to), from.max(to)].map(|v| v.clamp(-180.0, 180.0));
                }
            }
        });
        self.rebuild(&Carry::default(), true);
        Ok(json!({ "ids": [id] }))
    }
}
