//! Outlines of the objects of the 2D space, and the nets of soft ones.

use super::document::{Joint, Kind, Net, Node, Pinned};
use crate::outline::{Knot, Ring, corners};
use algorithms::shapes::delaunay::Triangulation;
use physics::flat::{BodyDef, Bounds, Shape, SoftDef, Vec2, World, moments, sin_cos, vec2};
use std::f32::consts::{PI, TAU};

const MOST_CORNERS: usize = 4000;
const MOST_NODES: f32 = 4000.0;

fn arc(center: Vec2, radius: f32, from: f32, to: f32, count: usize) -> impl Iterator<Item = Vec2> {
    (0..=count).map(move |i| {
        let (sin, cos) = sin_cos(from + (to - from) * i as f32 / count.max(1) as f32);
        center + vec2(cos, sin) * radius
    })
}

fn ring(count: u32, radius: impl Fn(u32) -> f32) -> Vec<Vec2> {
    let at = |i: u32| {
        let (sin, cos) = sin_cos(0.5 * PI + TAU * i as f32 / count as f32);
        vec2(cos, sin) * radius(i)
    };
    (0..count).map(at).collect()
}

fn star(tips: u32, radius: f32, inner: f32) -> Vec<Vec2> {
    ring(
        2 * tips,
        |i| if i % 2 == 0 { radius } else { radius * inner },
    )
}

/// Rests on a side, not on a corner.
fn regular(sides: u32, radius: f32) -> Vec<Vec2> {
    let start = -0.5 * PI + PI / sides as f32;
    arc(Vec2::ZERO, radius, start, start + TAU, sides as usize)
        .take(sides as usize)
        .collect()
}

fn ramp([w, h]: [f32; 2]) -> Vec<Vec2> {
    vec![
        vec2(-0.5 * w, -0.5 * h),
        vec2(0.5 * w, -0.5 * h),
        vec2(-0.5 * w, 0.5 * h),
    ]
}

fn gear(teeth: u32, radius: f32, depth: f32) -> Vec<Vec2> {
    let step = TAU / teeth as f32;
    let corner = |i: u32| {
        let share = [-0.30, -0.15, 0.15, 0.30][i as usize % 4];
        let r = if matches!(i % 4, 1 | 2) {
            radius
        } else {
            radius - depth
        };
        let (sin, cos) = sin_cos(step * ((i / 4) as f32 + share));
        vec2(cos, sin) * r
    };
    (0..4 * teeth).map(corner).collect()
}

fn bowl(radius: f32, thickness: f32, angle: f32) -> Vec<Vec2> {
    let half = 0.5 * angle.to_radians();
    let count = ((angle / 9.0).ceil() as usize).max(2);
    let (from, to) = (-0.5 * PI - half, -0.5 * PI + half);
    let outer = arc(Vec2::ZERO, radius, from, to, count);
    outer
        .chain(arc(Vec2::ZERO, radius - thickness, to, from, count))
        .collect()
}

fn cross(radius: f32, thickness: f32) -> Vec<Vec2> {
    let t = 0.5 * thickness;
    let arm = [vec2(radius, -t), vec2(radius, t), vec2(t, t)];
    (0..4)
        .flat_map(|k| {
            arm.map(|p| match k {
                0 => p,
                1 => vec2(-p.y, p.x),
                2 => vec2(-p.x, -p.y),
                _ => vec2(p.y, -p.x),
            })
        })
        .collect()
}

/// Height of the hills from 0 to 1, flat at both ends.
fn hills([w, h]: [f32; 2], waves: f32, seed: u32) -> Vec<Vec2> {
    let count = ((w / 0.4) as usize).clamp(8, 200);
    let flat = (0.12 * w).min(5.0);
    let phase = |k: u32| (seed.wrapping_mul(2_654_435_761).rotate_left(7 * k) % 628) as f32 * 0.01;
    let height = |t: f32| {
        let wave = |k: u32, f: f32| sin_cos(TAU * waves * f * t + phase(k)).0;
        let sum = 0.5 + 0.28 * wave(0, 1.0) + 0.14 * wave(1, 2.3) + 0.06 * wave(2, 4.1);
        let edge = ((t.min(1.0 - t) * w - flat) / flat).clamp(0.0, 1.0);
        sum.clamp(0.0, 1.0) * edge * edge * (3.0 - 2.0 * edge)
    };
    let top = (0..=count).rev().map(|i| {
        let t = i as f32 / count as f32;
        vec2(w * (t - 0.5), h * height(t))
    });
    [vec2(-0.5 * w, -1.0), vec2(0.5 * w, -1.0)]
        .into_iter()
        .chain(top)
        .collect()
}

