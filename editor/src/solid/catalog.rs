//! What the menu offers to add, from a box to a windmill.

use super::build::{Place, extent, turned_bounds};
use super::document::{
    Chassis, Color, Curve, Document, Haze, Joined, Kind, Lamp, Material, Motion, Node, Pins,
    RopeStyle, SHEET_DRAG, quat,
};
use super::draw::union;
use super::land::{self, Land};
use super::liquid;
use super::store::Store;
use crate::space::{CatalogGroup, CatalogItem};
use crate::texture::Recipe;
use crate::viewport::math::{Vec3, sub};

const fn item(
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    hint: &'static str,
) -> CatalogItem {
    CatalogItem::new(id, label, icon, hint)
}

const SHAPES: [CatalogItem; 23] = [
    item("box", "Box", "cube", "A box of one meter"),
    item("sphere", "Ball", "sphere", ""),
    item("capsule", "Capsule", "capsule", ""),
    item("cylinder", "Cylinder", "cylinder", ""),
    item("cone", "Cone", "cone", ""),
    item("torus", "Ring", "torus", "Things can go through it"),
    item("rounded", "Rounded box", "rounded", ""),
    item(
        "superquad",
        "Superquadric",
        "superquad",
        "An egg, a pillow or anything between box and ball",
    ),
    item("prism", "Prism", "prism", "3 to 64 sides, also a pyramid"),
    item(
        "platonic",
        "Platonic solid",
        "platonic",
        "4 to 20 equal faces",
    ),
    item("tube", "Tube", "tube", ""),
    item("helix", "Helix", "helix", "A tube like a screw"),
    item("knot", "Knot", "knot", "A closed tube around a ring"),
    item("text", "Text", "text", "A line of letters"),
    item("ramp", "Ramp", "ramp", "A wedge"),
    item("stairs", "Stairs", "stairs", ""),
    item("arch", "Arch", "arch", ""),
    item("gear", "Gear", "gear", ""),
    item("table", "Table", "table", "Four legs and a top"),
    item("bracket", "Bracket", "bracket", "An L made of steel"),
    item(
        "voxel",
        "Voxel solid",
        "difference",
        "Two shapes joined or cut in a grid",
    ),
    item("ground", "Ground", "ground", "Holds everything"),
    item(
        "terrain",
        "Terrain",
        "terrain",
        "Hills, dunes or a volcano, and a brush to change them",
    ),
];

const SETS: [CatalogItem; 9] = [
    item("wall", "Brick wall", "wall", "Bricks without mortar"),
    item("pyramid", "Pyramid", "layers", "A stack of boxes"),
    item(
        "dominoes",
        "Dominoes",
        "dominoes",
        "A row that wants to fall",
    ),
    item(
        "ragdoll",
        "Ragdoll",
        "robot",
        "A figure with hinged knees and elbows",
    ),
    item(
        "motor-drive",
        "Motor drive",
        "motor",
        "A powered crank on a stand",
    ),
    item("door", "Door", "hinge", "A hinge with limits"),
    item("mill", "Windmill", "motor", "A motor that turns four wings"),
    item(
        "pendulum",
        "Wrecking ball",
        "chain",
        "A heavy ball on a chain",
    ),
    item("figure", "Stick figure", "robot", "Muscles move its limbs"),
];

const SOFT: [CatalogItem; 7] = [
    item("jelly", "Jelly", "jelly", "A soft block"),
    item("soft-ball", "Soft ball", "soft", ""),
    item("cloth", "Cloth", "cloth", "Thin, and held along one edge"),
    item("sheet", "Sheet", "sheet", "A thin soft plate"),
    item("water", "Water", "water", "It can become any other liquid"),
    item("honey", "Honey", "honey", "Thick, and it sticks"),
    item("lava", "Lava", "lava", "It gets stiff while it cools"),
];

const LINKS: [CatalogItem; 4] = [
    item("spring", "Spring", "spring", "A weight on a spring"),
    item("rope", "Rope", "rope", ""),
    item("chain", "Chain", "chain", ""),
    item("rod", "Rod", "rod", "Stiff links in a row"),
];

