//! The scenes of the 2D space.

use super::document::{Document, Kind, Link, Pattern, Pinned, Theme};
use super::kit::{Hold, Kit, PALETTE, circle, color, node, rectangle};
use super::matter_scenes;
use crate::space::CatalogItem;

pub const SCENES: &[CatalogItem] = &[
    CatalogItem::new(
        "slice",
        "Slice it",
        "cut",
        "Fruit, bread and jelly to cut, all the way or only a part",
    ),
    CatalogItem::new(
        "harbor",
        "Harbor",
        "water",
        "A boat and crates float, and iron sinks",
    ),
    CatalogItem::new(
        "hill-car",
        "Hill car",
        "speed",
        "Two motors on springs against waves of ground",
    ),
    CatalogItem::new(
        "bridge",
        "Bridge",
        "stairs",
        "Planks between two rocks, until somebody cuts them",
    ),
    CatalogItem::new(
        "machine",
        "Machine",
        "gear",
        "Gears, a conveyor belt and a windmill",
    ),
    CatalogItem::new("pyramid", "Pyramid", "wall", "78 boxes and a wrecking ball"),
    CatalogItem::new(
        "cradle",
        "Newton's cradle",
        "ball",
        "Five balls hand over their momentum",
    ),
    CatalogItem::new(
        "jelly",
        "Jelly",
        "jelly",
        "Soft bodies on a trampoline of cloth",
    ),
    CatalogItem::new("dominoes", "Dominoes", "rectangle", "One push is enough"),
    CatalogItem::new(
        "springs-and-rods",
        "Springs and rods",
        "spring",
        "Springs, rods, a chain and a thin sheet",
    ),
    CatalogItem::new(
        "2d-playground",
        "Friction lab",
        "friction",
        "Friction that depends on the direction, blocks and a spring",
    ),
];

/// The first scene is the one that a new visitor sees.
pub fn all() -> impl Iterator<Item = &'static CatalogItem> {
    let (first, rest) = SCENES.split_at(1);
    first.iter().chain(matter_scenes::SCENES).chain(rest)
}

pub fn scene(id: &str) -> Option<Document> {
    let item = all().find(|s| s.id == id)?;
    let mut kit = Kit::scene(item.label, item.hint);
    match id {
        "slice" => slice(&mut kit),
        "harbor" => harbor(&mut kit),
        "hill-car" => hill_car(&mut kit),
        "bridge" => bridge(&mut kit),
        "machine" => machine(&mut kit),
        "pyramid" => pyramid(&mut kit),
        "cradle" => cradle(&mut kit),
        "jelly" => jelly(&mut kit),
        "dominoes" => dominoes(&mut kit),
        "springs-and-rods" => springs_and_rods(&mut kit),
        "2d-playground" => friction_lab(&mut kit),
        _ if matter_scenes::scene(id, &mut kit) => {}
        _ => return None,
    }
    Some(kit.doc)
}

const FLOOR: &str = "#56607c";

fn paint(k: usize) -> &'static str {
    PALETTE[k % PALETTE.len()]
}

