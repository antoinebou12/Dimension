//! Demo scenes that show what the engine does. Stored scenes with a test are in `scenarios.rs`.

mod robots;

use super::Solid;
use super::catalog::{self, Maker, PALETTE, plain, steel, textured};
use super::cut::Blade;
use super::document::{
    Collides, Color, Curve, Document, Follow, Joined, Kind, Lamp, Magnetic, Material, Motion, Pins,
    Pole, RopeStyle, SHEET_DRAG, SkyPart, Uv, UvMethod,
};
use super::import::add_robot;
use super::land::{self, Cover, Land};
use super::panel::set_finish;
use super::route;
use super::rubbing::uv_for_wear;
use super::store::Store;
use crate::space::CatalogItem;
use crate::texture::Recipe;
use crate::viewport::math::{Vec3, X, Y, Z, about, add, cross, dot, mul, scale, sub, turn, up_to};
use parse::json::json;

const ARM: &str = include_str!("samples/arm.urdf");
const STAGE: &str = include_str!("samples/stage.usda");

const fn scene(
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    hint: &'static str,
) -> CatalogItem {
    CatalogItem::new(id, label, icon, hint)
}

pub const SCENES: [CatalogItem; 26] = [
    scene(
        "sandbox",
        "Empty sandbox",
        "grid",
        "A floor and a cube to start with",
    ),
    scene(
        "gpu-rain",
        "GPU rain",
        "cube",
        "Choose Simulation > Play on GPU to drop 512 balls and boxes using WebGPU",
    ),
    scene(
        "cut-lab",
        "Cut lab",
        "cut",
        "Solid shapes to slice, one with slits in it",
    ),
    scene(
        "shatter",
        "Shatter",
        "fracture",
        "A steel ball goes through glass and marble, and pots fall to pieces",
    ),
    scene(
        "slam-city",
        "Mapping a city",
        "slam",
        "A car with LiDAR and a camera draws a map and finds itself on it",
    ),
    scene(
        "slam-rooms",
        "Mapping a flat",
        "rover",
        "A robot explores rooms that it does not know",
    ),
    scene(
        "railway",
        "Railway",
        "path",
        "A train, a lantern and the camera follow curves",
    ),
    scene(
        "wear-track",
        "Wear track",
        "wear",
        "A crank rubs the paint off a block and its track",
    ),
    scene(
        "materials",
        "Materials",
        "material",
        "Metals, glass, textures and lights",
    ),
    scene(
        "wrecking-ball",
        "Wrecking ball",
        "chain",
        "A ball on a chain meets a brick wall",
    ),
    scene("dominoes", "Dominoes", "layers", "Sixty in a spiral"),
    scene(
        "box-stack",
        "Box stack",
        "cube",
        "A steel ball hits a pyramid of crates",
    ),
    scene(
        "friction-ramp",
        "Friction ramp",
        "ramp",
        "Ice, wood and rubber slide side by side",
    ),
    scene(
        "cloth",
        "Cloth and jelly",
        "cloth",
        "Sheets to slice while they hang",
    ),
    scene(
        "soft-tet-drop",
        "Soft bodies",
        "jelly",
        "Tetrahedra fall down some stairs",
    ),
    scene(
        "water-and-thin",
        "Water",
        "water",
        "Crates float in a glass tank next to a curtain",
    ),
    scene(
        "liquids",
        "Liquids",
        "honey",
        "Water, honey, ketchup, starch, toothpaste and lava",
    ),
    scene(
        "canyon-river",
        "Canyon river",
        "canyon",
        "Water runs through a canyon and takes crates along",
    ),
    scene(
        "volcano",
        "Volcano",
        "lava",
        "Lava leaves the crater, and gets stiff while it cools",
    ),
    scene(
        "excavation",
        "Excavation",
        "mountain",
        "Dig under the balls while the simulation runs",
    ),
    scene(
        "landslide",
        "Landslide",
        "mountain",
        "Boulders roll down a mountain that rain has carved",
    ),
    scene(
        "springs-and-rods",
        "Springs and rods",
        "spring",
        "Everything here can be snapped",
    ),
    scene(
        "robot-arm",
        "Robot arm",
        "robot",
        "A URDF arm with a magnetic gripper picks a steel crate from the floor to the pedestal",
    ),
    scene(
        "stick-figure",
        "Muscle figure",
        "robot",
        "Its muscles kick the balls away",
    ),
    scene(
        "voxel-booleans",
        "Voxel booleans",
        "difference",
        "Shapes cut out of each other",
    ),
    scene(
        "usd-stage",
        "USD stage",
        "import",
        "A stage with its hierarchy and materials",
    ),
];

impl Solid {
    pub(super) fn open_scene(&mut self, id: &str) -> Result<(), String> {
        let item = SCENES
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("There is no scene \"{id}\""))?;
        let mut doc = Document::sandbox();
        doc.name = item.label.into();
        doc.description = item.hint.into();
        let make: fn(&mut Set<'_>) = match id {
            "cut-lab" => cut_lab,
            "shatter" => shatter,
            "slam-city" => robots::city,
            "slam-rooms" => robots::rooms,
            "railway" => railway,
            "wear-track" => wear_track,
            "materials" => materials,
            "wrecking-ball" => wrecking_ball,
            "dominoes" => dominoes,
            "box-stack" => box_stack,
            "gpu-rain" => gpu_rain,
            "friction-ramp" => friction_ramp,
            "cloth" => cloth,
            "soft-tet-drop" => soft_drop,
            "water-and-thin" => water,
            "liquids" => liquids,
            "canyon-river" => canyon_river,
            "volcano" => volcano,
            "excavation" => excavation,
            "landslide" => landslide,
            "springs-and-rods" => springs,
            "robot-arm" => robot_props,
            "stick-figure" => figure,
            "voxel-booleans" => voxels,
            "usd-stage" => usd_light,
            _ => sandbox,
        };
        make(&mut Set {
            maker: Maker::new(&mut doc),
            store: self.store.get_mut(),
        });
        self.open(doc);
        match id {
            "cut-lab" => self.make_slits()?,
            "robot-arm" => self.add_robot_arm()?,
            "usd-stage" => {
                self.import_file("stage.usda", STAGE.as_bytes())?;
            }
            _ => {}
        }
        Ok(())
    }

    fn make_slits(&mut self) -> Result<(), String> {
        let block = self.doc.nodes.iter().find(|n| n.name == "Block with slits");
        let (id, at) = block
            .map(|n| (n.id, n.transform.position))
            .ok_or("The block is gone")?;
        for (x, depth) in [(-0.12, 0.7), (0.14, 0.45)] {
            let blade = Blade::new(
                Some(add(at, [x, 0.0, 0.0])),
                Some([1.0, 0.0, 0.25]),
                Some([0.0, -1.0, 0.0]),
                Some(depth),
                None,
                Some(0.02),
            )?;
            self.cut(&blade, Some(&[id]))?;
        }
        Ok(())
    }

    fn add_robot_arm(&mut self) -> Result<(), String> {
        let mut doc = self.doc.clone();
        add_robot(&mut doc, ARM, [0.0; 3])?;
        let is_robot = |kind: &Kind| matches!(kind, Kind::Robot { .. });
        let id = doc.nodes.iter().find(|n| is_robot(&n.kind)).map(|n| n.id);
        let node = id
            .and_then(|id| doc.node_mut(id))
            .ok_or("The robot is missing")?;
        node.kind = Kind::Robot {
            waypoints: vec![
                [0.93, 1.05, 0.37],
                [0.93, 0.62, 0.37],
                [0.93, 1.2, 0.37],
                [0.55, 1.3, -0.95],
                [0.55, 1.02, -0.95],
                [0.55, 1.3, -0.95],
                [0.45, 0.98, -1.08],
                [0.55, 1.3, -0.72],
                [1.25, 1.2, 0.55],
                [1.25, 0.66, 0.55],
                [1.6, 0.68, 0.55],
                [1.6, 1.2, 0.55],
            ],
            path_speed: 0.55,
            ik: true,
        };
        // The gripper is a magnet: it holds the steel crate while it travels, and the
        // crate stays behind when the gripper slides off its top at the pedestal.
        let hand = doc.nodes.iter().find(|n| n.name == "gripper").map(|n| n.id);
        if let Some(gripper) = hand.and_then(|id| doc.node_mut(id)) {
            gripper.physics.magnet = Magnetic::Magnet;
            gripper.physics.pull = 150.0;
            gripper.physics.north = Pole::Right;
        }
        self.open(doc);
        Ok(())
    }
}

