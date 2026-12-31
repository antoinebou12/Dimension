//! Scenes in which it matters what things are made of, and the doll of the catalog.

use super::document::{Kind, Node, Pattern, Theme};
use super::kit::{Kit, circle, node, rectangle};
use super::matter::{Matter, chance};
use crate::outline::{Knot, Ring, corners};
use crate::space::CatalogItem;
use physics::flat::{Shape, Vec2, vec2};

pub const SCENES: &[CatalogItem] = &[
    CatalogItem::new(
        "materials",
        "Materials",
        "material",
        "The same steel ball falls on eight materials. Some break",
    ),
    CatalogItem::new(
        "castle-siege",
        "Castle siege",
        "force",
        "A weight throws a stone at a castle of stone, wood and glass",
    ),
    CatalogItem::new(
        "stairs",
        "Dolls on the stairs",
        "stairs",
        "Joints with limits and a little friction hold two dolls together",
    ),
    CatalogItem::new(
        "marbles",
        "Marble maze",
        "ball",
        "Rails, a paddle wheel and pins lead marbles into five boxes",
    ),
    CatalogItem::new(
        "hourglass",
        "Hourglass",
        "clock",
        "Grains run through the neck of a glass with a hole in it",
    ),
];

pub fn scene(id: &str, kit: &mut Kit) -> bool {
    match id {
        "materials" => materials(kit),
        "castle-siege" => catapult(kit),
        "stairs" => stairs(kit),
        "marbles" => marbles(kit),
        "hourglass" => hourglass(kit),
        _ => return false,
    }
    true
}

impl Node {
    pub fn made_of(mut self, matter: Matter) -> Self {
        matter.give(&mut self);
        self
    }

    fn unbreakable(self) -> Self {
        self.with(|n| n.physics.breaks = false)
    }

    fn rolling(self, rolling: f32) -> Self {
        self.with(|n| n.physics.rolling = rolling)
    }
}

fn floor(kit: &mut Kit, width: f32) {
    kit.floor(width, "#56607c");
}

fn materials(kit: &mut Kit) {
    use Matter::{Foam, Glass, Ice, Paper, Rubber, Steel, Stone, Wood};
    // The steel is a hundred times as heavy as the foam below it.
    kit.doc.world.substeps = 16;
    floor(kit, 26.0);
    let post = |x: f32, height: f32| {
        rectangle("Post", 0.18, height)
            .at(x, 0.5 * height)
            .fixed()
            .painted("#7585ad")
    };
    let all = [Steel, Stone, Wood, Rubber, Foam, Ice, Glass, Paper];
    for (k, matter) in all.into_iter().enumerate() {
        let x = 2.35 * (k as f32 - 3.5);
        for side in [-0.5, 0.5] {
            kit.put(post(x + side, 1.5));
        }
        if k > 0 {
            kit.put(post(x - 1.175, 0.7));
        }
        let name = super::matter::CHOICES[matter as usize][1];
        let plate = rectangle(name, 1.7, 0.26).at(x, 1.63).made_of(matter);
        kit.put(plate);
        let ball = circle("Steel ball", 0.18).at(x, 5.4).made_of(Steel);
        kit.put(ball.rolling(0.04));
    }
    for x in [-9.6, 9.6] {
        kit.put(post(x, 0.7));
    }
}