const LIGHTS: [CatalogItem; 4] = [
    item("point", "Point light", "point", "Shines to all sides"),
    item("spot", "Spot light", "spot", "A cone of light"),
    item("sun", "Sun", "sun", "Parallel light"),
    item("camera", "Camera", "camera", "A view to come back to"),
];

const ROBOTS: [CatalogItem; 4] = [
    item(
        "car",
        "Car",
        "car",
        "Drives where there is room, or along a path",
    ),
    item("rover", "Robot", "rover", "Turns on the spot"),
    item(
        "lidar",
        "LiDAR",
        "lidar",
        "Measures distances with a laser. It goes on the selected robot",
    ),
    item(
        "slam",
        "SLAM",
        "slam",
        "The brain of a robot: it draws a map and finds itself on it",
    ),
];

const OTHERS: [CatalogItem; 6] = [
    item("path", "Path", "path", "A curve that objects can follow"),
    item("loop", "Round path", "loop", "A closed curve"),
    item("decal", "Decal", "decal", "A picture on a surface"),
    item("cloud", "Cloud", "cloud", "Noise that scatters light"),
    item("fog", "Fog", "fog", "Fills a box and shows beams of light"),
    item("group", "Group", "group", "Holds other objects"),
];

pub fn groups() -> Vec<CatalogGroup> {
    let group = |id, label, icon, items: &[CatalogItem]| CatalogGroup {
        id,
        label,
        icon,
        items: items.to_vec(),
    };
    vec![
        group("shapes", "Shapes", "cube", &SHAPES),
        group("sets", "Prefabs", "layers", &SETS),
        group("robots", "Robots", "rover", &ROBOTS),
        group("soft", "Soft & fluid", "jelly", &SOFT),
        group("links", "Joints", "spring", &LINKS),
        group("lights", "Lights", "light", &LIGHTS),
        group("others", "Other", "group", &OTHERS),
    ]
}

fn label(kind: &str) -> Option<&'static str> {
    let all = [&SHAPES[..], &SETS, &ROBOTS, &SOFT, &LINKS, &LIGHTS, &OTHERS];
    all.into_iter()
        .flatten()
        .find(|i| i.id == kind)
        .map(|i| i.label)
}

/// Collects nodes with fresh ids and names.
pub struct Maker<'a> {
    pub doc: &'a mut Document,
    pub made: Vec<u32>,
}

impl<'a> Maker<'a> {
    pub fn new(doc: &'a mut Document) -> Self {
        Self {
            doc,
            made: Vec::new(),
        }
    }

    pub fn add(&mut self, name: &str, kind: Kind, dress: impl FnOnce(&mut Node)) -> u32 {
        let id = self.doc.next_id();
        let mut node = Node::new(id, self.doc.free_name(name), kind);
        dress(&mut node);
        self.doc.nodes.push(node.into());
        self.made.push(id);
        id
    }

    pub fn group(&mut self, name: &str) -> u32 {
        self.add(name, Kind::Group, |_| {})
    }

    pub fn joint(&mut self, joint: Joined, ends: [u32; 2], at: Vec3, parent: Option<u32>) -> u32 {
        let [a, b] = ends.map(Some);
        let name = match joint {
            Joined::Ball => "Ball joint",
            Joined::Hinge => "Hinge",
            Joined::Weld => "Weld",
            Joined::Motor => "Motor",
            Joined::Spring => "Spring",
        };
        self.add(name, Kind::joint(joint, a, b), |n| {
            n.transform.position = at;
            n.parent = parent;
        })
    }

    pub fn change(&mut self, id: u32, change: impl FnOnce(&mut Node)) {
        if let Some(node) = self.doc.node_mut(id) {
            change(node);
        }
    }
}

pub fn textured(id: &str) -> Material {
    let mut material = Material::default();
    set_texture(&mut material, Recipe::preset(id));
    material
}