impl Set<'_> {
    fn liquid(&mut self, name: &str, kind: &str, count: [u32; 3], spacing: f32, at: [f32; 3]) {
        let known = super::liquid::named(kind).unwrap_or(&physics::LIQUIDS[0]);
        let pool = super::liquid::pool(known, count, spacing);
        self.maker.add(name, pool, |n| {
            n.transform.position = at;
            n.material = super::liquid::material(kind);
        });
    }
}

struct Set<'a> {
    maker: Maker<'a>,
    store: &'a mut Store,
}

/// Material, mass and friction of a body.
struct Stuff(Material, f32, f32);

impl Set<'_> {
    fn sky(&mut self, preset: &str, strength: f32, turn: f32) {
        self.maker.doc.sky = SkyPart {
            preset: preset.into(),
            strength,
            turn,
            ..SkyPart::default()
        };
    }

    fn floor(&mut self, mut material: Material, repeat: f32) {
        if let Some(recipe) = &mut material.texture {
            calm(recipe);
        }
        let repeat = 1.4 * repeat;
        self.maker.change(1, |floor| {
            floor.material = material;
            floor.uv.repeat = repeat;
        });
    }

    fn body(&mut self, name: &str, kind: Kind, at: Vec3, stuff: Stuff) -> u32 {
        let Stuff(material, mass, friction) = stuff;
        self.maker.add(name, kind, |n| {
            n.transform.position = at;
            n.material = material;
            n.physics.mass = mass;
            n.physics.friction = friction;
        })
    }

    fn fixed(&mut self, name: &str, kind: Kind, at: Vec3, material: Material) -> u32 {
        self.maker.add(name, kind, |n| {
            n.transform.position = at;
            n.material = material;
            n.physics.motion = Motion::Static;
            n.physics.friction = 0.7;
        })
    }

    /// Young's modulus and density count for the sheets.
    fn sheet(&mut self, name: &str, size: f32, pins: Pins, at: Vec3, stuff: Stuff) -> u32 {
        let Stuff(material, young, density) = stuff;
        let kind = Kind::Sheet {
            size: [size; 2],
            thickness: 0.02,
            cells: 14,
            pins,
        };
        self.maker.add(name, kind, |n| {
            n.transform.position = at;
            n.material = material;
            n.physics.motion = Motion::Soft;
            (n.soft.young, n.soft.density) = (young, density);
            (n.soft.damping, n.soft.drag) = (0.3, SHEET_DRAG);
        })
    }

    fn fragile(&mut self, id: u32, mass: f32, strength: f32, pieces: u32) {
        self.maker.change(id, |n| {
            (n.physics.breaks, n.physics.strength) = (true, strength);
            (n.physics.pieces, n.physics.mass) = (pieces, mass);
        });
    }

    fn path(&mut self, name: &str, points: &[Vec3], closed: bool) -> u32 {
        let kind = Kind::Path {
            points: points.to_vec(),
            curve: Curve::Smooth,
            closed,
        };
        self.maker.add(name, kind, |_| {})
    }

    fn follow(&mut self, id: u32, path: u32, speed: f32, start: f32) {
        self.maker.change(id, |n| {
            n.follow = Follow {
                path: Some(path),
                speed,
                start: start.rem_euclid(1.0),
                ..Follow::default()
            };
        });
    }

    fn turned(&mut self, id: u32, degrees: Vec3) {
        self.maker.change(id, |n| n.transform.rotation = degrees);
    }

    fn under(&mut self, group: u32, ids: &[u32]) {
        for id in ids {
            self.maker.change(*id, |n| n.parent = Some(group));
        }
    }

    fn lamp(&mut self, name: &str, lamp: Lamp, at: Vec3, target: Vec3, shine: (u32, f32)) {
        self.maker.add(name, Kind::lamp(lamp), |n| {
            n.transform.position = at;
            // Light leaves along −Y.
            let back = crate::viewport::math::unit(sub(at, target)).unwrap_or(Y);
            n.transform.set_turn(up_to(back));
            if let Kind::Light {
                color, intensity, ..
            } = &mut n.kind
            {
                (*color, *intensity) = (rgb(shine.0), shine.1);
            }
        });
    }

    fn camera(&mut self, at: Vec3, target: Vec3) {
        let camera = Kind::Camera {
            fov: 40.0,
            target,
            active: true,
            depth: 0.0,
        };
        self.maker
            .add("Camera", camera, |n| n.transform.position = at);
    }

    /// Puts a sign on a body, with its top toward `up`.
    fn sign(&mut self, on: u32, at: Vec3, normal: Vec3, up: Vec3, (kind, size): (&str, f32)) {
        let Some(picture) = Recipe::preset(kind) else {
            return;
        };
        let q = up_to(normal);
        let top = turn(q, scale(Z, -1.0));
        let angle = dot(cross(top, up), normal).atan2(dot(top, up));
        let decal = Kind::Decal {
            picture,
            size,
            depth: 0.5 * size,
            wide: false,
            layer: 0,
        };
        self.maker.add("Sign", decal, |n| {
            n.parent = Some(on);
            n.transform.position = at;
            n.transform.set_turn(mul(about(normal, angle), q));
        });
    }

    /// Bricks along Z that stand at `at`.
    fn bricks(&mut self, name: &str, at: Vec3, rows: usize, count: usize) {
        const SIZE: Vec3 = [0.25, 0.25, 0.5];
        let group = self.maker.group(name);
        for row in 0..rows {
            let odd = row % 2 == 1;
            // Half bricks close the ends of every other row. Without them, the brick above would
            // lie on its edge and tip over.
            let end = 0.5 * (count - 1) as f32;
            let whole = (0..count - usize::from(odd)).map(|k| {
                let z = k as f32 - end + if odd { 0.5 } else { 0.0 };
                (z * (SIZE[2] + 0.004), SIZE[2])
            });
            let edge = end * (SIZE[2] + 0.004) + 0.25 * SIZE[2];
            let halves = [-edge, edge].map(|z| (z, 0.5 * SIZE[2]));
            let halves = halves.into_iter().filter(|_| odd);
            for (k, (z, length)) in whole.chain(halves).enumerate() {
                let shade = 0.82 + 0.045 * ((row * 7 + k * 3) % 5) as f32;
                let material = Material {
                    color: Color([208.0, 116.0, 85.0].map(|c| (c * shade) as u8)),
                    ..textured("concrete")
                };
                let place = [0.0, (row as f32 + 0.5) * SIZE[1], z];
                let size = [SIZE[0], SIZE[1], length];
                let stuff = Stuff(material, 6.0 * length, 0.7);
                let brick = self.body("Brick", Kind::Box { size }, add(at, place), stuff);
                self.under(group, &[brick]);
            }
        }
    }
}