fn slice(kit: &mut Kit) {
    kit.doc.render.theme = Theme::Dusk;
    kit.floor(30.0, "#4b3f63");
    let wood = |w: f32, h: f32| {
        rectangle("Table", w, h)
            .pattern(Pattern::Wood)
            .painted("#b9794a")
            .fixed()
    };
    kit.put(wood(7.6, 0.3).at(0.0, 1.35));
    kit.put(wood(0.35, 1.2).at(-3.3, 0.6));
    kit.put(wood(0.35, 1.2).at(3.3, 0.6));
    let fruit = |name: &str, radius: f32, text: &str, pattern: Pattern| {
        circle(name, radius)
            .painted(text)
            .pattern(pattern)
            .density(900.0)
            .friction(0.8)
    };
    kit.put(fruit("Melon", 0.85, "#2f9e54", Pattern::Melon).at(-1.9, 2.35));
    kit.put(fruit("Orange", 0.46, "#ff9b2f", Pattern::Citrus).at(-0.45, 1.96));
    kit.put(fruit("Lemon", 0.38, "#ffd83d", Pattern::Citrus).at(0.45, 1.88));
    kit.put(fruit("Kiwi", 0.36, "#8a6238", Pattern::Kiwi).at(1.2, 1.86));
    kit.put(fruit("Lime", 0.36, "#7ccb3c", Pattern::Citrus).at(0.8, 2.5));
    let bread = rectangle("Bread", 1.5, 0.75)
        .at(2.6, 1.88)
        .painted("#d99a56")
        .pattern(Pattern::Dots);
    kit.put(bread.density(400.0));
    let hung = kit.put(fruit("Hanging melon", 0.62, "#3cae62", Pattern::Melon).at(-3.6, 4.2));
    let rope = kit.tie(
        "Rope",
        Link::Rope,
        Hold::World(-3.6, 6.6),
        Hold::Body(hung, -3.6, 4.82),
        |j| {
            (j.parts, j.thickness) = (10, 0.1);
        },
    );
    kit.change(rope, |n| n.material.color = color("#e0b276"));
    let star = node(
        "Star",
        Kind::Star {
            tips: 5,
            radius: 0.8,
            inner: 0.5,
        },
    )
    .at(3.4, 4.6);
    let star = kit.put(star.painted("#a47bf0").density(500.0));
    kit.tie(
        "Spring",
        Link::Spring,
        Hold::World(3.4, 6.6),
        Hold::Body(star, 3.4, 5.35),
        |j| {
            j.hertz = 0.9;
        },
    );
    let jelly = rectangle("Jelly", 1.5, 0.95)
        .at(0.0, 3.9)
        .painted("#ff6f91")
        .soft();
    kit.put(jelly.with(|n| n.soft.spacing = 0.15));
}

fn harbor(kit: &mut Kit) {
    kit.floor(26.0, "#3d5a73");
    let rock = |x: f32| {
        let top = if x < 0.0 {
            [[0.9, 3.0], [-1.2, 3.4]]
        } else {
            [[1.2, 3.4], [-0.9, 3.0]]
        };
        let outline = [[-1.2, 0.0], [1.2, 0.0], top[0], top[1]];
        node("Quay", Kind::polygon(&outline))
            .at(x, 0.0)
            .fixed()
            .painted("#6d7f99")
    };
    kit.put(rock(-6.2));
    kit.put(rock(6.2));
    kit.doc.water.spacing = 0.13;
    kit.put(
        node("Water", Kind::Water { size: [9.9, 2.0] })
            .at(0.0, 1.0)
            .painted("#3a94fa"),
    );
    let hull = Kind::polygon(&[
        [-1.1, -0.35],
        [1.0, -0.35],
        [1.6, 0.5],
        [1.35, 0.5],
        [0.85, -0.1],
        [-1.15, -0.1],
        [-1.3, 0.5],
        [-1.55, 0.5],
    ]);
    // Everything starts at the waterline: dropped from a height, the crates hit the
    // water like bombs and the boat capsizes before it can float.
    let boat = kit.put(
        node("Boat", hull)
            .at(-1.6, 2.38)
            .painted("#ff7a59")
            .density(420.0),
    );
    let mast = kit.put(
        rectangle("Mast", 0.12, 1.35)
            .at(-1.6, 2.99)
            .painted("#c98d54")
            .density(120.0),
    );
    kit.tie(
        "Weld",
        Link::Weld,
        Hold::Body(boat, -1.6, 2.31),
        Hold::Body(mast, -1.6, 2.31),
        |_| {},
    );
    let sail = Kind::polygon(&[[0.0, -0.4], [0.7, -0.4], [0.0, 0.45]]);
    let sail = kit.put(
        node("Sail", sail)
            .at(-1.5, 3.2)
            .painted("#f4f1e8")
            .density(20.0),
    );
    kit.tie(
        "Weld",
        Link::Weld,
        Hold::Body(mast, -1.5, 3.05),
        Hold::Body(sail, -1.5, 3.05),
        |_| {},
    );
    for k in 0..3 {
        let size = 0.62 + 0.1 * k as f32;
        let crate_ = rectangle("Crate", size, size)
            .pattern(Pattern::Crate)
            .painted("#d9a05f");
        kit.put(
            crate_
                .at(1.4 + 0.95 * k as f32, 2.04 + 0.5 * size)
                .density(320.0),
        );
    }
    kit.put(
        rectangle("Iron", 0.5, 0.5)
            .at(0.6, 2.29)
            .painted("#7c8798")
            .density(5000.0),
    );
    let duck = circle("Rubber ball", 0.34)
        .at(-3.7, 2.38)
        .painted("#ffd23f")
        .pattern(Pattern::Face);
    kit.put(duck.density(150.0).bounce(0.5));
}