/// The numbers of a texture count as they are, so the factors in front of them become 1.
pub fn set_texture(material: &mut Material, recipe: Option<Recipe>) {
    let usual = Material::default();
    match (&recipe, &material.texture) {
        (Some(_), None) => {
            material.color = Color([255; 3]);
            (material.roughness, material.metal) = (1.0, 1.0);
        }
        (None, Some(_)) => {
            material.color = usual.color;
            (material.roughness, material.metal) = (usual.roughness, usual.metal);
        }
        _ => {}
    }
    material.texture = recipe;
}

pub fn plain(color: [u8; 3], roughness: f32) -> Material {
    Material {
        color: Color(color),
        roughness,
        ..Material::default()
    }
}

pub fn steel() -> Material {
    Material {
        color: Color([0xc4, 0xc8, 0xd0]),
        roughness: 0.28,
        metal: 1.0,
        ..Material::default()
    }
}

/// Colors that go well together, for things in a row.
pub const PALETTE: [[u8; 3]; 8] = [
    [0x5b, 0x8d, 0xef],
    [0xf2, 0x7b, 0x50],
    [0x3f, 0xc1, 0x8f],
    [0xf5, 0xb9, 0x3f],
    [0xb2, 0x7a, 0xf0],
    [0x38, 0xc4, 0xd8],
    [0xef, 0x5d, 0x86],
    [0x9b, 0xc5, 0x3d],
];

/// Adds an object that rests on `at`. Returns all new ids, the most important one first.
pub fn add(
    doc: &mut Document,
    store: &mut Store,
    kind: &str,
    at: Vec3,
    name: Option<&str>,
) -> Result<Vec<u32>, String> {
    let name = match name {
        Some(name) => name,
        None => label(kind).ok_or_else(|| {
            let all: Vec<&str> = groups()
                .iter()
                .flat_map(|g| g.items.iter().map(|i| i.id).collect::<Vec<_>>())
                .collect();
            format!("There is no \"{kind}\" to add, but {}", all.join(", "))
        })?,
    };
    let mut maker = Maker::new(doc);
    make(&mut maker, kind, name).ok_or_else(|| format!("There is no \"{kind}\" to add"))?;
    let made = maker.made;
    let parts = made.iter().filter_map(|id| doc.node(*id));
    let bounds = parts
        .filter_map(|n| Some(turned_bounds(&Place::of(&n.transform), extent(n, store)?)))
        .reduce(union);
    let low = bounds.map_or(0.0, |b| b[0][1]);
    let shift = sub(at, [0.0, low, 0.0]);
    for id in &made {
        if let Some(node) = doc.node_mut(*id) {
            let p = &mut node.transform.position;
            *p = [0, 1, 2].map(|k| p[k] + shift[k]);
        }
    }
    Ok(made)
}