/// Shapes in the frame of the body, with its scale.
pub fn shapes(node: &Node) -> Vec<Shape> {
    let own = match &node.kind {
        Kind::Ground { size } | Kind::Rectangle { size } => {
            vec![Shape::rectangle(Vec2::from(*size) * 0.5)]
        }
        Kind::Hills { size, waves, seed } => vec![polygon(hills(*size, *waves, *seed))],
        Kind::Circle { radius } => vec![Shape::Circle {
            center: Vec2::ZERO,
            radius: *radius,
        }],
        Kind::Capsule { radius, length } => {
            let end = vec2(0.5 * length, 0.0);
            vec![Shape::Capsule {
                a: -end,
                b: end,
                radius: *radius,
            }]
        }
        Kind::Regular { sides, radius } => vec![polygon(regular(*sides, *radius))],
        Kind::Star {
            tips,
            radius,
            inner,
        } => vec![polygon(star(*tips, *radius, *inner))],
        Kind::Gear {
            teeth,
            radius,
            depth,
        } => vec![polygon(gear(*teeth, *radius, *depth))],
        Kind::Ramp { size } => vec![polygon(ramp(*size))],
        Kind::Bowl {
            radius,
            thickness,
            angle,
        } => vec![polygon(bowl(*radius, *thickness, *angle))],
        Kind::Cross { radius, thickness } => vec![polygon(cross(*radius, *thickness))],
        Kind::Polygon { outlines, holes } => {
            let mut all: Vec<Vec<Vec<Vec2>>> = outlines.iter().map(|o| vec![corners(o)]).collect();
            for hole in holes.iter().map(|hole| corners(hole)) {
                let around = |rings: &&mut Vec<Vec<Vec2>>| {
                    let outline = polygon(rings[0].clone());
                    hole.first().is_some_and(|&p| outline.distance(p) < 0.0)
                };
                // Without an outline around it, the first one gets it, and `check` tells about it.
                let at = all.iter_mut().position(|rings| around(&rings)).unwrap_or(0);
                if let Some(rings) = all.get_mut(at) {
                    rings.push(hole);
                }
            }
            all.into_iter().map(region).collect()
        }
        Kind::Group
        | Kind::Jelly { .. }
        | Kind::Strip { .. }
        | Kind::Water { .. }
        | Kind::Joint(_) => Vec::new(),
    };
    let [x, y] = node.transform.scale;
    if x == 1.0 && y == 1.0 {
        return own;
    }
    own.into_iter()
        .map(|shape| match shape {
            Shape::Circle { center, radius } if x == y => Shape::Circle {
                center: center * x,
                radius: radius * x,
            },
            Shape::Capsule { a, b, radius } if x == y => Shape::Capsule {
                a: a * x,
                b: b * x,
                radius: radius * x,
            },
            other => {
                let mut rings = other.rings();
                for p in rings.iter_mut().flatten() {
                    *p = vec2(p.x * x, p.y * y);
                }
                region(rings)
            }
        })
        .collect()
}

/// A shape from its outline and its holes, with the material on the left of all of them.
fn region(mut rings: Vec<Vec<Vec2>>) -> Shape {
    for (k, ring) in rings.iter_mut().enumerate() {
        if (moments(ring).area < 0.0) != (k > 0) {
            ring.reverse();
        }
    }
    let points = rings.remove(0);
    if rings.is_empty() {
        polygon(points)
    } else {
        Shape::Region {
            points,
            holes: rings,
        }
    }
}

