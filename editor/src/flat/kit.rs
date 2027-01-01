//! Puts scenes together in Rust, and the objects of the catalog.

use super::document::{
    Color, Document, End, Joint, Kind, Link, Material, Motion, Node, Pattern, Pinned,
};
use super::matter_scenes::doll;
use crate::space::{CatalogGroup, CatalogItem};
use physics::flat::vec2;
use std::sync::Arc;

pub const PALETTE: [&str; 9] = [
    "#5b8def", "#ff7a59", "#ffc24b", "#3fc1a0", "#a47bf0", "#f2679b", "#4cc3e6", "#9bd05b",
    "#f4915d",
];

pub fn color(text: &str) -> Color {
    Color::parse(text).unwrap_or(Color([0x5b, 0x8d, 0xef]))
}

/// Short names for what scenes set.
impl Node {
    pub fn at(mut self, x: f32, y: f32) -> Self {
        self.transform.position = [x, y];
        self
    }

    pub fn turned(mut self, degrees: f32) -> Self {
        self.transform.rotation = degrees;
        self
    }

    pub fn painted(mut self, text: &str) -> Self {
        self.material.color = color(text);
        self
    }

    pub fn pattern(mut self, pattern: Pattern) -> Self {
        self.material.pattern = pattern;
        self
    }

    pub fn fixed(mut self) -> Self {
        self.physics.motion = Motion::Static;
        self
    }

    pub fn soft(mut self) -> Self {
        self.physics.motion = Motion::Soft;
        self
    }

    pub fn density(mut self, density: f32) -> Self {
        self.physics.density = density;
        self
    }

    pub fn friction(mut self, friction: f32) -> Self {
        self.physics.friction = friction;
        self
    }

    pub fn bounce(mut self, bounce: f32) -> Self {
        self.physics.bounce = bounce;
        self
    }

    pub fn under(mut self, parent: u32) -> Self {
        self.parent = Some(parent);
        self
    }

    pub fn with(mut self, change: impl FnOnce(&mut Self)) -> Self {
        change(&mut self);
        self
    }
}

pub fn node(name: &str, kind: Kind) -> Node {
    Node::new(0, name, kind)
}

pub fn rectangle(name: &str, w: f32, h: f32) -> Node {
    node(name, Kind::Rectangle { size: [w, h] })
}

pub fn circle(name: &str, radius: f32) -> Node {
    node(name, Kind::Circle { radius })
}

/// Collects nodes and gives them their numbers.
#[derive(Default)]
pub struct Kit {
    pub doc: Document,
}

/// Where a joint of a scene holds. Points are in the world.
#[derive(Clone, Copy)]
pub enum Hold {
    World(f32, f32),
    Body(u32, f32, f32),
    /// The end hangs loose at this point.
    Loose(f32, f32),
}

impl Kit {
    pub fn scene(name: &str, description: &str) -> Self {
        let doc = Document {
            name: name.into(),
            description: description.into(),
            ..Document::default()
        };
        Self { doc }
    }

    pub fn put(&mut self, mut node: Node) -> u32 {
        node.id = self.doc.next_id();
        node.name = self.doc.free_name(&node.name);
        let id = node.id;
        self.doc.nodes.push(Arc::new(node));
        id
    }

    pub fn floor(&mut self, width: f32, text: &str) -> u32 {
        let floor = node("Ground", Kind::Ground { size: [width, 1.0] });
        self.put(floor.at(0.0, -0.5).fixed().friction(0.8).painted(text))
    }

    fn end(&self, hold: Hold) -> End {
        let (id, x, y) = match hold {
            Hold::World(x, y) => {
                return End {
                    id: None,
                    at: [x, y],
                    loose: false,
                };
            }
            Hold::Loose(x, y) => {
                return End {
                    id: None,
                    at: [x, y],
                    loose: true,
                };
            }
            Hold::Body(id, x, y) => (id, x, y),
        };
        let at = self
            .doc
            .node(id)
            .map_or(vec2(x, y), |n| n.transform.undo(vec2(x, y)));
        End {
            id: Some(id),
            at: at.into(),
            loose: false,
        }
    }