fn rgb(hex: u32) -> Color {
    Color::of(hex)
}

fn finish(id: &str) -> Material {
    let mut material = Material::default();
    set_finish(&mut material, &json!(id)).expect("one of the finishes");
    material
}

fn tinted(id: &str, color: u32) -> Material {
    Material {
        color: rgb(color),
        ..textured(id)
    }
}

/// Less contrast, because a floor should not draw attention away from what stands on it.
fn calm(recipe: &mut Recipe) {
    recipe.contrast *= 0.5;
    let Some((first, others)) = recipe.colors.split_first_mut() else {
        return;
    };
    let Some(Color(main)) = Color::parse(first) else {
        return;
    };
    for other in others {
        if let Some(Color(color)) = Color::parse(other) {
            let near = |k: usize| ((2 * u16::from(main[k]) + u16::from(color[k])) / 3) as u8;
            *other = Color([0, 1, 2].map(near)).hex();
        }
    }
}

fn varnished(color: [u8; 3]) -> Material {
    Material {
        coat: 0.8,
        ..plain(color, 0.3)
    }
}

fn cube(side: f32) -> Kind {
    Kind::Box { size: [side; 3] }
}

const DARK: [u8; 3] = [0x3a, 0x40, 0x4e];

fn sandbox(s: &mut Set<'_>) {
    s.body(
        "Cube",
        cube(1.0),
        [0.0, 0.5, 0.0],
        Stuff(plain(PALETTE[0], 0.45), 1.0, 0.5),
    );
    s.camera([3.4, 2.4, 4.4], [0.0, 0.5, 0.0]);
}

fn cut_lab(s: &mut Set<'_>) {
    s.sky("workshop", 1.0, 30.0);
    s.floor(tinted("concrete", 0xb8bdc6), 0.4);
    let gear = Kind::Gear {
        radius: 0.5,
        hole: 0.14,
        thickness: 0.24,
        teeth: 14,
    };
    let arch = Kind::Arch {
        size: [0.9, 0.8, 0.4],
        thickness: 0.2,
    };
    let shapes = [
        (
            "Marble ball",
            Kind::Sphere { radius: 0.45 },
            textured("marble"),
            0.45,
        ),
        (
            "Ring",
            Kind::Torus {
                radius: 0.42,
                tube: 0.16,
            },
            finish("lacquer"),
            0.16,
        ),
        (
            "Log",
            Kind::Cylinder {
                radius: 0.32,
                height: 0.9,
            },
            textured("wood"),
            0.45,
        ),
        ("Gear", gear, textured("brushed-metal"), 0.12),
        (
            "Cone",
            Kind::Cone {
                radius: 0.45,
                height: 0.9,
            },
            tinted("hexagons", 0xffd9a0),
            0.45,
        ),
        ("Clay arch", arch, finish("clay"), 0.4),
    ];
    for (k, (name, kind, material, half)) in shapes.into_iter().enumerate() {
        let at = [1.5 * (k % 3) as f32 - 1.5, 0.0, 1.6 * (k / 3) as f32 - 1.6];
        let post = Kind::Cylinder {
            radius: 0.55,
            height: 0.3,
        };
        s.fixed("Post", post, add(at, [0.0, 0.15, 0.0]), plain(DARK, 0.6));
        s.body(
            name,
            kind,
            add(at, [0.0, 0.31 + half, 0.0]),
            Stuff(material, 4.0, 0.7),
        );
    }
    let block = Kind::Box {
        size: [1.0, 0.7, 0.6],
    };
    s.body(
        "Block with slits",
        block,
        [0.0, 0.36, 1.5],
        Stuff(finish("plastic"), 4.0, 0.7),
    );
    s.lamp(
        "Spot light",
        Lamp::Spot,
        [2.5, 4.5, 3.0],
        [0.0, 0.4, 0.0],
        (0xfff1dd, 90.0),
    );
    s.camera([3.6, 3.4, 5.2], [0.0, 0.6, 0.0]);
}

fn shatter(s: &mut Set<'_>) {
    s.sky("sunset", 1.0, 25.0);
    s.floor(tinted("tiles", 0xc4ab8c), 0.5);
    let frame = s.maker.group("Frame");
    let mut parts: Vec<u32> = [-1.29, 1.29]
        .map(|z| {
            let post = Kind::Box {
                size: [0.18, 2.1, 0.18],
            };
            s.fixed("Post", post, [0.0, 1.05, z], plain(DARK, 0.5))
        })
        .into();
    for (y, name) in [(0.09, "Sill"), (2.19, "Lintel")] {
        let bar = Kind::Box {
            size: [0.18, 0.18, 2.76],
        };
        parts.push(s.fixed(name, bar, [0.0, y, 0.0], plain(DARK, 0.5)));
    }
    s.under(frame, &parts);
    let pane = Kind::Box {
        size: [0.05, 1.9, 2.38],
    };
    let pane = s.fixed("Glass", pane, [0.0, 1.14, 0.0], finish("glass"));
    s.fragile(pane, 14.0, 1.0, 26);

    let column = Kind::Cylinder {
        radius: 0.3,
        height: 1.9,
    };
    let column = s.body(
        "Column",
        column,
        [2.0, 0.95, 0.0],
        Stuff(textured("marble"), 60.0, 0.6),
    );
    s.fragile(column, 60.0, 2.0, 18);
    let ball = s.body(
        "Steel ball",
        Kind::Sphere { radius: 0.28 },
        [-4.2, 1.2, 0.05],
        Stuff(finish("steel"), 40.0, 0.4),
    );
    s.maker
        .change(ball, |n| n.physics.velocity = [13.0, 1.4, 0.0]);

    let ring = Kind::Torus {
        radius: 0.3,
        tube: 0.12,
    };
    let pots = [
        ("Clay ball", Kind::Sphere { radius: 0.34 }, "clay", 2.6, 3.0),
        ("Clay ring", ring, "lacquer", 3.6, 3.0),
        ("Steel cube", cube(0.5), "steel", 3.1, 30.0),
    ];
    for (k, (name, kind, material, height, strength)) in pots.into_iter().enumerate() {
        let at = [1.5 * k as f32 - 1.5, height, 2.3];
        let pot = s.body(name, kind, at, Stuff(finish(material), 4.0, 0.6));
        s.fragile(pot, 4.0, strength, 14);
    }
    s.camera([5.6, 3.1, 7.0], [0.2, 1.0, 0.5]);
}