/// Points that people can move, in the frame of the object: the outline and its holes.
pub fn knots(kind: &Kind) -> Vec<Ring> {
    let plain = |points: Vec<Vec2>| vec![points.into_iter().map(Knot::from).collect()];
    match kind {
        Kind::Rectangle { size } => plain(Shape::rectangle(Vec2::from(*size) * 0.5).outline()),
        Kind::Circle { radius } => {
            vec![crate::outline::ellipse(Vec2::ZERO, vec2(*radius, *radius))]
        }
        Kind::Regular { sides, radius } => plain(regular(*sides, *radius)),
        Kind::Star {
            tips,
            radius,
            inner,
        } => plain(star(*tips, *radius, *inner)),
        Kind::Ramp { size } => plain(ramp(*size)),
        Kind::Cross { radius, thickness } => plain(cross(*radius, *thickness)),
        Kind::Polygon { outlines, holes } if outlines.len() == 1 => {
            outlines.iter().chain(holes).cloned().collect()
        }
        _ => Vec::new(),
    }
}

fn polygon(points: Vec<Vec2>) -> Shape {
    Shape::Polygon { points }
}

/// Box around the outline in the frame of the body, with its scale.
pub fn extent(node: &Node) -> Bounds {
    if let Ok(def) = soft_at_rest(node) {
        let nodes = Bounds::of(def.points.iter().copied());
        return nodes.grow(def.radius);
    }
    if let Kind::Water { size } = node.kind {
        let half = node.transform.scaled(Vec2::from(size) * 0.5);
        return Bounds {
            min: -half,
            max: half,
        };
    }
    Bounds::of(shapes(node).iter().flat_map(Shape::outline))
}

/// The soft body in its own frame, with its scale.
fn soft_at_rest(node: &Node) -> Result<SoftDef, String> {
    if !node.is_soft() {
        return Err("it is not soft".into());
    }
    let soft = &node.soft;
    let scale = |p: Vec2| node.transform.scaled(p);
    let mut def = match &node.kind {
        Kind::Strip { length, thickness } => {
            let end = scale(vec2(0.5 * length, 0.0));
            SoftDef::strip(-end, end, *thickness)
        }
        Kind::Jelly { net } => SoftDef {
            points: net.points.iter().map(|&p| scale(p.into())).collect(),
            triangles: net.triangles.clone(),
            links: net.links.clone(),
            bends: net.bends.clone(),
            pinned: net.pinned.clone(),
            radius: net.radius,
            ..SoftDef::default()
        },
        _ => {
            let shapes = shapes(node);
            let box_ = Bounds::of(shapes.iter().flat_map(Shape::outline));
            let size = box_.max - box_.min;
            if size.x * size.y > MOST_NODES * soft.spacing * soft.spacing {
                return Err(format!(
                    "soft.spacing: {} makes more than {MOST_NODES} nodes",
                    soft.spacing
                ));
            }
            match (&node.kind, shapes.as_slice()) {
                (Kind::Rectangle { .. }, _) => {
                    SoftDef::block(Vec2::ZERO, size * 0.5, 0.0, soft.spacing)
                }
                (_, [Shape::Circle { center, radius }]) => {
                    SoftDef::disc(*center, *radius, soft.spacing)
                }
                _ => fill(&shapes, soft.spacing)?,
            }
        }
    };
    let area: f32 = def
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| def.points.get(i).copied().unwrap_or_default());
            0.5 * (b - a).cross(c - a)
        })
        .chain(def.links.iter().map(|l| {
            let [a, b] = l.map(|i| def.points.get(i).copied().unwrap_or_default());
            (b - a).length() * 2.0 * def.radius
        }))
        .sum();
    def.mass = node.physics.density * area;
    def.stiffness = soft.stiffness;
    def.area_stiffness = soft.area;
    def.bending = soft.bending;
    def.damping = soft.damping;
    def.friction = node.physics.friction;
    let around = Bounds::of(def.points.iter().copied());
    let near = 0.3 * def.radius;
    let pinned = |p: Vec2| match soft.pinned {
        Pinned::None => false,
        Pinned::Left => p.x < around.min.x + near,
        Pinned::Right => p.x > around.max.x - near,
        Pinned::Ends => p.x < around.min.x + near || p.x > around.max.x - near,
        Pinned::Top => p.y > around.max.y - near,
        Pinned::Bottom => p.y < around.min.y + near,
    };
    if !matches!(node.kind, Kind::Jelly { .. }) {
        def.pinned = (0..def.points.len())
            .filter(|&i| pinned(def.points[i]))
            .collect();
    }
    Ok(def)
}