fn hill_car(kit: &mut Kit) {
    let hills = node(
        "Hills",
        Kind::Hills {
            offsets: Vec::new(),
            size: [70.0, 2.6],
            waves: 5.0,
            seed: 11,
        },
    );
    kit.put(hills.at(24.0, 0.0).fixed().friction(1.1).painted("#4c9b6d"));
    kit.put(
        rectangle("Wall", 0.6, 3.0)
            .at(58.4, 1.5)
            .fixed()
            .pattern(Pattern::Brick)
            .painted("#b3664f"),
    );
    kit.car(-9.2, 0.75, "#ff6b5e");
    for k in 0..12 {
        let (x, y) = (2.0 + 1.9 * k as f32, 3.4 + 0.3 * (k % 3) as f32);
        let thing = match k % 3 {
            0 => rectangle("Box", 0.42, 0.42),
            1 => circle("Ball", 0.26).bounce(0.6),
            _ => node(
                "Hexagon",
                Kind::Regular {
                    sides: 6,
                    radius: 0.27,
                },
            ),
        };
        kit.put(
            thing
                .at(x, y)
                .painted(paint(k + 1))
                .density(40.0)
                .friction(0.4),
        );
    }
    kit.doc.render.theme = Theme::Mint;
    kit.doc.start = Some([[-1.0, 1.8], [22.0, 8.0]]);
}

fn bridge(kit: &mut Kit) {
    let rock = |x: f32| {
        rectangle("Rock", 5.0, 3.0)
            .at(x, 1.5)
            .fixed()
            .friction(0.9)
            .painted("#6b7390")
    };
    kit.put(rock(-6.5));
    kit.put(rock(6.5));
    kit.floor(26.0, FLOOR);
    let (a, b) = (Hold::World(-4.0, 2.92), Hold::World(4.0, 2.92));
    let planks = kit.tie("Bridge", Link::Bridge, a, b, |j| {
        (j.length, j.parts, j.thickness) = (8.15, 20, 0.16);
    });
    kit.change(planks, |n| {
        n.material.color = color("#c98d54");
        n.physics.friction = 0.9;
    });
    kit.car(-7.2, 3.75, "#5b8def");
    for k in 0..5 {
        let x = -1.4 + 0.75 * k as f32;
        let item = match k % 3 {
            0 => rectangle("Crate", 0.55, 0.55)
                .pattern(Pattern::Crate)
                .painted("#d9a05f"),
            1 => circle("Ball", 0.3).painted("#ff7a59").bounce(0.4),
            _ => node(
                "Hexagon",
                Kind::Regular {
                    sides: 6,
                    radius: 0.34,
                },
            )
            .painted("#3fc1a0"),
        };
        kit.put(item.at(x, 4.6 + 0.3 * k as f32).density(150.0));
    }
}