/// Everything that drives here follows a path, also the camera.
fn railway(s: &mut Set<'_>) {
    const GAUGE: f32 = 0.36;
    s.sky("sunset", 1.0, -70.0);
    s.floor(tinted("ground", 0xb9b39a), 0.6);
    let bends = [
        [-3.4, 0.0, -2.2],
        [-0.6, 0.0, -2.9],
        [2.9, 0.0, -2.4],
        [4.0, 0.0, 0.2],
        [2.6, 0.0, 2.3],
        [0.2, 0.0, 1.0],
        [-2.2, 0.0, 2.6],
        [-4.3, 0.0, 0.6],
    ];
    let track = s.path("Track", &bends.map(|[x, _, z]| [x, 0.07, z]), true);
    let route = route::route(&bends, Curve::Smooth, true);
    let bed = s.maker.group("Sleepers");
    let count = (route.length() / 0.42).round() as usize;
    let mut parts = Vec::new();
    for k in 0..count {
        let place = route::place(&route, route.length() * k as f32 / count as f32);
        let sleeper = Kind::Box {
            size: [2.2 * GAUGE, 0.06, 0.14],
        };
        let [x, _, z] = place.at;
        let id = s.fixed(
            "Sleeper",
            sleeper,
            [x, 0.03, z],
            plain([0x5a, 0x42, 0x33], 0.9),
        );
        s.maker.change(id, |n| n.transform.set_turn(place.q));
        parts.push(id);
    }
    s.under(bed, &parts);

    let engine = s.maker.group("Engine");
    let red = finish("lacquer");
    let along = |size: Vec3| Kind::Box { size };
    let mut parts = vec![
        s.fixed(
            "Chassis",
            along([0.5, 0.12, 1.3]),
            [0.0, 0.16, 0.0],
            plain(DARK, 0.5),
        ),
        s.fixed(
            "Cab",
            along([0.5, 0.5, 0.4]),
            [0.0, 0.47, -0.42],
            red.clone(),
        ),
        s.fixed(
            "Roof",
            along([0.6, 0.05, 0.52]),
            [0.0, 0.745, -0.42],
            plain(DARK, 0.5),
        ),
    ];
    let boiler = Kind::Capsule {
        radius: 0.19,
        height: 0.42,
    };
    let boiler = s.fixed("Boiler", boiler, [0.0, 0.42, 0.2], red);
    s.turned(boiler, [90.0, 0.0, 0.0]);
    let chimney = Kind::Cylinder {
        radius: 0.07,
        height: 0.3,
    };
    parts.extend([
        boiler,
        s.fixed("Chimney", chimney, [0.0, 0.72, 0.38], finish("copper")),
    ]);
    s.under(engine, &parts);
    s.follow(engine, track, 2.2, 0.26);
    let colors = [[0x2f, 0x6f, 0xd8], [0xf2, 0xb1, 0x34], [0x2f, 0x9e, 0x6b]];
    for (k, color) in colors.into_iter().enumerate() {
        let wagon = along([0.52, 0.42, 1.0]);
        let id = s.fixed("Wagon", wagon, [0.0, 0.3, 0.0], plain(color, 0.4));
        s.follow(id, track, 2.2, 0.26 - 1.3 * (k + 1) as f32 / route.length());
    }

    for (k, x) in [-0.62, -0.2, 0.22].into_iter().enumerate() {
        for row in 0..3 {
            let at = [x + 1.9, 0.21 + 0.42 * row as f32, 1.75 - 0.05 * k as f32];
            s.body("Crate", cube(0.4), at, Stuff(textured("wood"), 1.5, 0.5));
        }
    }
    let ball = Kind::Sphere { radius: 0.3 };
    s.body(
        "Ball",
        ball,
        [-3.3, 0.3, 1.7],
        Stuff(finish("ceramic"), 2.0, 0.4),
    );

    let round = |radius: f32, height: f32| {
        [0, 1, 2, 3, 4, 5, 6, 7].map(|k| {
            let (sin, cos) = (std::f32::consts::FRAC_PI_4 * k as f32).sin_cos();
            [radius * cos, height, radius * sin]
        })
    };
    let flight = s.path("Flight of the lantern", &round(1.6, 1.5), true);
    let lamp = s.maker.add("Lantern", Kind::lamp(Lamp::Point), |n| {
        if let Kind::Light {
            intensity, color, ..
        } = &mut n.kind
        {
            (*intensity, *color) = (14.0, Color([0xff, 0xb8, 0x6b]));
        }
    });
    s.follow(lamp, flight, -0.8, 0.0);
    let orbit = s.path("Way of the camera", &round(8.6, 4.6), true);
    s.camera([8.6, 4.6, 0.0], [0.0, 0.3, 0.0]);
    if let Some(camera) = s.maker.made.last().copied() {
        s.follow(camera, orbit, 0.7, 0.13);
    }
    for path in [flight, orbit] {
        s.maker.change(path, |n| n.visible = false);
    }
}

/// A motor turns a wheel, and a rod moves the block to and fro.
fn wear_track(s: &mut Set<'_>) {
    const AXLE: Vec3 = [-1.7, 0.75, 0.0];
    const CRANK: f32 = 0.45;
    const ROD: f32 = 1.5;
    const TRACK: f32 = 0.3;
    s.sky("workshop", 0.9, 0.0);
    s.floor(tinted("tiles", 0x9aa3b2), 0.5);
    let machine = s.maker.group("Machine");
    let painted = |color: [u8; 3]| Material {
        coat: 0.4,
        ..plain(color, 0.4)
    };

    let bed = Kind::Box {
        size: [2.6, TRACK, 0.9],
    };
    let track = s.fixed(
        "Track",
        bed,
        [0.35, 0.5 * TRACK, 0.0],
        painted([0x2f, 0x6f, 0xd8]),
    );
    let rail = Kind::Box {
        size: [2.6, 0.16, 0.06],
    };
    let rails =
        [-0.42, 0.42].map(|z| s.fixed("Rail", rail.clone(), [0.35, TRACK + 0.08, z], steel()));
    let block_at = [AXLE[0] + CRANK + ROD, TRACK + 0.2, 0.0];
    let size = [0.7, 0.4, 0.74];
    let red = Stuff(painted([0xd8, 0x2f, 0x2f]), 14.0, 0.5);
    let block = s.body("Painted block", Kind::Box { size }, block_at, red);
    for id in [track, block] {
        s.maker.change(id, |n| {
            n.uv = uv_for_wear(&n.uv);
            n.physics.wear = true;
            n.physics.wear_rate = 4.0;
        });
    }

    let post = Kind::Box {
        size: [0.3, 1.1, 0.3],
    };
    let stand = s.fixed("Stand", post, [AXLE[0], 0.55, -0.72], plain(DARK, 0.6));
    let gear = Kind::Gear {
        radius: 0.62,
        hole: 0.1,
        thickness: 0.12,
        teeth: 24,
    };
    let wheel = s.body(
        "Wheel",
        gear,
        add(AXLE, [0.0, 0.0, -0.48]),
        Stuff(steel(), 6.0, 0.4),
    );
    s.turned(wheel, [90.0, 0.0, 0.0]);
    let drop = block_at[1] - AXLE[1];
    let middle = [AXLE[0] + CRANK + 0.5 * ROD, AXLE[1] + 0.5 * drop, 0.0];
    let bar = Kind::Box {
        size: [ROD, 0.1, 0.08],
    };
    let rod = s.body("Rod", bar, middle, Stuff(finish("copper"), 1.0, 0.3));
    s.turned(rod, [0.0, 0.0, drop.atan2(ROD).to_degrees()]);
    for id in [wheel, rod] {
        s.maker.change(id, |n| n.physics.collides = Collides::None);
    }

    let axle = add(AXLE, [0.0, 0.0, -0.55]);
    let motor = s
        .maker
        .joint(Joined::Motor, [stand, wheel], axle, Some(machine));
    s.maker.change(motor, |n| {
        if let Kind::Joint { speed, torque, .. } = &mut n.kind {
            (*speed, *torque) = (200.0, 400.0);
        }
    });
    let pin = [AXLE[0] + CRANK, AXLE[1], 0.0];
    s.maker
        .joint(Joined::Hinge, [wheel, rod], pin, Some(machine));
    s.maker
        .joint(Joined::Hinge, [rod, block], block_at, Some(machine));
    s.under(
        machine,
        &[track, rails[0], rails[1], block, stand, wheel, rod],
    );
    s.sign(track, [0.35, 0.15, 0.45], Z, Y, ("hazard-stripes", 0.26));
    s.lamp(
        "Spot light",
        Lamp::Spot,
        [1.5, 3.6, 2.6],
        [0.3, 0.3, 0.0],
        (0xfff1dd, 70.0),
    );
    s.camera([2.4, 2.3, 3.2], [-0.2, 0.5, 0.0]);
}

