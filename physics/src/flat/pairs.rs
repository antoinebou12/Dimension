//! Which bodies touch: sweep and prune, then contacts of the parts.

use super::body::Body;
use super::manifold::{Manifold, collide, gap};
use super::math::{Place, Vec2, vec2};
use super::solver::{Contact, ContactPoint};

#[derive(Clone, Copy, Debug)]
struct Entry {
    low: f32,
    high: f32,
    /// The other axis.
    side: [f32; 2],
    body: u32,
    part: u32,
}

/// A pair of parts in one number, so that sorting always gives the same order.
fn key(a: &Entry, b: &Entry) -> u64 {
    let id = |e: &Entry| (u64::from(e.body) << 12) | u64::from(e.part);
    let (a, b) = (id(a), id(b));
    (a.min(b) << 32) | a.max(b)
}

fn split(key: u64) -> [(usize, usize); 2] {
    [key >> 32, key & 0xffff_ffff].map(|id| ((id >> 12) as usize, (id & 0xfff) as usize))
}

/// Finds all pairs of parts whose boxes come near each other during a step.
fn sweep(
    bodies: &[Body],
    margin: f32,
    dt: f32,
    may_touch: impl Fn(usize, usize) -> bool,
) -> Vec<u64> {
    let present = || bodies.iter().enumerate().filter(|(_, b)| b.present);
    // Sorts along the axis on which the moving bodies are spread more.
    let (mut sum, mut squares, mut count) = (Vec2::ZERO, Vec2::ZERO, 0.0_f32);
    for (_, body) in present().filter(|(_, b)| b.is_dynamic()) {
        let p = body.position;
        sum += p;
        squares += vec2(p.x * p.x, p.y * p.y);
        count += 1.0;
    }
    let n = count.max(1.0);
    let spread = |sum: f32, squares: f32| squares / n - (sum / n) * (sum / n);
    let along_x = spread(sum.x, squares.x) >= spread(sum.y, squares.y);

    let mut entries = Vec::with_capacity(bodies.len());
    for (i, body) in present() {
        let place = body.center();
        let way = body.velocity * dt;
        let turn = body.spin.abs() * body.geometry.reach * dt;
        for (k, part) in body.geometry.parts.iter().enumerate() {
            let bounds = part
                .bounds(place)
                .grow(0.5 * margin + turn.min(body.geometry.reach));
            let low = bounds.min.min(bounds.min + way);
            let high = bounds.max.max(bounds.max + way);
            let (low, high, side) = if along_x {
                (low.x, high.x, [low.y, high.y])
            } else {
                (low.y, high.y, [low.x, high.x])
            };
            entries.push(Entry {
                low,
                high,
                side,
                body: i as u32,
                part: k as u32,
            });
        }
    }
    entries.sort_unstable_by(|a, b| {
        (a.low.total_cmp(&b.low)).then((a.body, a.part).cmp(&(b.body, b.part)))
    });
    let mut pairs = Vec::new();
    for (i, a) in entries.iter().enumerate() {
        for b in entries[i + 1..].iter().take_while(|b| b.low <= a.high) {
            if a.side[0] <= b.side[1]
                && b.side[0] <= a.side[1]
                && a.body != b.body
                && may_touch(a.body as usize, b.body as usize)
            {
                pairs.push(key(a, b));
            }
        }
    }
    pairs.sort_unstable();
    pairs
}

/// Places of two bodies at a time within the step, if nothing stops them.
fn later(a: &Body, b: &Body, t: f32) -> [Place; 2] {
    [a, b].map(|x| Place::new(x.position + x.velocity * t, x.angle + x.spin * t))
}

/// Contact of two fast parts at the time when they first meet (conservative advancement).
fn first_touch(
    [a, b]: [&Body; 2],
    [i, j]: [usize; 2],
    margin: f32,
    dt: f32,
    fastest: f32,
) -> Option<(f32, Manifold)> {
    let (p, q) = (&a.geometry.parts[i], &b.geometry.parts[j]);
    let mut t = 0.0;
    for _ in 0..32 {
        let [at_a, at_b] = later(a, b, t);
        let apart = gap(p, q, at_a.relative(at_b));
        if apart <= margin {
            let found = collide(p, at_a, q, at_b, margin);
            if found.count > 0 {
                return Some((t, found));
            }
        }
        t += (apart - 0.5 * margin).max(0.05 * fastest * dt) / fastest;
        if t >= dt {
            break;
        }
    }
    None
}

fn contact(key: u64, bodies: &[Body], margin: f32, dt: f32) -> Option<Contact> {
    let [(a, i), (b, j)] = split(key);
    let (x, y) = (&bodies[a], &bodies[b]);
    let (p, q) = (&x.geometry.parts[i], &y.geometry.parts[j]);
    let mut time = 0.0;
    let mut found = collide(p, x.center(), q, y.center(), margin);
    if found.count == 0 {
        let fastest = (x.velocity - y.velocity).length()
            + x.spin.abs() * x.geometry.reach
            + y.spin.abs() * y.geometry.reach;
        if fastest * dt <= margin {
            return None;
        }
        (time, found) = first_touch([x, y], [i, j], margin, dt, fastest)?;
    }
    let mut points = [ContactPoint::default(); 2];
    let places = later(x, y, time);
    let now = later(x, y, 0.0);
    let n = found.normal;
    for (point, touch) in points.iter_mut().zip(found.touches()) {
        let mut arms = [0, 1].map(|k| touch.point - places[k].position);
        let mut separation = touch.separation;
        if time > 0.0 {
            // Back to the start of the step.
            arms = [0, 1].map(|k| now[k].rotation.apply(places[k].rotation.undo(arms[k])));
            let ends = [0, 1].map(|k| now[k].position + arms[k]);
            separation += (ends[1] - ends[0]).dot(n);
        }
        *point = ContactPoint::new(arms[0], arms[1], separation, touch.feature);
    }
    Some(Contact {
        key,
        a,
        b,
        normal: n,
        friction: [n.right(), -n.right()]
            .map(|slide| (x.friction_along(-slide) * y.friction_along(slide)).sqrt()),
        restitution: x.restitution.max(y.restitution),
        rolling: (x.rolling * p.radius).max(y.rolling * q.radius),
        belt: -(x.belt + y.belt),
        points,
        count: found.count,
        active: x.is_active() || y.is_active(),
        ..Contact::default()
    })
}

/// Finds the contacts of a step. Those that go on keep their impulses, and those between sleeping
/// bodies stay as they are.
pub(super) fn contacts(
    bodies: &[Body],
    old: &[Contact],
    margin: f32,
    dt: f32,
    may_touch: impl Fn(usize, usize) -> bool,
) -> Vec<Contact> {
    let pairs = sweep(bodies, margin, dt, may_touch);
    let mut found = Vec::with_capacity(old.len() + 16);
    let mut at = 0;
    for key in pairs {
        while at < old.len() && old[at].key < key {
            at += 1;
        }
        let before = old.get(at).filter(|c| c.key == key);
        let [(a, _), (b, _)] = split(key);
        let still = !bodies[a].is_active() && !bodies[b].is_active();
        match before {
            Some(&before) if still => found.push(Contact {
                active: false,
                ..before
            }),
            _ => {
                if let Some(mut contact) = contact(key, bodies, margin, dt) {
                    if let Some(before) = before {
                        contact.continue_from(before);
                    }
                    found.push(contact);
                }
            }
        }
    }
    found
}