    pub fn tie(
        &mut self,
        name: &str,
        link: Link,
        a: Hold,
        b: Hold,
        change: impl FnOnce(&mut Joint),
    ) -> u32 {
        let mut joint = Joint {
            link,
            a: self.end(a),
            b: self.end(b),
            ..Joint::default()
        };
        if link == Link::Spring {
            (joint.hertz, joint.damping) = (1.2, 0.1);
        }
        change(&mut joint);
        self.put(
            node(name, Kind::Joint(joint))
                .painted("#c9d3ea")
                .density(700.0),
        )
    }

    /// Turns a body around a point of another one, or of the world.
    pub fn hinge(
        &mut self,
        a: Option<u32>,
        b: u32,
        x: f32,
        y: f32,
        change: impl FnOnce(&mut Joint),
    ) -> u32 {
        let first = a.map_or(Hold::World(x, y), |a| Hold::Body(a, x, y));
        self.tie("Hinge", Link::Hinge, first, Hold::Body(b, x, y), change)
    }

    pub fn change(&mut self, id: u32, change: impl FnOnce(&mut Node)) {
        if let Some(node) = self.doc.node_mut(id) {
            change(node);
        }
    }

    /// Two wheels with motors on springs, and a body that is lower in front. Rolls to the right.
    pub fn car(&mut self, x: f32, y: f32, text: &str) -> u32 {
        let group = self.put(node("Car", Kind::Group).at(x, y));
        let body = |points: &[[f32; 2]]| Kind::polygon(points);
        let shell = body(&[
            [-1.25, -0.22],
            [1.25, -0.22],
            [1.3, 0.05],
            [1.1, 0.2],
            [0.55, 0.26],
            [0.2, 0.62],
            [-0.7, 0.62],
            [-1.0, 0.24],
            [-1.28, 0.18],
        ]);
        let shell = self.put(
            node("Chassis", shell)
                .at(x, y)
                .painted(text)
                .density(260.0)
                .under(group),
        );
        let window = body(&[[-0.6, -0.12], [0.55, -0.12], [0.22, 0.2], [-0.55, 0.2]]);
        let glass = node("Window", window)
            .at(x - 0.1, y + 0.36)
            .painted("#cfeaff")
            .density(20.0);
        let glass = self.put(glass.under(group).with(|n| n.physics.layer = 77));
        self.change(shell, |n| n.physics.layer = 77);
        let middle = (x - 0.1, y + 0.36);
        let hold = Hold::Body(glass, middle.0, middle.1);
        let weld = self.tie(
            "Frame",
            Link::Weld,
            Hold::Body(shell, middle.0, middle.1),
            hold,
            |_| {},
        );
        self.change(weld, |n| {
            n.parent = Some(group);
            n.visible = false;
        });
        for (name, dx) in [("Back wheel", -0.78), ("Front wheel", 0.8)] {
            let (wx, wy) = (x + dx, y - 0.34);
            let wheel = circle(name, 0.34)
                .at(wx, wy)
                .painted("#39415a")
                .pattern(Pattern::Wheel);
            let wheel = self.put(wheel.density(450.0).friction(1.4).under(group));
            let motor = self.hinge(Some(shell), wheel, wx, wy, |j| {
                (j.motor, j.speed, j.torque) = (true, -900.0, 1100.0);
                (j.hertz, j.damping) = (5.0, 0.8);
            });
            self.change(motor, |n| {
                n.name = format!("{name} motor");
                n.parent = Some(group);
            });
        }
        group
    }

    pub fn windmill(&mut self, x: f32, y: f32, height: f32, text: &str) -> u32 {
        let group = self.put(node("Windmill", Kind::Group).at(x, y + height));
        let tower = Kind::polygon(&[[-0.42, 0.0], [0.42, 0.0], [0.2, height], [-0.2, height]]);
        self.put(
            node("Tower", tower)
                .at(x, y)
                .fixed()
                .painted("#8c97b5")
                .under(group),
        );
        let sails = Kind::Cross {
            radius: 1.5,
            thickness: 0.3,
        };
        let sails = node("Sails", sails)
            .at(x, y + height)
            .painted(text)
            .density(200.0);
        let sails = self.put(sails.under(group).with(|n| n.physics.layer = 0));
        let motor = self.hinge(None, sails, x, y + height, |j| {
            (j.motor, j.speed, j.torque) = (true, 70.0, 6000.0);
        });
        self.change(motor, |n| n.parent = Some(group));
        group
    }
}