fn materials(s: &mut Set<'_>) {
    s.floor(tinted("concrete", 0x8f96a3), 0.35);
    let finishes = [
        "gold", "copper", "steel", "lacquer", "ceramic", "rubber", "glass", "glowing",
    ];
    let textures = [
        "wood",
        "marble",
        "rust",
        "leather",
        "fabric",
        "hexagons",
        "camouflage",
        "checker",
    ];
    for (row, names) in [finishes, textures].into_iter().enumerate() {
        for (k, name) in names.into_iter().enumerate() {
            let at = [
                0.95 * (k as f32 - 3.5),
                0.0,
                if row == 0 { 0.6 } else { -0.7 },
            ];
            let height = if row == 0 { 0.25 } else { 0.75 };
            let post = Kind::Cylinder {
                radius: 0.3,
                height,
            };
            let foot = add(at, [0.0, 0.5 * height, 0.0]);
            s.fixed("Post", post, foot, plain([0x2c, 0x31, 0x3c], 0.35));
            let material = if row == 0 {
                finish(name)
            } else {
                textured(name)
            };
            let label = [&name[..1].to_uppercase(), &name[1..]].concat();
            let ball = Kind::Sphere { radius: 0.36 };
            let id = s.fixed(&label, ball, add(at, [0.0, height + 0.35, 0.0]), material);
            s.maker.change(id, |n| n.uv.repeat = 1.5);
        }
    }
    let size = [8.6, 3.0, 0.2];
    let wall = s.fixed(
        "Wall",
        Kind::Box { size },
        [0.0, 1.5, -1.9],
        textured("brick"),
    );
    s.maker.change(wall, |n| {
        n.uv = Uv {
            method: UvMethod::Box,
            repeat: 0.8,
            ..n.uv
        };
    });
    s.sign(wall, [0.0, 2.3, -1.8], Z, Y, ("logo", 1.1));
    s.lamp(
        "Warm light",
        Lamp::Point,
        [-3.0, 2.6, 1.6],
        [0.0; 3],
        (0xffb066, 26.0),
    );
    s.lamp(
        "Cool light",
        Lamp::Point,
        [3.0, 2.6, 1.6],
        [0.0; 3],
        (0x66b8ff, 26.0),
    );
    s.camera([0.0, 2.2, 7.4], [0.0, 0.95, 0.0]);
}

fn wrecking_ball(s: &mut Set<'_>) {
    const TOP: f32 = 3.7;
    s.sky("sunset", 1.0, 120.0);
    s.floor(tinted("concrete", 0xa8a196), 0.3);
    let frame = s.maker.group("Frame");
    let yellow = plain([0xf2, 0xb6, 0x32], 0.45);
    let mut parts: Vec<u32> = [-1.9, 1.9]
        .map(|z| {
            let post = Kind::Box {
                size: [0.22, 3.8, 0.22],
            };
            s.fixed("Post", post, [0.0, 1.9, z], yellow.clone())
        })
        .into();
    let beam = Kind::Box {
        size: [0.26, 0.26, 4.02],
    };
    parts.push(s.fixed("Beam", beam, [0.0, TOP + 0.16, 0.0], yellow));
    s.under(frame, &parts);

    let made = catalog::add(
        s.maker.doc,
        s.store,
        "pendulum",
        [0.0; 3],
        Some("Wrecking ball"),
    );
    let ids = made.unwrap_or_default();
    // The menu puts things on the floor, and this one hangs from the beam.
    let chain = |n: &&u32| {
        s.maker
            .doc
            .node(**n)
            .is_some_and(|n| matches!(n.kind, Kind::Rope { .. }))
    };
    let chain = ids.iter().find(chain).and_then(|id| s.maker.doc.node(*id));
    let lift = TOP - chain.map_or(TOP, |n| n.transform.position[1]);
    for id in ids {
        s.maker.change(id, |n| {
            n.transform.position[1] += lift;
            if matches!(n.kind, Kind::Sphere { .. }) {
                n.physics.mass = 90.0;
            }
        });
    }
    s.bricks("Wall", [1.0, 0.0, 0.0], 8, 6);
    s.bricks("Wall behind", [2.6, 0.0, 0.0], 5, 5);
    s.camera([5.4, 3.0, 6.6], [0.6, 1.4, 0.0]);
}

fn dominoes(s: &mut Set<'_>) {
    const COUNT: usize = 60;
    /// How much the spiral widens per radian.
    const GROW: f32 = 0.16;
    s.sky("day", 1.0, 200.0);
    s.floor(tinted("wood", 0xf0dcc0), 0.35);
    let group = s.maker.group("Spiral");
    let mut angle = 0.0_f32;
    for k in 0..COUNT {
        let (sin, cos) = angle.sin_cos();
        let radius = 0.9 + GROW * angle;
        let yaw = -(GROW * sin + radius * cos).atan2(GROW * cos - radius * sin);
        let kind = Kind::Box {
            size: [0.07, 0.6, 0.3],
        };
        let paint = varnished(PALETTE[k * PALETTE.len() / COUNT]);
        let id = s.body(
            "Domino",
            kind,
            [radius * cos, 0.3, radius * sin],
            Stuff(paint, 0.4, 0.4),
        );
        s.maker.change(id, |n| {
            n.parent = Some(group);
            let lean = if k == 0 { -0.27 } else { 0.0 };
            n.transform.set_turn(mul(about(Y, yaw), about(Z, lean)));
        });
        angle += 0.3 / radius;
    }
    s.camera([0.0, 6.2, 5.6], [0.0, 0.0, 0.3]);
}

fn gpu_rain(s: &mut Set<'_>) {
    s.sky("day", 1.0, 60.0);
    let group = s.maker.group("Rain");
    for i in 0..512 {
        let layer = i / 64;
        let shift = |k: usize| (k as f32 - 3.5) * 0.52 + 0.04 * (layer % 2) as f32;
        let at = [shift(i % 8), 1.0 + layer as f32 * 0.57, shift(i / 8 % 8)];
        let (name, kind, color) = if (i + i / 8 + layer) % 2 == 0 {
            ("Ball", Kind::Sphere { radius: 0.22 }, [232, 146, 50])
        } else {
            ("Box", cube(0.42), [64, 143, 204])
        };
        let ball = matches!(kind, Kind::Sphere { .. });
        let id = s.body(name, kind, at, Stuff(plain(color, 0.45), 1.0, 0.6));
        if ball {
            s.maker.change(id, |n| n.physics.spin_damping = 1.0);
        }
        s.under(group, &[id]);
    }
    s.camera([8.0, 6.8, 9.0], [0.0, 2.3, 0.0]);
}