fn machine(kit: &mut Kit) {
    kit.floor(30.0, FLOOR);
    // Teeth meet at the sum of the middle radii.
    let gear = |name: &str, teeth: u32| {
        let radius = 0.062 * teeth as f32 + 0.1;
        node(
            name,
            Kind::Gear {
                teeth,
                radius,
                depth: 0.2,
            },
        )
        .friction(0.05)
        .density(400.0)
    };
    let middle = |teeth: u32| 0.062 * teeth as f32;
    let y = 3.4;
    let first = kit.put(gear("Drive gear", 12).at(-4.6, y).painted("#ffc24b"));
    kit.hinge(None, first, -4.6, y, |j| {
        (j.motor, j.speed, j.torque) = (true, 60.0, 9000.0)
    });
    let x = -4.6 + middle(12) + middle(20) + 0.03;
    // Half a tooth further, so that a gap meets a tooth.
    let second = kit.put(
        gear("Large gear", 20)
            .at(x, y)
            .turned(9.0)
            .painted("#5b8def"),
    );
    kit.hinge(None, second, x, y, |_| {});
    let x3 = x + middle(20) + middle(8) + 0.03;
    let third = kit.put(gear("Small gear", 8).at(x3, y).painted("#f2679b"));
    kit.hinge(None, third, x3, y, |_| {});
    let paddle = Kind::Cross {
        radius: 0.95,
        thickness: 0.14,
    };
    let paddle = node("Paddle", paddle)
        .at(x3, y)
        .painted("#a47bf0")
        .density(150.0);
    let paddle = kit.put(paddle.with(|n| n.physics.layer = 5));
    // The arms pass in front of the large gear. The weld keeps them apart from the small one.
    kit.change(second, |n| n.physics.layer = 5);
    kit.tie(
        "Weld",
        Link::Weld,
        Hold::Body(third, x3, y),
        Hold::Body(paddle, x3, y),
        |_| {},
    );

    let belt = node(
        "Conveyor",
        Kind::Capsule {
            radius: 0.2,
            length: 5.2,
        },
    )
    .at(3.4, 1.5)
    .fixed();
    kit.put(
        belt.friction(1.2)
            .painted("#4a5677")
            .with(|n| n.physics.belt = 1.6),
    );
    let bin = |x: f32| {
        rectangle("Bin", 0.16, 1.5)
            .at(x, 0.75)
            .fixed()
            .painted("#7585ad")
    };
    kit.put(bin(-1.6));
    kit.put(bin(0.3));
    let slope = rectangle("Chute", 3.0, 0.16)
        .at(4.6, 5.0)
        .turned(24.0)
        .fixed();
    kit.put(slope.painted("#7585ad").friction(0.2));
    for k in 0..14 {
        let (x, y) = (
            4.3 + 0.42 * (k % 4) as f32,
            5.6 + 0.45 * (k / 4) as f32 + 0.1 * (k % 4) as f32,
        );
        let item = match k % 3 {
            0 => circle("Ball", 0.18).bounce(0.3),
            1 => rectangle("Box", 0.32, 0.32),
            _ => node(
                "Hexagon",
                Kind::Regular {
                    sides: 6,
                    radius: 0.2,
                },
            ),
        };
        kit.put(item.at(x, y).painted(paint(k)).density(300.0));
    }
    kit.windmill(9.0, 0.0, 3.0, "#f4f1e8");
}

fn pyramid(kit: &mut Kit) {
    kit.floor(34.0, FLOOR);
    let size = 0.5;
    let rows = 12;
    for row in 0..rows {
        for k in 0..rows - row {
            let x = (k as f32 - 0.5 * (rows - row - 1) as f32) * (size + 0.002);
            let y = (row as f32 + 0.5) * size;
            kit.put(
                rectangle("Box", size, size)
                    .at(x + 1.5, y)
                    .painted(paint(row)),
            );
        }
    }
    // The joints of the chain are solved one after the other. Short steps, stiff joints and few
    // links keep it from getting longer under the ball.
    let world = &mut kit.doc.world;
    (world.substeps, world.contact_hertz, world.joint_hertz) = (16, 120.0, 240.0);
    let (x, y) = (-3.4, 8.0);
    let ball = circle("Wrecking ball", 0.75)
        .at(x - 5.6, y - 1.2)
        .painted("#39415a")
        .density(2500.0);
    let ball = kit.put(ball);
    let rope = kit.tie(
        "Chain",
        Link::Chain,
        Hold::World(x, y),
        Hold::Body(ball, x - 4.87, y - 1.04),
        |j| {
            (j.parts, j.thickness, j.friction) = (12, 0.14, 800.0);
        },
    );
    kit.change(rope, |n| n.material.color = color("#aab6d0"));
}

fn cradle(kit: &mut Kit) {
    kit.floor(20.0, FLOOR);
    let top = rectangle("Beam", 4.6, 0.3)
        .at(0.0, 4.6)
        .fixed()
        .pattern(Pattern::Wood)
        .painted("#b9794a");
    kit.put(top);
    kit.doc.world.bounce_speed = 0.05;
    // Short steps, so that a push goes through all balls one after the other.
    (kit.doc.world.rate, kit.doc.world.substeps) = (480.0, 2);
    let radius = 0.35;
    for k in 0..5 {
        let x = (k as f32 - 2.0) * (2.0 * radius + 0.006);
        let angle: f32 = if k == 0 { -50.0 } else { 0.0 };
        let (sin, cos) = angle.to_radians().sin_cos();
        let (bx, by) = (x + 2.8 * sin, 4.45 - 2.8 * cos);
        let ball = circle("Ball", radius)
            .at(bx, by)
            .bounce(1.0)
            .friction(0.0)
            .density(3000.0);
        let ball = kit.put(ball.painted("#c3cde4").with(|n| n.physics.rolling = 0.0));
        kit.tie(
            "Rod",
            Link::Rod,
            Hold::World(x, 4.45),
            Hold::Body(ball, bx, by),
            |_| {},
        );
    }
}