fn make(m: &mut Maker<'_>, kind: &str, name: &str) -> Option<()> {
    let color = PALETTE[m.doc.nodes.len() % PALETTE.len()];
    let paint = plain(color, 0.45);
    let mut body = |kind: Kind, material: Material, mass: f32| {
        m.add(name, kind, |n| {
            n.material = material;
            n.physics.mass = mass;
        });
    };
    match kind {
        "box" => body(Kind::Box { size: [1.0; 3] }, paint, 1.0),
        "sphere" => body(Kind::Sphere { radius: 0.5 }, paint, 1.0),
        "capsule" => body(
            Kind::Capsule {
                radius: 0.3,
                height: 0.8,
            },
            paint,
            1.0,
        ),
        "cylinder" => body(
            Kind::Cylinder {
                radius: 0.4,
                height: 1.0,
            },
            paint,
            1.0,
        ),
        "cone" => body(
            Kind::Cone {
                radius: 0.5,
                height: 1.0,
            },
            paint,
            1.0,
        ),
        "torus" => body(
            Kind::Torus {
                radius: 0.5,
                tube: 0.16,
            },
            paint,
            1.0,
        ),
        "gear" => {
            let gear = Kind::Gear {
                radius: 0.6,
                hole: 0.18,
                thickness: 0.2,
                teeth: 16,
            };
            body(gear, steel(), 4.0);
        }
        "table" => {
            let table = Kind::Table {
                size: [1.6, 0.8, 0.9],
                top: 0.07,
                leg: 0.09,
            };
            body(table, textured("wood"), 12.0);
        }
        "bracket" => body(
            Kind::Bracket {
                size: [0.8; 3],
                thickness: 0.12,
            },
            steel(),
            5.0,
        ),
        "rounded" => body(
            Kind::Rounded {
                size: [1.0; 3],
                corner: 0.15,
            },
            paint,
            1.0,
        ),
        "superquad" => body(
            Kind::Superquad {
                size: [1.0, 0.7, 1.0],
                up: 1.0,
                around: 0.5,
            },
            paint,
            1.0,
        ),
        "prism" => body(
            Kind::Prism {
                radius: 0.5,
                top: 0.5,
                height: 0.8,
                sides: 6,
            },
            paint,
            1.0,
        ),
        "platonic" => body(
            Kind::Platonic {
                radius: 0.6,
                faces: "20".into(),
            },
            paint,
            1.0,
        ),
        "tube" => body(
            Kind::Tube {
                radius: 0.45,
                hole: 0.34,
                height: 1.0,
            },
            paint,
            1.0,
        ),
        "helix" => body(
            Kind::Helix {
                radius: 0.4,
                tube: 0.08,
                height: 1.1,
                turns: 3.0,
            },
            steel(),
            2.0,
        ),
        "knot" => body(
            Kind::Knot {
                radius: 0.45,
                tube: 0.11,
                p: 2,
                q: 3,
            },
            paint,
            1.0,
        ),
        "text" => body(
            Kind::Text {
                text: "Dimension".into(),
                height: 0.6,
                depth: 0.2,
                bold: 0.16,
            },
            paint,
            1.0,
        ),
        "voxel" => body(Kind::voxel(), paint, 2.0),
        "ramp" | "stairs" | "arch" => {
            let (kind, material) = match kind {
                "ramp" => (
                    Kind::Ramp {
                        size: [3.0, 1.2, 1.6],
                    },
                    textured("concrete"),
                ),
                "stairs" => (
                    Kind::Stairs {
                        size: [2.4, 1.4, 1.4],
                        steps: 7,
                    },
                    textured("concrete"),
                ),
                _ => (
                    Kind::Arch {
                        size: [2.0, 1.6, 0.5],
                        thickness: 0.35,
                    },
                    textured("brick"),
                ),
            };
            m.add(name, kind, |n| {
                n.material = material;
                n.physics.motion = Motion::Static;
                n.physics.friction = 0.7;
            });
        }
        "ground" => {
            m.add(name, Kind::Ground { size: 40.0 }, |n| {
                n.material = plain([0x8b, 0x92, 0xa3], 0.75);
                n.physics.motion = Motion::Static;
            });
        }
        "terrain" => {
            m.add(name, land::usual(Land::Hills), |n| {
                n.material = plain([0xff; 3], 0.95);
                n.physics.motion = Motion::Static;
                n.physics.friction = 0.8;
            });
        }
        "jelly" | "soft-ball" => {
            let kind = if kind == "jelly" {
                Kind::Box {
                    size: [0.9, 0.6, 0.9],
                }
            } else {
                Kind::Sphere { radius: 0.45 }
            };
            m.add(name, kind, |n| {
                n.material = Material {
                    coat: 0.8,
                    ..plain(color, 0.25)
                };
                n.physics.motion = Motion::Soft;
            });
        }
        "cloth" | "sheet" => {
            let cloth = kind == "cloth";
            let kind = Kind::Sheet {
                size: [2.0, 2.0],
                thickness: if cloth { 0.02 } else { 0.05 },
                cells: 14,
                pins: if cloth { Pins::Edge } else { Pins::None },
            };
            m.add(name, kind, |n| {
                n.material = if cloth { textured("fabric") } else { paint };
                n.physics.motion = Motion::Soft;
                n.soft.young = if cloth { 60_000.0 } else { 80_000.0 };
                n.soft.density = 400.0;
                n.soft.drag = SHEET_DRAG;
                if cloth {
                    n.transform.position[1] = 2.0;
                }
            });
        }
        "water" => {
            let pool = liquid::pool(&physics::LIQUIDS[0], [10, 10, 10], 0.1);
            m.add(name, pool, |n| n.material = liquid::material(kind));
        }
        "honey" | "lava" => {
            let known = liquid::named(kind).unwrap_or(&physics::LIQUIDS[0]);
            let pool = liquid::pool(known, [10, 10, 10], 0.05);
            m.add(name, pool, |n| n.material = liquid::material(kind));
        }
        "spring" => {
            let spring = Kind::Spring {
                length: 1.2,
                stiffness: 60.0,
                damping: 0.6,
                bob: 0.2,
                snapped: false,
            };
            body(spring, paint, 1.5);
        }
        "rope" | "chain" | "rod" => {
            let (style, segments, radius, material) = match kind {
                "rope" => (RopeStyle::Rope, 16, 0.03, plain([0xc9, 0xa2, 0x6b], 0.9)),
                "chain" => (RopeStyle::Chain, 14, 0.035, steel()),
                _ => (RopeStyle::Rod, 5, 0.05, paint),
            };
            let rope = Kind::Rope {
                style,
                segments,
                length: 2.0,
                radius,
                hangs: true,
                snapped: Vec::new(),
            };
            body(rope, material, 2.0);
        }
        "point" | "spot" | "sun" => {
            let (lamp, height) = match kind {
                "point" => (Lamp::Point, 2.0),
                "spot" => (Lamp::Spot, 3.0),
                _ => (Lamp::Sun, 5.0),
            };
            m.add(name, Kind::lamp(lamp), |n| {
                n.transform.position[1] = height;
                if lamp == Lamp::Sun {
                    n.transform.rotation = [35.0, 0.0, 25.0];
                }
            });
        }
        "camera" => {
            let camera = Kind::Camera {
                fov: 45.0,
                target: [0.0, 0.5, 0.0],
                active: false,
                depth: 0.0,
            };
            m.add(name, camera, |n| n.transform.position = [0.0, 1.5, 0.0]);
        }
        "cloud" | "fog" => {
            let is_cloud = kind == "cloud";
            let cloud = Kind::Cloud {
                style: if is_cloud { Haze::Cloud } else { Haze::Fog },
                size: if is_cloud {
                    [5.0, 2.2, 4.0]
                } else {
                    [12.0, 1.6, 12.0]
                },
                color: Color([255; 3]),
                density: if is_cloud { 6.0 } else { 0.25 },
                scale: if is_cloud { 4.0 } else { 9.0 },
                cover: if is_cloud { 0.7 } else { 0.8 },
                softness: 0.5,
                forward: if is_cloud { 0.6 } else { 0.35 },
                wind: [0.3, 0.0, 0.0],
                steps: if is_cloud { 48 } else { 32 },
            };
            m.add(name, cloud, |n| {
                n.transform.position[1] = if is_cloud { 4.0 } else { 0.8 };
            });
        }
        "decal" => {
            let picture = Recipe::preset("star").or_else(|| Recipe::preset("arrow"))?;
            let decal = Kind::Decal {
                picture,
                size: 0.5,
                depth: 0.5,
                wide: false,
                layer: 0,
            };
            m.add(name, decal, |_| {});
        }
        "path" | "loop" => {
            let closed = kind == "loop";
            let bend = [
                [-3.0, 0.0, 1.0],
                [-1.0, 0.0, -1.0],
                [1.0, 0.0, 1.0],
                [3.0, 0.0, -1.0],
            ];
            let ring = |k: u8| {
                let (sin, cos) = (std::f32::consts::FRAC_PI_4 * f32::from(k)).sin_cos();
                [2.0 * cos, 0.0, 2.0 * sin]
            };
            let points = if closed {
                (0..8).map(ring).collect()
            } else {
                bend.to_vec()
            };
            let path = Kind::Path {
                points,
                curve: Curve::Smooth,
                closed,
            };
            m.add(name, path, |_| {});
        }
        "group" => {
            m.group(name);
        }
        "figure" => {
            let figure = Kind::Figure {
                arm: 0.5,
                leg: 0.3,
                stiffness: 42.0,
            };
            m.add(name, figure, |n| {
                n.material = paint;
                n.physics.motion = Motion::Kinematic;
            });
        }
        "car" | "rover" => {
            let (chassis, mass) = match kind {
                "car" => (Chassis::Car, 25.0),
                _ => (Chassis::Rover, 8.0),
            };
            let paint = Material {
                coat: 0.8,
                ..plain(color, 0.35)
            };
            body(Kind::vehicle(chassis), paint, mass);
        }
        "lidar" => {
            m.add(name, Kind::lidar(), |n| {
                n.material = plain([0x2f, 0xd3, 0xe8], 0.4);
                n.transform.position[1] = 0.3;
            });
        }
        "slam" => {
            m.add(name, Kind::slam(), |n| {
                n.material = plain([0x3d, 0x7b, 0xff], 0.6);
            });
        }
        "wall" => wall(m, name),
        "pyramid" => pyramid(m, name),
        "dominoes" => dominoes(m, name),
        "ragdoll" => super::articulated::ragdoll(m, name),
        "motor-drive" => super::articulated::drive(m, name),
        "door" => door(m, name),
        "mill" => mill(m, name),
        "pendulum" => pendulum(m, name),
        _ => return None,
    }
    Some(())
}