/// The soft body in the world at the start.
pub fn soft(node: &Node) -> Result<SoftDef, String> {
    let mut def = soft_at_rest(node)?;
    let place = node.transform.place();
    for p in &mut def.points {
        *p = place.apply(*p);
    }
    Ok(def)
}

/// Nodes and triangles in any outline: a row along the border, and a grid inside.
fn fill(shapes: &[Shape], spacing: f32) -> Result<SoftDef, String> {
    let depth = |p: Vec2| {
        shapes
            .iter()
            .map(|s| -s.distance(p))
            .fold(f32::NEG_INFINITY, f32::max)
    };
    // A thin shape gets smaller triangles, so that two rows of nodes fit into it.
    const SAMPLES: usize = 48;
    let around = Bounds::of(shapes.iter().flat_map(Shape::outline));
    let size = around.max - around.min;
    let sample = |i: usize| (i as f32 + 0.5) / SAMPLES as f32;
    let deepest = (0..SAMPLES * SAMPLES)
        .map(|i| {
            depth(around.min + vec2(sample(i % SAMPLES) * size.x, sample(i / SAMPLES) * size.y))
        })
        .fold(0.0, f32::max);
    let spacing = spacing.min(0.9 * deepest).max(0.02 * size.length());
    let radius = 0.5 * spacing;
    let mut points: Vec<Vec2> = Vec::new();
    let put = |points: &mut Vec<Vec2>, p: Vec2, inside: f32, apart: f32| {
        if depth(p) > inside * radius && points.iter().all(|q| (*q - p).length() > apart * spacing)
        {
            points.push(p);
        }
    };
    for outline in shapes.iter().flat_map(Shape::rings) {
        let n = outline.len();
        for i in 0..n {
            let [a, b, c] = [outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]];
            let (into, out) = ((b - a).unit().left(), (c - b).unit().left());
            let way = into + out;
            put(
                &mut points,
                b + way * (radius / (1.0 + into.dot(out)).max(0.3)),
                0.9,
                0.6,
            );
        }
        for i in 0..n {
            let (b, c) = (outline[i], outline[(i + 1) % n]);
            let count = ((c - b).length() / spacing).ceil().max(1.0) as usize;
            for k in 0..=count {
                let on = b.lerp(c, k as f32 / count as f32);
                put(&mut points, on + (c - b).unit().left() * radius, 0.9, 0.7);
            }
        }
    }
    let around = Bounds::of(points.iter().copied());
    let row = spacing * 0.866;
    let rows = ((around.max.y - around.min.y) / row).max(0.0) as usize;
    let columns = ((around.max.x - around.min.x) / spacing).max(0.0) as usize;
    for y in 0..=rows {
        for x in 0..=columns {
            let shift = if y % 2 == 0 { 0.0 } else { 0.5 };
            let p = around.min + vec2((x as f32 + shift) * spacing, y as f32 * row);
            put(&mut points, p, 1.2, 0.75);
        }
    }

    let wide: Vec<[f64; 2]> = points.iter().map(|p| [p.x.into(), p.y.into()]).collect();
    let net = Triangulation::new(&wide).map_err(|_| "the shape is too large to be soft")?;
    let keep = |t: &[usize; 3]| {
        let [a, b, c] = t.map(|i| points[i]);
        [(a, b), (b, c), (c, a)].iter().all(|&(a, b)| {
            [0.25, 0.5, 0.75]
                .iter()
                .all(|&k| depth(a.lerp(b, k)) > 0.2 * radius)
        }) && (b - a).cross(c - a) > 0.02 * spacing * spacing
    };
    let triangles: Vec<[usize; 3]> = net.triangles().filter(keep).collect();
    let mut number = vec![usize::MAX; points.len()];
    let mut used = Vec::new();
    for &i in triangles.iter().flatten() {
        if number[i] == usize::MAX {
            number[i] = used.len();
            used.push(points[i]);
        }
    }
    if used.is_empty() {
        return Err(format!(
            "soft.spacing: {spacing} is too large for this shape"
        ));
    }
    Ok(SoftDef {
        points: used,
        triangles: triangles.iter().map(|t| t.map(|i| number[i])).collect(),
        radius,
        ..SoftDef::default()
    })
}