fn box_stack(s: &mut Set<'_>) {
    s.sky("day", 1.0, 60.0);
    s.floor(tinted("concrete", 0x9aa1ad), 0.35);
    let group = s.maker.group("Crates");
    for level in 0..4 {
        let count = 4 - level;
        for k in 0..count * count {
            let shift = |i: usize| 0.52 * (i as f32 - 0.5 * (count - 1) as f32);
            let at = [
                shift(k % count),
                0.25 + 0.5 * level as f32,
                shift(k / count),
            ];
            let id = s.body("Crate", cube(0.5), at, Stuff(textured("wood"), 2.0, 0.6));
            s.under(group, &[id]);
            if k / count == count - 1 {
                let kind = if (k + level) % 2 == 0 {
                    "arrow"
                } else {
                    "number"
                };
                s.sign(id, add(at, [0.0, 0.0, 0.25]), Z, Y, (kind, 0.32));
            }
        }
    }
    let ball = Kind::Sphere { radius: 0.4 };
    let ball = s.body("Striker", ball, [-6.0, 0.9, 0.3], Stuff(steel(), 30.0, 0.4));
    s.maker
        .change(ball, |n| n.physics.velocity = [11.0, 1.5, 0.0]);
    s.camera([3.8, 2.8, 5.6], [0.0, 0.8, 0.0]);
}

fn friction_ramp(s: &mut Set<'_>) {
    const TILT: f32 = -20.0;
    const MIDDLE: Vec3 = [-0.6, 1.1, 0.0];
    s.sky("day", 1.0, 40.0);
    s.floor(tinted("tiles", 0xc8cfd8), 0.5);
    let ramp = Kind::Box {
        size: [5.0, 0.2, 3.6],
    };
    let ramp = s.fixed("Ramp", ramp, MIDDLE, textured("concrete"));
    s.turned(ramp, [0.0, 0.0, TILT]);
    s.maker.change(ramp, |n| n.physics.friction = 1.0);
    let down = about(Z, TILT.to_radians());
    let on_ramp = |z: f32, height: f32| add(MIDDLE, turn(down, [-2.0, 0.1 + height, z]));
    let ice = Material {
        coat: 1.0,
        glass: 0.6,
        ..plain([0xbf, 0xe6, 0xff], 0.08)
    };
    let blocks = [
        ("Ice", ice, 0.01, -1.3),
        ("Wood", textured("wood"), 0.1, -0.45),
        ("Rubber", finish("rubber"), 1.2, 0.4),
    ];
    for (name, material, friction, z) in blocks {
        let id = s.body(
            name,
            cube(0.5),
            on_ramp(z, 0.255),
            Stuff(material, 2.0, friction),
        );
        s.turned(id, [0.0, 0.0, TILT]);
    }
    let ball = Stuff(finish("lacquer"), 2.0, 0.6);
    s.body(
        "Ball",
        Kind::Sphere { radius: 0.28 },
        on_ramp(1.3, 0.285),
        ball,
    );
    let place = add(on_ramp(-1.3, 0.0), turn(down, X));
    s.sign(ramp, place, turn(down, Y), turn(down, X), ("arrow", 0.5));
    s.camera([4.2, 3.0, 5.8], [-0.2, 0.7, 0.0]);
}

fn cloth(s: &mut Set<'_>) {
    s.sky("sunset", 0.9, 0.0);
    s.floor(tinted("wood", 0xe8d3b5), 0.35);
    for x in [-2.75, -0.25] {
        s.fixed(
            "Post",
            Kind::Box {
                size: [0.1, 2.5, 0.1],
            },
            [x, 1.25, -1.0],
            steel(),
        );
    }
    s.fixed(
        "Bar",
        Kind::Box {
            size: [2.6, 0.08, 0.08],
        },
        [-1.5, 2.5, -1.0],
        steel(),
    );
    // Held at its upper edge, and close to hanging down.
    let fabric = Stuff(textured("fabric"), 60_000.0, 400.0);
    let curtain = s.sheet("Curtain", 2.0, Pins::Edge, [-1.5, 1.5, -0.7], fabric);
    s.turned(curtain, [75.0, 0.0, 0.0]);
    let net = Stuff(plain(PALETTE[4], 0.6), 400_000.0, 400.0);
    s.sheet("Hammock", 1.8, Pins::Corners, [1.5, 1.4, -0.4], net);
    for (x, z) in [(0.55, -1.35), (2.45, -1.35), (0.55, 0.55), (2.45, 0.55)] {
        s.fixed(
            "Post",
            Kind::Cylinder {
                radius: 0.05,
                height: 1.4,
            },
            [x, 0.7, z],
            steel(),
        );
    }
    let ball = Stuff(finish("lacquer"), 1.0, 0.5);
    s.body(
        "Ball",
        Kind::Sphere { radius: 0.25 },
        [1.5, 1.9, -0.4],
        ball,
    );
    s.maker.add(
        "Jelly",
        Kind::Box {
            size: [0.8, 0.5, 0.6],
        },
        |n| {
            n.transform.position = [0.0, 0.26, 1.2];
            n.material = varnished(PALETTE[2]);
            n.physics.motion = Motion::Soft;
        },
    );
    s.camera([2.6, 2.3, 5.4], [0.0, 1.0, 0.0]);
}

fn soft_drop(s: &mut Set<'_>) {
    s.sky("studio", 1.0, 90.0);
    s.floor(tinted("concrete", 0x8d95a5), 0.35);
    let stairs = Kind::Stairs {
        size: [2.4, 1.2, 2.6],
        steps: 4,
    };
    s.fixed("Stairs", stairs, [0.0, 0.6, -0.4], textured("concrete"));
    let bodies = [
        (
            "Ring",
            Kind::Torus {
                radius: 0.38,
                tube: 0.15,
            },
            [-0.5, 2.0, 0.3],
            2,
        ),
        (
            "Bracket",
            Kind::Bracket {
                size: [0.7; 3],
                thickness: 0.2,
            },
            [0.5, 2.2, -0.9],
            1,
        ),
        ("Ball", Kind::Sphere { radius: 0.34 }, [0.6, 3.0, 0.2], 6),
        (
            "Block",
            Kind::Box {
                size: [0.6, 0.45, 0.6],
            },
            [-0.6, 3.2, -0.8],
            5,
        ),
    ];
    for (name, kind, at, color) in bodies {
        s.maker.add(name, kind, |n| {
            n.transform.position = at;
            n.transform.rotation = [20.0, 30.0, 10.0];
            n.material = varnished(PALETTE[color]);
            n.physics.motion = Motion::Soft;
            n.soft.young = 60_000.0;
        });
    }
    s.camera([3.6, 2.8, 4.6], [0.0, 0.8, 0.0]);
}

/// Glass without a bend, because the two sides of a thin pane undo each other's.
fn pane() -> Material {
    Material {
        opacity: 0.12,
        glass: 0.9,
        ior: 1.0,
        ..plain([0xf2, 0xfa, 0xff], 0.05)
    }
}