fn wall(m: &mut Maker<'_>, name: &str) {
    const SIZE: Vec3 = [0.5, 0.25, 0.25];
    let group = m.group(name);
    let mut material = textured("concrete");
    material.color = Color([0xd0, 0x74, 0x55]);
    for row in 0..6 {
        let odd = row % 2 == 1;
        for k in 0..6 - usize::from(odd) {
            let x = (k as f32 - 2.5 + if odd { 0.5 } else { 0.0 }) * (SIZE[0] + 0.004);
            m.add("Brick", Kind::Box { size: SIZE }, |n| {
                n.parent = Some(group);
                n.transform.position = [x, (row as f32 + 0.5) * SIZE[1], 0.0];
                n.material = material.clone();
                n.physics.mass = 3.0;
                n.physics.friction = 0.7;
            });
        }
    }
}

fn pyramid(m: &mut Maker<'_>, name: &str) {
    let group = m.group(name);
    for (row, color) in PALETTE.into_iter().take(5).enumerate() {
        let count = 5 - row;
        for k in 0..count {
            let x = (k as f32 - 0.5 * (count - 1) as f32) * 0.52;
            m.add("Crate", Kind::Box { size: [0.5; 3] }, |n| {
                n.parent = Some(group);
                n.transform.position = [x, 0.25 + 0.5 * row as f32, 0.0];
                n.material = plain(color, 0.45);
                n.physics.friction = 0.6;
            });
        }
    }
}