const fn item(
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    hint: &'static str,
) -> CatalogItem {
    CatalogItem::new(id, label, icon, hint)
}

pub fn groups() -> Vec<CatalogGroup> {
    let group = |id, label, icon, items: &[CatalogItem]| CatalogGroup {
        id,
        label,
        icon,
        items: items.to_vec(),
    };
    vec![
        group(
            "shapes",
            "Shapes",
            "polygon",
            &[
                item("rectangle", "Box", "rectangle", "Exact edges and corners"),
                item(
                    "circle",
                    "Ball",
                    "circle",
                    "Rolls with two thirds of the acceleration of a slide",
                ),
                item("capsule", "Capsule", "capsule", "Round at both ends"),
                item("triangle", "Triangle", "polygon", "Three corners"),
                item("hexagon", "Hexagon", "polygon", "Six corners"),
                item(
                    "star",
                    "Star",
                    "star",
                    "Concave: it is split into convex parts",
                ),
                item("cross", "Cross", "plus", "Concave, hooks into others"),
                item("plank", "Plank", "wood", "Long and thin"),
                item("crate", "Crate", "box-bounds", "Light enough to float"),
            ],
        ),
        group(
            "scenery",
            "Scenery",
            "ground",
            &[
                item("ground", "Ground", "ground", "Fixed floor"),
                item("hills", "Hills", "ground", "Fixed ground with waves"),
                item("wall", "Wall", "wall", "Fixed bricks"),
                item("ramp", "Ramp", "ramp", "Fixed slope"),
                item("bowl", "Bowl", "moon", "Fixed and open at the top"),
                item("belt", "Conveyor", "speed", "Its surface moves"),
            ],
        ),
        group(
            "soft",
            "Soft & fluid",
            "jelly",
            &[
                item("water", "Water", "water", "Drops that keep their density"),
                item(
                    "jelly",
                    "Jelly",
                    "jelly",
                    "Triangles of springs, can be cut",
                ),
                item("jelly-ball", "Soft ball", "jelly", "A round jelly"),
                item(
                    "sheet",
                    "Sheet",
                    "sheet",
                    "A strip of cloth, seen from its side",
                ),
            ],
        ),
        group(
            "joints",
            "Joints",
            "joint",
            &[
                item(
                    "hinge",
                    "Pin",
                    "pin",
                    "Holds a body at one point, or two bodies together",
                ),
                item("motor", "Motor", "motor", "Turns what it holds"),
                item("weld", "Weld", "weld", "Makes one of two bodies"),
                item("spring", "Spring", "spring", "Pulls and pushes"),
                item("rod", "Rod", "rod", "Keeps a distance"),
                item("cord", "Cord", "minus", "Only pulls"),
                item("rope", "Rope", "rope", "Many small parts"),
                item("chain", "Chain", "chain", "Many links"),
                item("bridge", "Bridge", "stairs", "Planks between two points"),
            ],
        ),
        group(
            "machines",
            "Machines",
            "gear",
            &[
                item("wheel", "Wheel", "gear", "Rubber with a lot of friction"),
                item("gear", "Gear", "gear", "Teeth that fit into each other"),
                item("car", "Car", "speed", "Two motors on springs"),
                item("windmill", "Windmill", "wind", "Turns slowly"),
                item("doll", "Doll", "doll", "Joints with limits, it falls over"),
                item("group", "Group", "group", "Holds other objects"),
            ],
        ),
        group(
            "fruit",
            "Fruit",
            "star",
            &[
                item("melon", "Melon", "circle", "Cut it"),
                item("orange", "Orange", "sun", "Cut it"),
                item("kiwi", "Kiwi", "eye", "Cut it"),
            ],
        ),
    ]
}

pub fn labels() -> impl Iterator<Item = CatalogItem> {
    groups().into_iter().flat_map(|g| g.items)
}