/// The same block of six liquids, and the same ball on top.
fn liquids(s: &mut Set<'_>) {
    s.sky("workshop", 1.0, 30.0);
    s.floor(tinted("tiles", 0xb9c0c9), 0.5);
    // Six lanes on a slope: what runs, what creeps, and what stays.
    const TILT: f32 = 22.0;
    const WIDE: f32 = 0.56;
    const LONG: f32 = 2.7;
    let turn = about(X, TILT.to_radians());
    let on_slope = |p: Vec3| add([0.0, 0.85, 0.0], crate::viewport::math::turn(turn, p));
    let board = s.maker.group("Slope");
    // Clear water shows only by what it bends.
    let squares = Material {
        coat: 0.8,
        ..tinted("checker", 0xd3dbe6)
    };
    let wide = 6.0 * WIDE + 0.06;
    let mut parts = vec![("Board", [wide, 0.08, LONG], [0.0, -0.04, 0.0], squares)];
    for k in 0..7 {
        let x = WIDE * (k as f32 - 3.0);
        parts.push(("Wall", [0.03, 0.2, LONG], [x, 0.1, 0.0], textured("wood")));
    }
    let end = [0.0, 0.1, 0.5 * LONG - 0.015];
    parts.push(("End", [wide, 0.2, 0.03], end, textured("wood")));
    for (name, size, at, material) in parts {
        let id = s.fixed(name, Kind::Box { size }, on_slope(at), material);
        s.turned(id, [TILT, 0.0, 0.0]);
        s.under(board, &[id]);
    }
    let kinds = ["water", "honey", "ketchup", "starch", "toothpaste", "lava"];
    for (k, name) in kinds.into_iter().enumerate() {
        let x = WIDE * (k as f32 - 2.5);
        let label = super::liquid::NAMES.iter().find(|n| n.0 == name);
        let label = label.map_or(name, |n| n.1);
        let at = on_slope([x, 0.27, 0.35 - 0.5 * LONG]);
        s.liquid(label, name, [9, 9, 9], 0.045, at);
    }
    s.camera([0.0, 2.9, 4.1], [0.0, 0.62, 0.1]);
}

/// A terrain that nothing moves. Its size is that of a model on a table, or of a real mountain.
fn land(s: &mut Set<'_>, land: Land, size: Vec3, seed: u32) -> u32 {
    let mut kind = land::usual(land);
    if let Kind::Terrain {
        size: own,
        seed: from,
        cells,
        ..
    } = &mut kind
    {
        (*own, *from, *cells) = (size, seed, 160);
    }
    let id = s.fixed("Land", kind, [0.0; 3], plain([0xff; 3], 0.95));
    s.maker.change(id, |n| n.physics.friction = 0.8);
    id
}

fn canyon_river(s: &mut Set<'_>) {
    const SLOPE: f32 = 6.0;
    s.sky("sunset", 1.0, 200.0);
    s.floor(tinted("concrete", 0x8c8f96), 0.2);
    let long = 14.0;
    let canyon = land(s, Land::Canyon, [9.0, 2.6, long], 3);
    let raised = 0.5 * long * SLOPE.to_radians().sin();
    s.turned(canyon, [SLOPE, 0.0, 0.0]);
    s.maker
        .change(canyon, |n| n.transform.position = [0.0, raised, 0.0]);
    let dam = Kind::Box {
        size: [9.0, 3.2, 0.3],
    };
    let at = [0.0, 1.6 + raised, -0.5 * long - 0.1];
    let dam = s.fixed("Dam", dam, at, textured("concrete"));
    s.turned(dam, [SLOPE, 0.0, 0.0]);
    s.liquid(
        "Water",
        "water",
        [13, 13, 20],
        0.13,
        [0.0, raised + 1.6, 1.45 - 0.5 * long],
    );
    for k in 0..4 {
        let at = [
            0.25 * (k % 2) as f32 - 0.1,
            raised + 1.3 - 0.12 * k as f32,
            -2.2 + 1.1 * k as f32,
        ];
        let wood = Stuff(textured("wood"), 0.3_f32.powi(3) * 450.0, 0.4);
        s.body("Crate", cube(0.3), at, wood);
    }
    s.camera([5.4, 6.6, 10.4], [0.0, 1.1, 0.4]);
}

fn volcano(s: &mut Set<'_>) {
    s.sky("sunset", 0.55, 120.0);
    s.floor(tinted("concrete", 0x4a4644), 0.2);
    let size = [12.0, 3.8, 12.0];
    land(s, Land::Volcano, size, 5);
    s.liquid("Lava", "lava", [15, 9, 15], 0.1, [0.0, 4.3, 0.0]);
    s.camera([3.4, 5.6, 10.2], [0.0, 1.9, 1.0]);
}

fn excavation(s: &mut Set<'_>) {
    s.sky("day", 1.0, 60.0);
    let id = land(s, Land::Flat, [12.0, 1.5, 9.0], 0);
    s.maker.change(id, |n| {
        if let Kind::Terrain { cells, cover, .. } = &mut n.kind {
            (*cells, *cover) = (64, Cover::Desert);
        }
    });
    for i in -2_i32..=2 {
        let at = [1.6 * i as f32, 2.0 + 0.6 * i.abs() as f32, 0.0];
        let ball = Stuff(tinted("metal", 0x2478bb), 4.0, 0.5);
        s.body("Ball", Kind::Sphere { radius: 0.4 }, at, ball);
    }
    s.camera([4.0, 7.5, 10.0], [0.0, 1.4, 0.0]);
}

fn landslide(s: &mut Set<'_>) {
    s.sky("day", 1.0, 60.0);
    s.floor(tinted("concrete", 0x9aa1ad), 0.2);
    let peak = land(s, Land::Island, [24.0, 8.0, 24.0], 4);
    s.maker.change(peak, |n| {
        if let Kind::Terrain { rain, cover, .. } = &mut n.kind {
            (*rain, *cover) = (0.8, Cover::Snow);
        }
    });
    let rocks = s.maker.group("Boulders");
    for k in 0..36_u32 {
        // Spread evenly without a pattern: each step turns by the golden angle.
        let angle = 2.399_963 * k as f32;
        let far = 0.55 * (k as f32).sqrt();
        let at = [far * angle.cos(), 8.6 + 0.12 * k as f32, far * angle.sin()];
        let side = 0.34 + 0.05 * (k % 7) as f32;
        let kind = match k % 3 {
            0 => Kind::Sphere { radius: 0.6 * side },
            1 => Kind::Box {
                size: [side, 0.8 * side, 1.2 * side],
            },
            _ => Kind::Capsule {
                radius: 0.45 * side,
                height: 0.5 * side,
            },
        };
        let stone = Stuff(tinted("concrete", 0xe0d8cc), 2600.0 * side.powi(3), 0.7);
        let id = s.body("Boulder", kind, at, stone);
        s.under(rocks, &[id]);
    }
    s.camera([13.0, 12.5, 21.0], [0.0, 2.6, 0.0]);
}

fn water(s: &mut Set<'_>) {
    s.sky("day", 1.0, 20.0);
    s.floor(tinted("tiles", 0xaebccb), 0.5);
    let glass = pane();
    let tank = s.maker.group("Tank");
    // A frame, because clear glass can hardly be seen.
    let steel = plain([0x2c, 0x33, 0x3d], 0.35);
    let bars = [
        ([1.32, 0.52, 0.64], [0.07, 1.04, 0.07]),
        ([1.32, 0.52, -0.64], [0.07, 1.04, 0.07]),
        ([-1.32, 0.52, 0.64], [0.07, 1.04, 0.07]),
        ([-1.32, 0.52, -0.64], [0.07, 1.04, 0.07]),
        ([0.0, 0.025, 0.64], [2.57, 0.05, 0.07]),
        ([0.0, 0.025, -0.64], [2.57, 0.05, 0.07]),
        ([1.32, 0.025, 0.0], [0.07, 0.05, 1.21]),
        ([-1.32, 0.025, 0.0], [0.07, 0.05, 1.21]),
    ];
    let bars = bars.map(|(at, size)| s.fixed("Frame", Kind::Box { size }, at, steel.clone()));
    s.under(tank, &bars);
    let sides = [
        ([1.32, 0.5, 0.0], [0.04, 1.0, 1.24]),
        ([-1.32, 0.5, 0.0], [0.04, 1.0, 1.24]),
        ([0.0, 0.5, 0.64], [2.68, 1.0, 0.04]),
        ([0.0, 0.5, -0.64], [2.68, 1.0, 0.04]),
    ];
    let sides = sides.map(|(at, size)| s.fixed("Glass", Kind::Box { size }, at, glass.clone()));
    s.under(tank, &sides);
    s.liquid("Water", "water", [16, 12, 15], 0.075, [-0.66, 0.48, 0.0]);
    for (k, x) in [0.35, 0.75, 1.1].into_iter().enumerate() {
        let side = 0.26_f32;
        let at = [x, 0.14, 0.3 * (k as f32 - 1.0)];
        let wood = Stuff(textured("wood"), 350.0 * side.powi(3), 0.4);
        s.body("Crate", cube(side), at, wood);
    }
    let fabric = Stuff(textured("fabric"), 60_000.0, 400.0);
    let curtain = s.sheet("Curtain", 1.4, Pins::Edge, [2.6, 1.5, -0.3], fabric);
    s.turned(curtain, [40.0, 0.0, 0.0]);
    s.camera([2.6, 2.2, 4.4], [0.4, 0.6, 0.0]);
}