fn dominoes(m: &mut Maker<'_>, name: &str) {
    let group = m.group(name);
    for k in 0..12 {
        m.add(
            "Domino",
            Kind::Box {
                size: [0.08, 0.6, 0.3],
            },
            |n| {
                n.parent = Some(group);
                n.transform.position = [0.28 * (k as f32 - 5.5), 0.3, 0.0];
                n.material = plain(PALETTE[k % PALETTE.len()], 0.35);
                n.physics.mass = 0.4;
                if k == 0 {
                    n.transform.rotation = [0.0, 0.0, -14.0];
                    n.transform.position[0] += 0.05;
                }
            },
        );
    }
}

fn door(m: &mut Maker<'_>, name: &str) {
    let group = m.group(name);
    let post = m.add(
        "Post",
        Kind::Box {
            size: [0.12, 2.0, 0.12],
        },
        |n| {
            n.parent = Some(group);
            n.transform.position = [-0.56, 1.0, 0.0];
            n.material = steel();
            n.physics.motion = Motion::Static;
        },
    );
    let leaf = m.add(
        "Leaf",
        Kind::Box {
            size: [0.96, 1.9, 0.06],
        },
        |n| {
            n.parent = Some(group);
            n.transform.position = [0.0, 1.02, 0.0];
            n.material = textured("wood");
            n.physics.mass = 15.0;
            n.physics.spin = [0.0, 60.0, 0.0];
        },
    );
    let hinge = m.joint(Joined::Hinge, [post, leaf], [-0.49, 1.0, 0.0], Some(group));
    m.change(hinge, |n| {
        if let Kind::Joint {
            axis,
            limited,
            low,
            high,
            ..
        } = &mut n.kind
        {
            *axis = [0.0, 1.0, 0.0];
            (*limited, *low, *high) = (true, -110.0, 110.0);
        }
    });
}