/// Reads a cut soft body back into its own frame around its middle, which is returned too.
pub fn net_of(points: &[Vec2], body: &physics::flat::SoftBody, pinned: Vec<usize>) -> (Net, Vec2) {
    let middle = points.iter().fold(Vec2::ZERO, |sum, &p| sum + p) * (1.0 / points.len() as f32);
    let net = Net {
        points: points.iter().map(|&p| (p - middle).into()).collect(),
        triangles: body.triangles.clone(),
        links: body.links.clone(),
        bends: body.bends.clone(),
        pinned,
        radius: body.radius,
    };
    (net, middle)
}

/// Finds numbers that would break the solver.
pub fn check(node: &Node) -> Result<(), String> {
    let size = node.transform.scale;
    if !size.iter().all(|s| s.is_finite() && *s >= 0.001) {
        return Err("transform.scale: it must be positive".into());
    }
    if let Kind::Polygon { outlines, holes } = &node.kind {
        let rings = || outlines.iter().chain(holes);
        // The curves only make sense if there are not too many of them.
        if rings().map(Vec::len).sum::<usize>() > MOST_CORNERS
            || rings().map(|ring| corners(ring).len()).sum::<usize>() > MOST_CORNERS
        {
            return Err(format!("shape.outlines: more than {MOST_CORNERS} corners"));
        }
    }
    let count = match node.kind {
        Kind::Regular { sides, .. } => sides,
        Kind::Star { tips, .. } => tips,
        Kind::Gear { teeth, .. } => teeth,
        _ => 3,
    };
    if !(2..=200).contains(&count) {
        return Err(format!("shape: {count} corners are not between 2 and 200"));
    }
    if let Kind::Joint(joint) = &node.kind {
        return check_joint(joint);
    }
    let failed = |e: physics::flat::FlatError| e.to_string();
    if node.is_soft() {
        let mut world = World::default();
        return world
            .add_soft(&soft(node)?, Vec2::ZERO)
            .map(|_| ())
            .map_err(failed);
    }
    if node.kind.is_solid() {
        let def = BodyDef {
            position: node.transform.position.into(),
            shapes: shapes(node),
            density: node.physics.density,
            ..BodyDef::default()
        };
        return World::default().add(def).map(|_| ()).map_err(failed);
    }
    let positive = |size: [f32; 2]| size.iter().all(|s| s.is_finite() && *s > 0.0);
    match node.kind {
        Kind::Water { size } if !positive(size) => Err("shape.size: it must be positive".into()),
        _ => Ok(()),
    }
}

fn check_joint(joint: &Joint) -> Result<(), String> {
    let points = joint.ends().into_iter().flat_map(|end| end.at);
    let numbers = [
        joint.length,
        joint.hertz,
        joint.damping,
        joint.speed,
        joint.torque,
        joint.breaks,
    ];
    if !points
        .chain(numbers)
        .chain([joint.low, joint.high])
        .all(f32::is_finite)
    {
        return Err("a number is not finite".into());
    }
    if joint.link.has_parts() && !(1..=200).contains(&joint.parts) {
        return Err(format!(
            "joint.parts: {} is not between 1 and 200",
            joint.parts
        ));
    }
    if joint.link.has_parts() && !(joint.thickness > 0.0 && joint.thickness.is_finite()) {
        return Err(format!(
            "joint.thickness: {} is not positive",
            joint.thickness
        ));
    }
    Ok(())
}