fn jelly(kit: &mut Kit) {
    kit.floor(26.0, FLOOR);
    let post = |x: f32| {
        rectangle("Post", 0.4, 3.2)
            .at(x, 1.6)
            .fixed()
            .painted("#7585ad")
    };
    kit.put(post(-3.4));
    kit.put(post(3.4));
    let cloth = node(
        "Trampoline",
        Kind::Strip {
            length: 6.5,
            thickness: 0.12,
        },
    )
    .at(0.0, 3.15);
    kit.put(cloth.painted("#4cc3e6").density(700.0).with(|n| {
        n.soft.pinned = Pinned::Ends;
        n.soft.stiffness = 1_000_000.0;
        n.soft.bending = 0.01;
    }));
    let shapes = [
        rectangle("Jelly", 1.4, 0.9)
            .at(-1.5, 4.5)
            .painted("#ff6f91"),
        circle("Soft ball", 0.6).at(0.6, 4.9).painted("#ffc24b"),
        node(
            "Soft star",
            Kind::Star {
                tips: 5,
                radius: 0.95,
                inner: 0.55,
            },
        )
        .at(-0.4, 6.4)
        .painted("#a47bf0"),
        node(
            "Soft gear",
            Kind::Gear {
                teeth: 8,
                radius: 0.75,
                depth: 0.25,
            },
        )
        .at(1.6, 6.5)
        .painted("#3fc1a0"),
    ];
    for (k, shape) in shapes.into_iter().enumerate() {
        kit.put(shape.soft().density(150.0).with(|n| {
            n.soft.spacing = 0.15;
            (n.soft.stiffness, n.soft.area) = (14_000.0 + 4_000.0 * k as f32, 30_000.0);
        }));
    }
    kit.put(
        circle("Ball", 0.4)
            .at(-4.8, 0.4)
            .painted("#ff7a59")
            .bounce(0.6),
    );
    kit.put(rectangle("Box", 0.8, 0.8).at(4.9, 0.4).painted("#5b8def"));
}

fn dominoes(kit: &mut Kit) {
    kit.floor(30.0, FLOOR);
    for x in [-14.8, 14.8] {
        let stop = rectangle("Stop", 0.4, 0.8).at(x, 0.4).fixed();
        kit.put(stop.painted("#7585ad"));
    }
    let shelf = rectangle("Shelf", 9.0, 0.22)
        .at(-0.6, 3.0)
        .fixed()
        .pattern(Pattern::Wood);
    kit.put(shelf.painted("#b9794a"));
    for k in 0..15 {
        let x = -4.6 + 0.56 * k as f32;
        kit.put(
            rectangle("Domino", 0.14, 0.95)
                .at(x, 3.585)
                .painted(paint(k))
                .friction(0.35),
        );
    }
    kit.put(
        node("Ramp", Kind::Ramp { size: [2.4, 1.3] })
            .at(-6.3, 3.76)
            .fixed()
            .painted("#7585ad"),
    );
    kit.put(
        circle("Ball", 0.3)
            .at(-7.0, 4.6)
            .painted("#ff7a59")
            .density(1800.0),
    );
    let catch = rectangle("Seesaw", 4.6, 0.2)
        .at(4.9, 1.02)
        .pattern(Pattern::Wood)
        .painted("#c98d54");
    let catch = kit.put(catch);
    let foot = node(
        "Foot",
        Kind::Regular {
            sides: 3,
            radius: 0.6,
        },
    )
    .at(4.9, 0.3)
    .fixed();
    kit.put(foot.painted("#7585ad"));
    kit.hinge(None, catch, 4.9, 1.02, |j| {
        (j.limited, j.low, j.high) = (true, -20.0, 20.0)
    });
    kit.put(
        circle("Face", 0.34)
            .at(6.7, 1.47)
            .painted("#ffd23f")
            .pattern(Pattern::Face)
            .density(200.0),
    );
    for k in 0..7 {
        let x = -5.0 + 0.8 * k as f32;
        kit.put(
            rectangle("Tall domino", 0.2, 1.3)
                .at(x, 0.65)
                .painted(paint(k + 3))
                .friction(0.35),
        );
    }
}