/// An object of the catalog around the origin, or `None` if there is no such kind. Everything of it
/// is at or above y = 0.
pub fn object(kind: &str, number: usize) -> Option<Kit> {
    let mut kit = Kit::default();
    let paint = PALETTE[number % PALETTE.len()];
    let label = labels().find(|i| i.id == kind)?.label;
    let mut simple = |kind: Kind, y: f32, change: &dyn Fn(&mut Node)| {
        kit.put(node(label, kind).at(0.0, y).painted(paint).with(change));
    };
    match kind {
        "group" => simple(Kind::Group, 0.0, &|_| {}),
        "rectangle" => simple(Kind::Rectangle { size: [0.8, 0.8] }, 0.4, &|_| {}),
        "circle" => simple(Kind::Circle { radius: 0.4 }, 0.4, &|n| {
            n.physics.bounce = 0.4
        }),
        "capsule" => simple(
            Kind::Capsule {
                radius: 0.25,
                length: 0.8,
            },
            0.25,
            &|_| {},
        ),
        "triangle" => simple(
            Kind::Regular {
                sides: 3,
                radius: 0.6,
            },
            0.3,
            &|_| {},
        ),
        "hexagon" => simple(
            Kind::Regular {
                sides: 6,
                radius: 0.5,
            },
            0.433,
            &|_| {},
        ),
        "star" => simple(
            Kind::Star {
                tips: 5,
                radius: 0.65,
                inner: 0.48,
            },
            0.53,
            &|_| {},
        ),
        "cross" => simple(
            Kind::Cross {
                radius: 0.6,
                thickness: 0.35,
            },
            0.6,
            &|_| {},
        ),
        "plank" => simple(Kind::Rectangle { size: [2.4, 0.22] }, 0.11, &|n| {
            n.material = Material {
                color: color("#c98d54"),
                pattern: Pattern::Wood,
                ..n.material
            };
            n.physics.density = 600.0;
        }),
        "crate" => simple(Kind::Rectangle { size: [0.9, 0.9] }, 0.45, &|n| {
            n.material = Material {
                color: color("#d9a05f"),
                pattern: Pattern::Crate,
                ..n.material
            };
            n.physics.density = 350.0;
        }),
        "ground" => simple(Kind::Ground { size: [40.0, 1.0] }, 0.5, &|n| {
            n.physics.motion = Motion::Static;
            n.material.color = color("#5a647e");
        }),
        "hills" => simple(
            Kind::Hills {
                offsets: Vec::new(),
                size: [40.0, 3.0],
                waves: 5.0,
                seed: 3,
            },
            1.0,
            &|n| {
                n.physics.motion = Motion::Static;
                n.physics.friction = 1.0;
                n.material.color = color("#4f9a6b");
            },
        ),
        "wall" => simple(Kind::Rectangle { size: [0.5, 3.0] }, 1.5, &|n| {
            n.physics.motion = Motion::Static;
            n.material = Material {
                color: color("#b3664f"),
                pattern: Pattern::Brick,
                ..n.material
            };
        }),
        "ramp" => simple(Kind::Ramp { size: [4.0, 1.6] }, 0.8, &|n| {
            n.physics.motion = Motion::Static;
            n.material.color = color("#7585ad");
        }),
        "bowl" => simple(
            Kind::Bowl {
                radius: 1.6,
                thickness: 0.18,
                angle: 190.0,
            },
            1.6,
            &|n| {
                n.physics.motion = Motion::Static;
                n.material.color = color("#8a7bd1");
            },
        ),
        "belt" => simple(
            Kind::Capsule {
                radius: 0.2,
                length: 4.0,
            },
            0.2,
            &|n| {
                n.physics.motion = Motion::Static;
                n.physics.friction = 1.2;
                n.physics.belt = -2.0;
                n.material.color = color("#4a5677");
            },
        ),
        "water" => simple(Kind::Water { size: [2.0, 1.5] }, 0.75, &|n| {
            n.material.color = color("#3a94fa")
        }),
        "jelly" => simple(Kind::Rectangle { size: [1.4, 1.0] }, 0.5, &|n| {
            n.physics.motion = Motion::Soft
        }),
        "jelly-ball" => simple(Kind::Circle { radius: 0.6 }, 0.6, &|n| {
            n.physics.motion = Motion::Soft;
            n.soft.spacing = 0.14;
        }),
        "sheet" => simple(
            Kind::Strip {
                length: 3.0,
                thickness: 0.09,
            },
            1.5,
            &|n| {
                n.soft.pinned = Pinned::Ends;
                n.soft.bending = 0.02;
                n.physics.density = 400.0;
            },
        ),
        "wheel" => simple(Kind::Circle { radius: 0.45 }, 0.45, &|n| {
            n.material = Material {
                color: color("#39415a"),
                pattern: Pattern::Wheel,
                ..n.material
            };
            n.physics.friction = 1.4;
        }),
        "gear" => simple(
            Kind::Gear {
                teeth: 12,
                radius: 0.8,
                depth: 0.18,
            },
            0.8,
            &|n| {
                n.physics.friction = 0.1;
            },
        ),
        "melon" => simple(Kind::Circle { radius: 0.7 }, 0.7, &|n| {
            n.material = Material {
                color: color("#2f9e54"),
                pattern: Pattern::Melon,
                ..n.material
            };
        }),
        "orange" => simple(Kind::Circle { radius: 0.45 }, 0.45, &|n| {
            n.material = Material {
                color: color("#ff9b2f"),
                pattern: Pattern::Citrus,
                ..n.material
            };
        }),
        "kiwi" => simple(Kind::Circle { radius: 0.38 }, 0.38, &|n| {
            n.material = Material {
                color: color("#8a6238"),
                pattern: Pattern::Kiwi,
                ..n.material
            };
        }),
        "car" => {
            kit.car(0.0, 0.7, "#ff6b5e");
        }
        "windmill" => {
            kit.windmill(0.0, 0.0, 2.6, paint);
        }
        "doll" => {
            doll(&mut kit, 0.0, 0.0, 6.0, 20, paint);
        }
        "hinge" => {
            let bar = kit.put(rectangle("Bar", 2.2, 0.24).at(0.0, 1.8).painted(paint));
            kit.hinge(None, bar, -0.7, 1.8, |_| {});
        }
        "motor" => {
            let sails = Kind::Cross {
                radius: 0.9,
                thickness: 0.22,
            };
            let sails = kit.put(node("Propeller", sails).at(0.0, 1.0).painted(paint));
            let motor = kit.hinge(None, sails, 0.0, 1.0, |j| j.motor = true);
            kit.change(motor, |n| n.name = "Motor".into());
        }
        "weld" => {
            let a = kit.put(rectangle("Box", 0.7, 0.7).at(-0.35, 0.35).painted(paint));
            let b = kit.put(
                rectangle("Box", 0.7, 0.7)
                    .at(0.35, 0.7)
                    .painted(PALETTE[(number + 1) % 9]),
            );
            kit.tie(
                "Weld",
                Link::Weld,
                Hold::Body(a, 0.0, 0.5),
                Hold::Body(b, 0.0, 0.5),
                |_| {},
            );
        }
        "spring" | "rod" | "cord" => {
            let link = match kind {
                "spring" => Link::Spring,
                "rod" => Link::Rod,
                _ => Link::Cord,
            };
            let bob = kit.put(circle("Ball", 0.35).at(0.0, 0.35).painted(paint));
            kit.tie(
                label,
                link,
                Hold::World(0.0, 2.4),
                Hold::Body(bob, 0.0, 0.35),
                |_| {},
            );
        }
        "rope" | "chain" => {
            let link = if kind == "rope" {
                Link::Rope
            } else {
                Link::Chain
            };
            let end = Hold::Loose(0.0, 0.1);
            let id = kit.tie(label, link, Hold::World(0.0, 2.6), end, |j| {
                (j.parts, j.thickness) = if kind == "rope" {
                    (14, 0.12)
                } else {
                    (10, 0.13)
                };
            });
            kit.change(id, |n| {
                n.material.color = color(if kind == "rope" { "#e0b276" } else { "#aab6d0" })
            });
        }
        "bridge" => {
            let (a, b) = (Hold::World(-2.5, 1.2), Hold::World(2.5, 1.2));
            let id = kit.tie(label, Link::Bridge, a, b, |j| {
                (j.length, j.parts, j.thickness) = (5.15, 12, 0.16);
            });
            kit.change(id, |n| n.material.color = color("#c98d54"));
        }
        _ => return None,
    }
    Some(kit)
}