/// Points of a rope of the given length between two points, hanging down like a parabola.
pub fn sag(a: Vec2, b: Vec2, length: f32, count: usize) -> Vec<Vec2> {
    let straight = (b - a).length();
    let fine = |drop: f32| -> Vec<Vec2> {
        let at = |i: usize| {
            let t = i as f32 / (16 * count) as f32;
            a.lerp(b, t) - vec2(0.0, 4.0 * drop * t * (1.0 - t))
        };
        (0..=16 * count).map(at).collect()
    };
    let long = |line: &[Vec2]| line.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f32>();
    let (mut low, mut high) = (0.0, length);
    if length > straight * 1.0005 {
        for _ in 0..30 {
            let middle = 0.5 * (low + high);
            if long(&fine(middle)) < length {
                low = middle
            } else {
                high = middle
            }
        }
    }
    // Parts of the same length, unlike steps of the same width.
    let fine = fine(low);
    let step = long(&fine) / count as f32;
    let mut out = vec![a];
    let mut way = 0.0;
    for w in fine.windows(2) {
        let size = (w[1] - w[0]).length();
        while out.len() < count && way + size >= step * out.len() as f32 {
            out.push(w[0].lerp(w[1], (step * out.len() as f32 - way) / size.max(1e-9)));
        }
        way += size;
    }
    out.push(b);
    out
}

/// Rounds the corners that stick out. Only for drawing.
pub fn rounded(points: &[Vec2], radius: f32) -> Vec<Vec2> {
    let n = points.len();
    let mut out = Vec::with_capacity(3 * n);
    for i in 0..n {
        let [a, b, c] = [points[(i + n - 1) % n], points[i], points[(i + 1) % n]];
        let (into, away) = (b - a, c - b);
        let turn = into.unit().cross(away.unit());
        let shortest = into.length().min(away.length());
        if radius <= 0.0 || turn < 0.35 {
            out.push(b);
            continue;
        }
        let back = radius.min(0.32 * shortest);
        let (from, to) = (b - into.unit() * back, b + away.unit() * back);
        let count = if turn > 0.8 { 4 } else { 2 };
        out.extend((0..=count).map(|k| {
            let t = k as f32 / count as f32;
            from.lerp(b, t).lerp(b.lerp(to, t), t)
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use physics::flat::{convex_parts, moments, outline};

    #[test]
    fn all_outlines_are_simple_and_stay_simple_when_rounded() {
        let kinds = [
            Kind::Hills {
                size: [30.0, 3.0],
                waves: 3.0,
                seed: 4,
            },
            Kind::Regular {
                sides: 3,
                radius: 0.5,
            },
            Kind::Star {
                tips: 5,
                radius: 0.6,
                inner: 0.45,
            },
            Kind::Gear {
                teeth: 12,
                radius: 1.0,
                depth: 0.2,
            },
            Kind::Ramp { size: [3.0, 1.0] },
            Kind::Bowl {
                radius: 1.0,
                thickness: 0.15,
                angle: 200.0,
            },
            Kind::Cross {
                radius: 1.0,
                thickness: 0.2,
            },
        ];
        for kind in kinds {
            let mut node = Node::new(1, "Shape", kind);
            check(&node).unwrap();
            for shape in shapes(&node) {
                let sharp = shape.outline();
                assert!(moments(&sharp).area > 0.0, "{:?}", node.kind);
                let round = outline(&rounded(&sharp, 0.07)).unwrap();
                assert!(!convex_parts(&round).is_empty());
            }
            node.physics.motion = super::super::document::Motion::Soft;
            node.soft.spacing = 0.12;
            let area: f32 = shapes(&node).iter().map(|s| s.moments().area).sum();
            if area < 8.0 {
                let def = soft(&node).unwrap();
                let filled = def.mass / node.physics.density;
                assert!(
                    filled > 0.2 * area && filled < area,
                    "{:?}: {filled} of {area}",
                    node.kind
                );
                // One piece without holes.
                let mut edges: Vec<_> = (def.triangles.iter())
                    .flat_map(|&[a, b, c]| [[a, b], [b, c], [c, a]])
                    .map(|[a, b]| [a.min(b), a.max(b)])
                    .collect();
                edges.sort_unstable();
                edges.dedup();
                assert_eq!(
                    def.points.len() + def.triangles.len(),
                    edges.len() + 1,
                    "{:?}",
                    node.kind
                );
            }
        }
    }
}
