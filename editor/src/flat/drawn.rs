//! What the command `draw` does with an outline: a new body, another outline for a body, or a hole.

use super::Flat;
use super::cut::cut_out;
use super::document::{Kind, Node};
use super::kit::{PALETTE, color};
use super::matter::{CHOICES, Matter};
use super::shape;
use crate::command::Command;
use crate::outline::{Knot, Ring, corners, ellipse, smooth};
use parse::json::{FromJson, Value, json};
use physics::flat::{Bounds, Vec2, moments, outline};
use std::sync::Arc;

const MOST_KNOTS: usize = 2000;

impl Flat {
    pub(super) fn drawn(&mut self, command: &Command, selection: &[u32]) -> Result<Value, String> {
        let Command::Draw {
            points,
            holes,
            smooth: round,
            id,
            cut,
            material,
            name,
        } = command
        else {
            return Err("draw: this is another command".into());
        };
        if points.len() + holes.iter().map(Vec::len).sum::<usize>() > MOST_KNOTS {
            return Err(format!("points: there are more than {MOST_KNOTS}"));
        }
        let rounded = |ring: &Ring| match round {
            true => smooth(&ring.iter().map(|k| k.at).collect::<Vec<_>>()),
            false => ring.clone(),
        };
        let ring = rounded(points);
        let holes: Vec<Ring> = holes.iter().map(rounded).collect();
        let border = outline(&corners(&ring)).map_err(|e| format!("draw: {e}"))?;
        if *cut {
            return self.cut_out(&ring, &border, *id, selection);
        }
        match id {
            Some(id) => self.reshape(*id, &ring, &holes),
            None => self.draw_new(&ring, &border, &holes, material.as_deref(), name.as_deref()),
        }
    }

    fn draw_new(
        &mut self,
        ring: &Ring,
        border: &[Vec2],
        holes: &[Ring],
        material: Option<&str>,
        name: Option<&str>,
    ) -> Result<Value, String> {
        let matter = match material {
            Some(text) => Matter::from_json(json!(text)).map_err(|e| format!("material: {e}"))?,
            None => Matter::Plain,
        };
        let (kind, center) = simple(ring)
            .filter(|_| holes.is_empty())
            .unwrap_or_else(|| {
                let center = moments(border).center;
                let own = |ring: &Ring| ring.iter().map(|k| k.map(|p| p - center)).collect();
                let kind = Kind::Polygon {
                    outlines: vec![own(ring)],
                    holes: holes.iter().map(own).collect(),
                };
                (kind, center)
            });
        let shape = match kind {
            Kind::Rectangle { .. } => "Box",
            Kind::Circle { .. } => "Ball",
            _ => "Shape",
        };
        let label = CHOICES
            .iter()
            .find(|c| Some(c[0]) == material && matter != Matter::Plain)
            .map_or(shape.to_owned(), |c| {
                format!("{} {}", c[1], shape.to_lowercase())
            });
        let name = name
            .map(str::trim)
            .filter(|n| !n.is_empty() && n.len() <= 200);
        let first = self.document.nodes.len();
        let mut node = Node::new(
            self.document.next_id(),
            self.document.free_name(name.unwrap_or(&label)),
            kind,
        );
        node.transform.position = center.into();
        node.material.color = color(PALETTE[first % PALETTE.len()]);
        if matter != Matter::Plain {
            matter.give(&mut node);
        }
        shape::check(&node).map_err(|e| format!("draw: {e}"))?;
        let id = node.id;
        self.document.nodes.push(Arc::new(node));
        self.join_running(first, 1)?;
        Ok(json!({ "ids": [id] }))
    }

    /// Gives a body another outline. The simulation goes on with it.
    fn reshape(&mut self, id: u32, ring: &Ring, holes: &[Ring]) -> Result<Value, String> {
        let node = self.document.get(id)?;
        if !node.kind.is_solid() {
            return Err(format!("draw: {} has no outline", node.name));
        }
        self.keep_pieces();
        let own = |ring: &Ring| ring.iter().map(|k| k.map(|p| self.local(id, p))).collect();
        let kind = Kind::Polygon {
            outlines: vec![own(ring)],
            holes: holes.iter().map(own).collect(),
        };
        let mut node = Node::clone(&**self.document.get(id)?);
        node.kind = kind;
        shape::check(&node).map_err(|e| format!("draw: {e}"))?;
        let node = Arc::new(node);
        *self.document.get_mut(id)? = Node::clone(&node);
        let round = self.document.render.round;
        let done = self.sim.get_mut().is_some_and(|s| s.reshape(&node, round));
        if !done {
            self.restart();
        }
        Ok(json!({ "ids": [id] }))
    }

    /// The outline goes out of one body, else out of the selected ones that it touches, else out of
    /// all others.
    fn cut_out(
        &mut self,
        ring: &Ring,
        border: &[Vec2],
        id: Option<u32>,
        selection: &[u32],
    ) -> Result<Value, String> {
        if let Some(id) = id {
            self.document.get(id)?;
        }
        self.sim();
        let sim = self.sim.get_mut().ok_or("no simulation")?;
        let doc = &mut self.document;
        let (count, pieces) = match id {
            Some(id) => cut_out(doc, sim, ring, border, Some(&[id]))?,
            None => match cut_out(doc, sim, ring, border, Some(selection))? {
                (0, _) => cut_out(doc, sim, ring, border, None)?,
                done => done,
            },
        };
        let mut out = json!({ "cut": count, "pieces": pieces.len() });
        if count == 0 {
            out["message"] = json!("The outline touches no body");
        }
        if !pieces.is_empty() {
            out["ids"] = json!(pieces);
        }
        Ok(out)
    }
}

/// The rectangle or the circle that somebody drew, with its center. They keep handy numbers, and a
/// circle rolls better than a polygon.
fn simple(ring: &Ring) -> Option<(Kind, Vec2)> {
    let [a, b, c, d] = ring[..] else {
        return None;
    };
    let around = Bounds::of([a.at, b.at, c.at, d.at]);
    let (center, size) = (around.min.lerp(around.max, 0.5), around.max - around.min);
    let near = 1e-3 * size.x.max(size.y);
    let same = |p: f32, q: f32| (p - q).abs() < near;
    if [a, b, c, d].iter().any(Knot::is_round) {
        let radius = 0.25 * (size.x + size.y);
        let round = ellipse(
            center,
            Vec2 {
                x: radius,
                y: radius,
            },
        );
        let fits = |k: &Knot| {
            let all = |p: Vec2, q: Vec2| (p - q).length() < 3.0 * near;
            round.iter().any(|r| {
                all(r.at, k.at)
                    && (all(r.ahead, k.ahead) && all(r.behind, k.behind)
                        || all(r.ahead, k.behind) && all(r.behind, k.ahead))
            })
        };
        return ring
            .iter()
            .all(fits)
            .then_some((Kind::Circle { radius }, center));
    }
    let sides = [(a, b), (b, c), (c, d), (d, a)].map(|(p, q)| {
        let (across, up) = (same(p.at.y, q.at.y), same(p.at.x, q.at.x));
        (across != up).then_some(across)
    });
    let upright =
        matches!(sides, [Some(p), Some(q), Some(r), Some(s)] if p != q && p == r && q == s);
    let size: [f32; 2] = size.into();
    upright.then_some((Kind::Rectangle { size }, center))
}