fn catapult(kit: &mut Kit) {
    kit.doc.render.theme = Theme::Dusk;
    kit.floor(46.0, "#4b3f63");
    // The arm, with a spoon at its long end.
    let (x, y) = (-11.0, 3.3);
    let tilt = -41.0_f32;
    let arm = Kind::polygon(&[
        [-4.74, -0.13],
        [1.35, -0.17],
        [1.35, 0.17],
        [-3.55, 0.13],
        [-3.62, 0.48],
        [-3.76, 0.48],
        [-3.8, 0.16],
        [-4.56, 0.16],
        [-4.6, 0.48],
        [-4.76, 0.48],
    ]);
    let group = kit.put(node("Catapult", Kind::Group).at(x, y));
    let leg = |lean: f32| {
        rectangle("Leg", 0.26, 3.7)
            .at(x + 0.9 * lean, 1.65)
            .turned(29.0 * lean)
            .made_of(Matter::Wood)
            .fixed()
            .under(group)
            .with(|n| n.physics.layer = 9)
    };
    kit.put(leg(-1.0));
    kit.put(leg(1.0));
    let arm = node("Arm", arm).at(x, y).turned(-tilt);
    let arm = arm.made_of(Matter::Wood).unbreakable().under(group);
    let arm = kit.put(arm.with(|n| n.physics.layer = 9));
    kit.hinge(None, arm, x, y, |j| {
        (j.limited, j.low, j.high) = (true, -98.0, 1.0);
    });
    let on_arm = |px: f32, py: f32| {
        let (sin, cos) = (-tilt).to_radians().sin_cos();
        (x + px * cos - py * sin, y + px * sin + py * cos)
    };
    let (wx, wy) = on_arm(1.15, 0.0);
    let weight = rectangle("Weight", 1.6, 1.5)
        .at(wx, wy - 0.9)
        .made_of(Matter::Steel)
        .under(group);
    let weight = kit.put(weight.with(|n| {
        n.physics.layer = 9;
        n.physics.spin_damping = 3.0;
    }));
    kit.hinge(Some(arm), weight, wx, wy, |_| {});
    let (sx, sy) = on_arm(-4.18, 0.55);
    let stone = circle("Stone", 0.38).at(sx, sy).made_of(Matter::Stone);
    kit.put(stone.unbreakable().rolling(0.06));

    // The castle.
    let brick = |name: &str, x: f32, y: f32, w: f32, h: f32| {
        rectangle(name, w, h)
            .at(x, y)
            .made_of(Matter::Stone)
            .with(|n| (n.physics.strength, n.physics.pieces) = (3.5, 7))
    };
    let (left, right) = (6.5, 11.3);
    for tower in [left, right] {
        for row in 0..6 {
            let y = 0.35 + 0.7 * row as f32;
            if row % 2 == 0 {
                kit.put(brick("Stone block", tower, y, 1.6, 0.7));
            } else {
                kit.put(brick("Stone block", tower - 0.4, y, 0.8, 0.7));
                kit.put(brick("Stone block", tower + 0.4, y, 0.8, 0.7));
            }
        }
        for k in [-0.6, 0.0, 0.6] {
            kit.put(brick("Battlement", tower + k, 4.4, 0.34, 0.4));
        }
    }
    let middle = 0.5 * (left + right);
    for x in [middle - 1.15, middle + 1.15] {
        kit.put(brick("Gate post", x, 0.75, 0.5, 1.5));
    }
    let beam = rectangle("Beam", 3.1, 0.3).at(middle, 1.65);
    kit.put(beam.made_of(Matter::Wood));
    for x in [middle - 0.95, middle, middle + 0.95] {
        let window = rectangle("Window", 0.8, 1.1).at(x, 2.35);
        kit.put(window.made_of(Matter::Glass));
    }
    let beam = rectangle("Beam", 3.1, 0.3).at(middle, 3.05);
    kit.put(beam.made_of(Matter::Wood));
    let roof = Kind::polygon(&[[-1.6, 0.0], [1.6, 0.0], [0.0, 1.1]]);
    kit.put(node("Roof", roof).at(middle, 3.2).made_of(Matter::Wood));
    kit.doc.start = Some([[-1.8, 4.2], [29.0, 10.5]]);
}