fn springs_and_rods(kit: &mut Kit) {
    let floor = kit.floor(24.0, FLOOR);
    kit.change(floor, |n| n.physics.friction = 0.5);
    let bar = rectangle("Beam", 7.4, 0.2)
        .at(0.2, 4.1)
        .fixed()
        .painted("#7585ad");
    kit.put(bar);
    let bob = kit.put(circle("Spring bob", 0.32).at(-2.6, 2.1).painted("#52c4a0"));
    let spring = kit.tie(
        "Spring",
        Link::Spring,
        Hold::World(-2.6, 4.0),
        Hold::Body(bob, -2.6, 2.1),
        |j| {
            (j.length, j.hertz, j.damping) = (1.5, 0.9, 0.05);
        },
    );
    kit.change(spring, |n| n.material.color = color("#52c4a0"));

    let first = kit.put(circle("Upper bob", 0.22).at(-0.2, 3.2).painted("#ffc24b"));
    let second = kit.put(circle("Lower bob", 0.3).at(0.9, 3.7).painted("#ff7a59"));
    kit.tie(
        "Rod",
        Link::Rod,
        Hold::World(-1.1, 4.0),
        Hold::Body(first, -0.2, 3.2),
        |_| {},
    );
    kit.tie(
        "Rod",
        Link::Rod,
        Hold::Body(first, -0.2, 3.2),
        Hold::Body(second, 0.9, 3.7),
        |_| {},
    );

    let chain = kit.tie(
        "Rod chain",
        Link::Chain,
        Hold::World(1.6, 4.0),
        Hold::Loose(3.3, 2.45),
        |j| {
            (j.parts, j.thickness) = (6, 0.2);
        },
    );
    kit.change(chain, |n| n.material.color = color("#f5a65b"));
    let sheet = node(
        "Thin sheet",
        Kind::Strip {
            length: 3.2,
            thickness: 0.08,
        },
    )
    .at(4.9, 1.9);
    kit.put(sheet.painted("#9f7aea").density(400.0).with(|n| {
        n.soft.pinned = Pinned::Ends;
        n.soft.bending = 0.02;
    }));
    kit.put(
        circle("Ball", 0.28)
            .at(4.7, 3.0)
            .painted("#5b8def")
            .density(300.0),
    );
}

fn friction_lab(kit: &mut Kit) {
    let floor = kit.floor(26.0, FLOOR);
    kit.change(floor, |n| n.physics.friction = 0.55);
    // It slides far to its right, and stops at once to its left.
    let slider = |name: &str, x: f32, speed: f32, text: &str| {
        rectangle(name, 0.92, 0.5)
            .at(x, 0.25)
            .painted(text)
            .with(|n| {
                n.physics.directional = true;
                (n.physics.friction, n.physics.backward) = (0.012, 1.5);
                n.physics.velocity = [speed, 0.0];
                n.material.pattern = Pattern::Stripes;
            })
    };
    kit.put(slider("Ratchet, forward", -4.6, 3.6, "#f97316"));
    kit.put(slider("Ratchet, backward", 4.6, -3.6, "#fb9a4b"));
    for (k, text) in ["#6366f1", "#14b8a6", "#ec4899"].into_iter().enumerate() {
        let block = rectangle("Block", 0.68, 0.68)
            .at(1.4, 0.34 + 0.69 * k as f32)
            .painted(text);
        kit.put(block.friction(0.65));
    }
    let bob = kit.put(circle("Pendulum bob", 0.3).at(-1.9, 2.2).painted("#10b981"));
    let spring = kit.tie(
        "Pendulum spring",
        Link::Spring,
        Hold::World(-0.4, 4.0),
        Hold::Body(bob, -1.9, 2.2),
        |j| {
            (j.length, j.hertz, j.damping) = (1.35, 1.0, 0.05);
        },
    );
    kit.change(spring, |n| n.material.color = color("#10b981"));
    for (k, friction) in [0.05, 0.3, 0.9].into_iter().enumerate() {
        let x = 7.4 + 0.75 * k as f32;
        let block =
            rectangle(["Ice", "Wood", "Rubber"][k], 0.56, 0.36).at(x, (x - 5.9) * 0.4452 + 0.2);
        kit.put(
            block
                .turned(24.0)
                .friction(friction)
                .painted(["#bfe3ff", "#c98d54", "#39415a"][k]),
        );
    }
    let slope = Kind::polygon(&[[-2.5, -1.113], [2.5, -1.113], [2.5, 1.113]]);
    kit.put(
        node("Slope", slope)
            .at(8.4, 1.113)
            .fixed()
            .painted("#7585ad")
            .friction(0.8),
    );
}