fn mill(m: &mut Maker<'_>, name: &str) {
    let group = m.group(name);
    let tower = m.add(
        "Tower",
        Kind::Cone {
            radius: 0.45,
            height: 2.4,
        },
        |n| {
            n.parent = Some(group);
            n.transform.position = [0.0, 0.6, 0.0];
            n.material = textured("brick");
            n.physics.motion = Motion::Static;
        },
    );
    let hub = m.add(
        "Hub",
        Kind::Cylinder {
            radius: 0.1,
            height: 0.16,
        },
        |n| {
            n.parent = Some(group);
            n.transform.position = [0.0, 1.5, 0.42];
            n.transform.rotation = [90.0, 0.0, 0.0];
            n.material = steel();
        },
    );
    let motor = m.joint(Joined::Motor, [tower, hub], [0.0, 1.5, 0.42], Some(group));
    m.change(motor, |n| {
        if let Kind::Joint { speed, .. } = &mut n.kind {
            *speed = 70.0;
        }
    });
    for k in 0..4 {
        let (sin, cos) = (90.0 * k as f32).to_radians().sin_cos();
        let wing = m.add(
            "Wing",
            Kind::Box {
                size: [0.9, 0.22, 0.03],
            },
            |n| {
                n.parent = Some(group);
                n.transform.position = [0.56 * cos, 1.5 + 0.56 * sin, 0.42];
                n.transform.rotation = [0.0, 0.0, 90.0 * k as f32];
                n.material = textured("wood");
                n.physics.mass = 0.5;
            },
        );
        m.joint(
            Joined::Weld,
            [hub, wing],
            [0.1 * cos, 1.5 + 0.1 * sin, 0.42],
            Some(group),
        );
    }
}

fn pendulum(m: &mut Maker<'_>, name: &str) {
    const LENGTH: f32 = 2.4;
    let lean = [0.0, 0.0, -50.0];
    let way = crate::viewport::math::turn(quat(lean), [0.0, -1.0, 0.0]);
    let top = [0.0, 3.6, 0.0];
    let at = |along: f32| [0, 1, 2].map(|k| top[k] + along * way[k]);
    let group = m.group(name);
    let chain = m.add(
        "Chain",
        Kind::Rope {
            style: RopeStyle::Chain,
            segments: 12,
            length: LENGTH,
            radius: 0.04,
            hangs: true,
            snapped: Vec::new(),
        },
        |n| {
            n.parent = Some(group);
            n.transform.position = top;
            n.transform.rotation = lean;
            n.material = steel();
            n.physics.mass = 4.0;
        },
    );
    let ball = m.add("Ball", Kind::Sphere { radius: 0.4 }, |n| {
        n.parent = Some(group);
        n.transform.position = at(LENGTH + 0.4);
        n.material = steel();
        n.physics.mass = 40.0;
    });
    m.joint(Joined::Ball, [chain, ball], at(LENGTH), Some(group));
}