/// Seventeen centimeters shorter than two meters. It stands at a point and leans by an angle.
/// The parts of one layer pass through each other.
pub fn doll(kit: &mut Kit, x: f32, y: f32, lean: f32, layer: u32, shirt: &str) -> u32 {
    let (sin, cos) = (-lean).to_radians().sin_cos();
    let at = |px: f32, py: f32| (x + px * cos - py * sin, y + px * sin + py * cos);
    let group = kit.put(node("Doll", Kind::Group).at(at(0.0, 1.0).0, at(0.0, 1.0).1));
    let mut limb = |name: &str, py: f32, radius: f32, length: f32, text: &str| {
        let (px, py) = at(0.0, py);
        let part = node(name, Kind::Capsule { radius, length })
            .at(px, py)
            .turned(90.0 - lean)
            .painted(text)
            .density(950.0)
            .friction(0.5)
            .under(group);
        kit.put(part.with(|n| n.physics.layer = layer))
    };
    const SKIN: &str = "#f0bd94";
    let (dark, trousers) = ("#2c3350", "#3b4670");
    let back = [
        limb("Upper arm", 1.27, 0.065, 0.24, shirt),
        limb("Forearm", 0.98, 0.055, 0.22, SKIN),
        limb("Thigh", 0.65, 0.09, 0.3, dark),
        limb("Shin", 0.27, 0.075, 0.28, dark),
    ];
    let chest = limb("Chest", 1.15, 0.17, 0.4, shirt);
    let front = [
        limb("Upper arm", 1.27, 0.065, 0.24, shirt),
        limb("Forearm", 0.98, 0.055, 0.22, SKIN),
        limb("Thigh", 0.65, 0.09, 0.3, trousers),
        limb("Shin", 0.27, 0.075, 0.28, trousers),
    ];
    let (hx, hy) = at(0.0, 1.7);
    let head = circle("Head", 0.19)
        .at(hx, hy)
        .turned(-lean)
        .painted(SKIN)
        .pattern(Pattern::Face)
        .density(950.0)
        .under(group);
    let head = kit.put(head.with(|n| n.physics.layer = layer));
    let mut join = |a: u32, b: u32, py: f32, low: f32, high: f32, torque: f32| {
        let (px, py) = at(0.0, py);
        let id = kit.hinge(Some(a), b, px, py, |j| {
            (j.limited, j.low, j.high) = (true, low, high);
            // A motor that wants to stand still is friction.
            (j.motor, j.speed, j.torque) = (true, 0.0, torque);
        });
        kit.change(id, |n| {
            n.parent = Some(group);
            n.visible = false;
        });
    };
    join(chest, head, 1.5, -35.0, 35.0, 12.0);
    for [upper, fore, thigh, shin] in [back, front] {
        join(chest, upper, 1.4, -160.0, 60.0, 5.0);
        join(upper, fore, 1.12, -5.0, 140.0, 3.0);
        join(chest, thigh, 0.83, -25.0, 110.0, 14.0);
        join(thigh, shin, 0.46, -135.0, 5.0, 8.0);
    }
    group
}

fn stairs(kit: &mut Kit) {
    kit.doc.render.theme = Theme::Mint;
    floor(kit, 30.0);
    const STEPS: usize = 14;
    let (rise, run) = (0.3, 0.36);
    let top = STEPS as f32 * rise;
    let left = -9.5;
    let edge = -6.4;
    let mut outline = vec![[left, 0.0]];
    outline.push([edge + run * (STEPS - 1) as f32, 0.0]);
    for k in (0..STEPS).rev() {
        let x = edge + run * k as f32;
        let y = top - rise * k as f32;
        outline.push([x, y - rise]);
        outline.push([x, y]);
    }
    outline.push([left, top]);
    outline.remove(1);
    let stair = node("Stairs", Kind::polygon(&outline))
        .made_of(Matter::Stone)
        .unbreakable()
        .fixed();
    kit.put(stair.friction(0.3));
    doll(kit, edge - 0.32, top, 17.0, 21, "#ff7a59");
    doll(kit, edge - 1.75, top, 28.0, 22, "#5b8def");
    let push = |n: &mut Node| {
        if n.physics.layer == 22 {
            n.physics.velocity = [4.2, 0.8];
        }
        if n.physics.layer == 21 {
            n.physics.velocity = [3.0, 0.3];
        }
    };
    let ids: Vec<u32> = kit.doc.nodes.iter().map(|n| n.id).collect();
    for id in ids {
        kit.change(id, push);
    }
    for (row, count) in [(0, 3), (1, 2), (2, 1)] {
        for k in 0..count {
            let x = 0.4 + 0.72 * (k as f32 - 0.5 * (count - 1) as f32);
            let box_ = rectangle("Carton", 0.7, 0.7).at(x, 0.35 + 0.7 * row as f32);
            kit.put(
                box_.pattern(Pattern::Crate)
                    .painted("#d9a05f")
                    .density(45.0),
            );
        }
    }
    let wall = rectangle("Wall", 0.5, 2.2).at(6.2, 1.1).fixed();
    kit.put(wall.pattern(Pattern::Brick).painted("#b3664f"));
    kit.doc.start = Some([[-1.6, 3.1], [16.0, 7.6]]);
}