fn springs(s: &mut Set<'_>) {
    s.sky("overcast", 1.1, 0.0);
    s.maker.doc.world.use_solver("xpbd");
    s.maker.doc.world.flat = true;
    let beam = Kind::Box {
        size: [6.4, 0.14, 0.3],
    };
    s.fixed("Beam", beam, [0.0, 3.4, 0.0], textured("wood"));
    let spring = |length: f32, stiffness: f32, bob: f32| Kind::Spring {
        length,
        stiffness,
        damping: 0.6,
        bob,
        snapped: false,
    };
    let rope = |style: RopeStyle, segments: u32, radius: f32| Kind::Rope {
        style,
        segments,
        length: 2.3,
        radius,
        hangs: true,
        snapped: Vec::new(),
    };
    let hemp = plain([0xc9, 0xa2, 0x6b], 0.9);
    let hanging = [
        (
            "Soft spring",
            spring(1.5, 42.0, 0.3),
            -2.6,
            14.0,
            plain(PALETTE[2], 0.4),
        ),
        (
            "Stiff spring",
            spring(1.2, 160.0, 0.24),
            -1.4,
            0.0,
            plain(PALETTE[0], 0.4),
        ),
        (
            "Rod",
            rope(RopeStyle::Rod, 6, 0.08),
            0.0,
            25.0,
            plain(PALETTE[1], 0.4),
        ),
        (
            "Chain",
            rope(RopeStyle::Chain, 14, 0.035),
            1.2,
            30.0,
            steel(),
        ),
        ("Rope", rope(RopeStyle::Rope, 18, 0.035), 2.4, -30.0, hemp),
    ];
    for (name, kind, x, lean, material) in hanging {
        let id = s.body(name, kind, [x, 3.3, 0.0], Stuff(material, 2.0, 0.5));
        s.turned(id, [0.0, 0.0, lean]);
    }
    s.maker.add(
        "Jelly",
        Kind::Box {
            size: [1.2, 0.6, 0.3],
        },
        |n| {
            n.transform.position = [0.6, 0.32, 0.0];
            n.material = varnished(PALETTE[4]);
            n.physics.motion = Motion::Soft;
        },
    );
    s.camera([0.0, 1.9, 7.6], [0.0, 1.7, 0.0]);
}

fn robot_props(s: &mut Set<'_>) {
    s.sky("workshop", 1.0, 0.0);
    s.floor(tinted("concrete", 0x9aa1ad), 0.35);
    let at = [0.93, 0.24, 0.37];
    let id = s.body(
        "Steel crate",
        cube(0.48),
        at,
        Stuff(finish("steel"), 1.2, 0.5),
    );
    s.maker.change(id, |n| n.physics.magnet = Magnetic::Iron);
    s.sign(id, add(at, [0.0, 0.0, 0.24]), Z, Y, ("number", 0.3));
    let size = [0.64, 0.36, 0.64];
    let tiles = tinted("hexagons", 0xb8c4ff);
    s.fixed("Pedestal", Kind::Box { size }, [0.55, 0.18, -0.95], tiles);
    s.lamp(
        "Spot light",
        Lamp::Spot,
        [2.2, 3.6, 2.2],
        [0.3, 0.8, 0.0],
        (0xfff7e6, 60.0),
    );
    s.camera([2.9, 1.9, 3.4], [0.3, 0.8, 0.0]);
}

fn figure(s: &mut Set<'_>) {
    s.sky("neon", 1.0, 0.0);
    s.floor(tinted("tiles", 0x6d7488), 0.5);
    let figure = Kind::Figure {
        arm: 0.65,
        leg: 0.6,
        stiffness: 46.0,
    };
    s.maker.add("Figure", figure, |n| {
        n.transform.position = [0.0, 1.32, 0.0];
        n.material = plain(PALETTE[5], 0.4);
        n.physics.motion = Motion::Kinematic;
    });
    let balls = [
        (-0.95, "lacquer"),
        (0.95, "gold"),
        (-1.45, "ceramic"),
        (1.45, "copper"),
    ];
    for (x, name) in balls {
        let ball = Kind::Sphere { radius: 0.2 };
        s.body("Ball", ball, [x, 0.2, 0.0], Stuff(finish(name), 0.6, 0.5));
    }
    for (x, height, texture) in [(-2.4, 1.4, "wood"), (2.4, 1.8, "brick")] {
        let size = [0.6, height, 0.6];
        s.fixed(
            "Pillar",
            Kind::Box { size },
            [x, 0.5 * height, -0.9],
            textured(texture),
        );
    }
    s.lamp(
        "Warm light",
        Lamp::Point,
        [2.6, 3.4, 2.6],
        [0.0; 3],
        (0xffe2b8, 36.0),
    );
    s.lamp(
        "Cyan light",
        Lamp::Point,
        [-2.6, 2.8, 1.8],
        [0.0; 3],
        (0x67e8f9, 28.0),
    );
    s.camera([2.8, 2.2, 5.0], [0.0, 1.0, 0.0]);
}

fn voxels(s: &mut Set<'_>) {
    s.sky("studio", 1.0, 45.0);
    s.floor(tinted("tiles", 0xaab2c0), 0.5);
    let solids = [
        ("Carved cube", ["subtract", "box", "cylinder"], 0, 4, -1.7),
        ("Smooth union", ["union", "torus", "cylinder"], 1, 2, 0.0),
        ("Overlap", ["intersect", "sphere", "box"], 2, 1, 1.7),
    ];
    for (name, [op, a, b], smooth, color, x) in solids {
        let kind = Kind::Voxel {
            op: op.into(),
            a: a.into(),
            b: b.into(),
            smooth,
            cell: 0.07,
        };
        let paint = Stuff(plain(PALETTE[color], 0.35), 2.0, 0.6);
        let id = s.body(name, kind, [x, 1.3, 0.0], paint);
        s.turned(id, [20.0, 30.0, 0.0]);
    }
    s.camera([3.0, 2.4, 5.0], [0.0, 0.7, 0.0]);
}

fn usd_light(s: &mut Set<'_>) {
    s.lamp(
        "Spot light",
        Lamp::Spot,
        [2.4, 4.0, 2.8],
        [0.0, 0.5, 0.0],
        (0xfff1dd, 60.0),
    );
    s.camera([3.0, 2.2, 4.2], [0.0, 0.6, 0.0]);
}