fn marbles(kit: &mut Kit) {
    floor(kit, 22.0);
    let ring = |x: f32, low: f32, high: f32| -> Ring {
        crate::outline::rectangle(vec2(-x, low), vec2(x, high))
    };
    let frame = Kind::Polygon {
        outlines: vec![ring(4.3, -4.5, 4.5)],
        holes: vec![ring(4.0, -4.2, 4.2)],
    };
    let frame = node("Frame", frame).at(0.0, 4.5).made_of(Matter::Wood);
    kit.put(frame.unbreakable().fixed());
    let rail = |from: [f32; 2], to: [f32; 2]| {
        let (a, b) = (Vec2::from(from), Vec2::from(to));
        let way = b - a;
        let middle = a.lerp(b, 0.5);
        rectangle("Rail", way.length(), 0.14)
            .at(middle.x, middle.y)
            .turned(way.y.atan2(way.x).to_degrees())
            .made_of(Matter::Steel)
            .fixed()
    };
    kit.put(rail([-4.0, 7.35], [2.1, 6.65]));
    kit.put(rail([4.0, 4.98], [-2.55, 4.25]));
    kit.put(rail([-2.75, 3.3], [-0.6, 3.1]));
    let bend: Ring = vec![
        [-4.05, 3.24].into(),
        [-2.7, 3.24].into(),
        Knot {
            at: vec2(-2.7, 3.36),
            ahead: vec2(-0.75, 0.05),
            behind: Vec2::ZERO,
        },
        Knot {
            at: vec2(-4.05, 4.6),
            ahead: Vec2::ZERO,
            behind: vec2(0.05, -0.75),
        },
    ];
    let bend = Kind::Polygon {
        outlines: vec![bend],
        holes: Vec::new(),
    };
    kit.put(node("Bend", bend).made_of(Matter::Steel).fixed());
    let cross = Kind::Cross {
        radius: 0.58,
        thickness: 0.1,
    };
    let wheel = node("Paddle wheel", cross).at(2.95, 6.1);
    let wheel = kit.put(wheel.made_of(Matter::Wood).unbreakable());
    kit.hinge(None, wheel, 2.95, 6.1, |j| {
        (j.motor, j.speed, j.torque) = (true, 0.0, 120.0);
    });
    for row in 0..4 {
        for k in 0..8 {
            let x = -3.5 + 1.0 * k as f32 + if row % 2 == 0 { 0.0 } else { 0.5 };
            let y = 2.75 - 0.42 * row as f32;
            if x < 3.9 && (row > 0 || x > -0.4) {
                kit.put(circle("Pin", 0.07).at(x, y).made_of(Matter::Steel).fixed());
            }
        }
    }
    for k in 1..5 {
        let x = -4.0 + 1.6 * k as f32;
        let wall = rectangle("Divider", 0.1, 0.85).at(x, 0.72);
        kit.put(wall.made_of(Matter::Steel).fixed());
    }
    let mix = [Matter::Glass, Matter::Steel, Matter::Rubber, Matter::Wood];
    let paints = ["#4cc3e6", "#c3cde4", "#ff5d5d", "#d9a05f"];
    for k in 0..24 {
        let (column, row) = (k % 6, k / 6);
        let marble = circle("Marble", 0.15)
            .at(
                -3.75 + 0.33 * column as f32 + 0.03 * (row % 2) as f32,
                7.6 + 0.32 * row as f32,
            )
            .made_of(mix[(k + row) % 4])
            .painted(paints[(k + row) % 4])
            .unbreakable();
        kit.put(marble.rolling(0.002).with(|n| {
            n.material.opacity = 1.0;
            n.physics.velocity = [1.5, 0.0];
        }));
    }
}

/// The inside of an hourglass whose neck is at the origin.
fn bulbs(neck: f32, wide: f32, high: f32) -> Ring {
    let half = [
        (vec2(neck, 0.0), vec2(0.0, 0.5)),
        (vec2(wide, 0.68 * high), vec2(0.0, 0.42)),
        (vec2(0.72 * wide, high), vec2(-0.3, 0.0)),
    ];
    let mirror = |k: usize, x: f32, y: f32| {
        let (at, ahead) = half[k];
        // Two mirrors turn the way around the outline back again.
        let turn = x * y;
        Knot::round(
            vec2(at.x * x, at.y * y),
            vec2(ahead.x * x, ahead.y * y) * turn,
        )
    };
    vec![
        mirror(0, 1.0, 1.0),
        mirror(1, 1.0, 1.0),
        mirror(2, 1.0, 1.0),
        mirror(2, -1.0, 1.0),
        mirror(1, -1.0, 1.0),
        mirror(0, -1.0, 1.0),
        mirror(1, -1.0, -1.0),
        mirror(2, -1.0, -1.0),
        mirror(2, 1.0, -1.0),
        mirror(1, 1.0, -1.0),
    ]
}

fn hourglass(kit: &mut Kit) {
    floor(kit, 16.0);
    let y = 3.55;
    let plate = |name: &str, y: f32| rectangle(name, 4.7, 0.3).at(0.0, y).fixed();
    for at in [0.15, 2.0 * y - 0.15] {
        kit.put(plate("Plate", at).made_of(Matter::Wood));
    }
    for x in [-2.1, 2.1] {
        let post = rectangle("Post", 0.2, 2.0 * y - 0.6).at(x, y).fixed();
        kit.put(post.made_of(Matter::Wood));
    }
    let inside = bulbs(0.26, 1.62, 3.1);
    let glass = Kind::Polygon {
        outlines: vec![bulbs(0.42, 1.78, 3.25)],
        holes: vec![inside.clone()],
    };
    let glass = node("Glass", glass).at(0.0, y).made_of(Matter::Glass);
    kit.put(glass.unbreakable().fixed().friction(0.05));
    let room = Shape::Polygon {
        points: corners(&inside),
    };
    let radius = 0.085;
    let step = 2.03 * radius;
    let sand = ["#f2c46d", "#e8b04f", "#f7d58e", "#dfa043"];
    let mut count = 0;
    for row in 0..14 {
        for k in -10..=10 {
            let shift = if row % 2 == 0 { 0.0 } else { 0.5 };
            let p = vec2((k as f32 + shift) * step, 0.72 + 0.87 * step * row as f32);
            if room.distance(p) > -1.06 * radius {
                continue;
            }
            let shade = (chance(count, 3) * 4.0) as usize % 4;
            let grain = circle("Grain", radius).at(p.x, p.y + y).density(1600.0);
            let grain = grain.friction(0.25).bounce(0.0).rolling(0.03);
            kit.put(grain.painted(sand[shade]));
            count += 1;
        }
    }
    kit.doc.start = Some([[0.0, 3.6], [9.0, 8.2]]);
}
