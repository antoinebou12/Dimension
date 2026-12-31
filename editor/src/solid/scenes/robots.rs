//! Scenes in which robots draw maps.

use super::{Set, Stuff, cube, finish, tinted, varnished};
use crate::solid::catalog::{plain, textured};
use crate::solid::crew::spot;
use crate::solid::document::{Against, Chassis, Drive, Kind, Lamp, Material};
use crate::viewport::math::{Vec3, add};

const HIGH: f32 = 0.75;

impl Set<'_> {
    /// Walls from corner to corner, all the way around if they end where they begin.
    fn walls(&mut self, name: &str, corners: &[[f32; 2]], material: &Material) {
        const THICK: f32 = 0.14;
        let group = self.maker.group(name);
        for pair in corners.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let size = [
                (a[0] - b[0]).abs() + THICK,
                HIGH,
                (a[1] - b[1]).abs() + THICK,
            ];
            let at = [0.5 * (a[0] + b[0]), 0.5 * HIGH, 0.5 * (a[1] + b[1])];
            let id = self.fixed("Wall", Kind::Box { size }, at, material.clone());
            self.under(group, &[id]);
        }
    }

    fn block(&mut self, name: &str, size: Vec3, [x, z]: [f32; 2], material: Material) -> u32 {
        let at = [x, 0.5 * size[1], z];
        self.fixed(name, Kind::Box { size }, at, material)
    }

    fn tree(&mut self, [x, z]: [f32; 2]) {
        let trunk = Kind::Cylinder {
            radius: 0.09,
            height: 0.8,
        };
        let crown = Kind::Sphere { radius: 0.38 };
        let bark = plain([0x6b, 0x4c, 0x38], 0.9);
        let leaves = plain([0x4f, 0xa3, 0x55], 0.8);
        let trunk = self.fixed("Trunk", trunk, [x, 0.4, z], bark);
        let crown = self.fixed("Crown", crown, [x, 1.05, z], leaves);
        let tree = self.maker.group("Tree");
        self.under(tree, &[trunk, crown]);
    }

    fn vehicle(&mut self, name: &str, chassis: Chassis, [x, z]: [f32; 2], paint: Material) -> u32 {
        let kind = Kind::vehicle(chassis);
        let Kind::Vehicle { size, .. } = kind else {
            return 0;
        };
        let mass = if chassis == Chassis::Car { 25.0 } else { 8.0 };
        self.body(name, kind, [x, 0.5 * size[1], z], Stuff(paint, mass, 0.5))
    }

    /// Puts a sensor or a brain on a vehicle that is not turned.
    fn mount(&mut self, robot: u32, name: &str, kind: Kind, material: Material) -> u32 {
        let Some(carrier) = self.maker.doc.node(robot) else {
            return 0;
        };
        let at = carrier.transform.position;
        let Kind::Vehicle { size, .. } = carrier.kind else {
            return 0;
        };
        let place = add(at, spot(&kind, size.map(|v| 0.5 * v)));
        self.maker.add(name, kind, |n| {
            n.parent = Some(robot);
            n.transform.position = place;
            n.material = material;
        })
    }

    fn eye(&mut self, robot: u32, depth: f32) {
        let Some(at) = self.maker.doc.node(robot).map(|n| n.transform.position) else {
            return;
        };
        let camera = Kind::Camera {
            fov: 55.0,
            target: add(at, [3.0, 0.0, 0.0]),
            active: false,
            depth,
        };
        self.mount(
            robot,
            "Depth camera",
            camera,
            plain([0xff, 0xa6, 0x2b], 0.4),
        );
    }

    fn brain(&mut self, robot: u32, wrong: f32) {
        let mut kind = Kind::slam();
        if let Kind::Slam {
            wheel_error,
            method,
            ..
        } = &mut kind
        {
            (*wheel_error, *method) = (wrong, Against::Loops);
        }
        self.mount(robot, "SLAM", kind, plain([0x3d, 0x7b, 0xff], 0.6));
    }
}

fn laser() -> Material {
    plain([0x2f, 0xd3, 0xe8], 0.4)
}

/// A car drives an eight around two houses. Its wheels lie, so it needs the walls to know where it is.
pub(super) fn city(s: &mut Set<'_>) {
    s.sky("studio", 0.9, 20.0);
    s.floor(tinted("ground", 0x8e939c), 0.5);
    let brick = tinted("concrete", 0xd9cbb8);
    let outside = [
        [-7.0, -5.0],
        [7.0, -5.0],
        [7.0, 5.0],
        [-7.0, 5.0],
        [-7.0, -5.0],
    ];
    s.walls("City wall", &outside, &brick);
    let paint = |color| tinted("concrete", color);
    s.block("Red house", [4.0, 0.95, 5.6], [3.1, 0.0], paint(0xd9705c));
    s.block("Blue house", [4.0, 0.95, 5.6], [-3.1, 0.0], paint(0x6d94d6));
    s.block("Porch", [0.5, 0.8, 1.4], [5.2, -1.2], paint(0xe8dcc8));
    s.block("Shed", [0.45, 0.7, 1.1], [-5.25, 1.3], paint(0xe8dcc8));
    s.block("Kiosk", [1.3, 0.8, 0.45], [-2.4, 3.0], paint(0xf2b134));
    for at in [[6.5, -4.5], [-6.5, 4.5], [2.6, -4.6], [-4.2, -4.62]] {
        s.tree(at);
    }
    for (x, z) in [(6.55, 4.4), (6.1, 4.6), (-6.6, -4.4)] {
        let at = [x, 0.25, z];
        s.body("Crate", cube(0.5), at, Stuff(textured("wood"), 6.0, 0.7));
    }

    let way = [
        [0.0, 2.4],
        [0.0, 0.0],
        [0.0, -2.4],
        [1.3, -3.8],
        [4.4, -3.8],
        [6.0, -3.0],
        [6.0, 0.0],
        [5.9, 2.9],
        [4.4, 3.9],
        [1.3, 3.9],
        [0.0, 2.4],
        [0.0, 0.0],
        [0.0, -2.4],
        [-1.3, -3.8],
        [-4.4, -3.8],
        [-6.0, -3.0],
        [-6.0, 0.0],
        [-5.9, 2.9],
        [-4.4, 3.9],
        [-1.3, 3.9],
    ];
    let way = s.path("Street", &way.map(|[x, z]| [x, 0.02, z]), true);
    let car = s.vehicle(
        "Car",
        Chassis::Car,
        [2.0, 3.9],
        varnished([0xf0, 0x5a, 0x38]),
    );
    s.maker.change(car, |n| {
        n.transform.rotation = [0.0, 180.0, 0.0];
        if let Kind::Vehicle {
            drive, path, speed, ..
        } = &mut n.kind
        {
            (*drive, *path, *speed) = (Drive::Path, Some(way), 1.6);
        }
    });
    let scanner = Kind::lidar();
    let on_car = [
        s.mount(car, "LiDAR", scanner, laser()),
        {
            s.eye(car, 8.0);
            s.maker.doc.nodes.last().map_or(0, |n| n.id)
        },
        {
            s.brain(car, 0.08);
            s.maker.doc.nodes.last().map_or(0, |n| n.id)
        },
    ];
    // The car looks along −X, and so do its sensors.
    let middle = s
        .maker
        .doc
        .node(car)
        .map_or([0.0; 3], |n| n.transform.position);
    for id in on_car {
        s.maker.change(id, |n| {
            let mirrored = |p: Vec3| [2.0 * middle[0] - p[0], p[1], 2.0 * middle[2] - p[2]];
            n.transform.position = mirrored(n.transform.position);
            n.transform.rotation = [0.0, 180.0, 0.0];
            if let Kind::Camera { target, .. } = &mut n.kind {
                *target = mirrored(*target);
            }
        });
    }
    let parked = s.vehicle(
        "Parked car",
        Chassis::Car,
        [-3.6, -3.05],
        varnished([0x4a, 0x7d, 0xd8]),
    );
    s.maker.change(parked, |n| {
        if let Kind::Vehicle { drive, .. } = &mut n.kind {
            *drive = Drive::Stop;
        }
    });
    s.lamp("Sun", Lamp::Sun, [5.0, 9.0, 4.0], [0.0; 3], (0xfff1dc, 2.6));
    s.camera([0.0, 12.5, 11.5], [0.0, 0.0, 0.6]);
}

/// A round robot finds its way through a flat, like one that cleans the floor.
pub(super) fn rooms(s: &mut Set<'_>) {
    s.sky("studio", 0.9, -40.0);
    s.floor(tinted("wood", 0xd8b48c), 0.6);
    let white = plain([0xe9, 0xe6, 0xdf], 0.8);
    let outside = [
        [-5.0, -4.0],
        [5.0, -4.0],
        [5.0, 4.0],
        [-5.0, 4.0],
        [-5.0, -4.0],
    ];
    s.walls("Outer walls", &outside, &white);
    for (name, corners) in [
        ("Bedroom wall", &[[-1.0, -4.0], [-1.0, -2.0]][..]),
        ("Bedroom door", &[[-1.0, -0.6], [-1.0, 0.4], [-3.3, 0.4]]),
        ("Bath wall", &[[-5.0, 0.4], [-4.7, 0.4]]),
        ("Kitchen wall", &[[2.0, 4.0], [2.0, 2.3]]),
        ("Kitchen door", &[[2.0, 0.9], [2.0, 0.3], [5.0, 0.3]]),
    ] {
        s.walls(name, corners, &white);
    }
    s.block("Bed", [1.5, 0.5, 1.9], [-4.1, -2.9], finish("ceramic"));
    s.block(
        "Wardrobe",
        [1.1, 0.75, 0.45],
        [-1.7, -3.65],
        textured("wood"),
    );
    s.block(
        "Sofa",
        [1.8, 0.5, 0.7],
        [2.6, -3.4],
        plain([0x6a, 0x8f, 0xc9], 0.9),
    );
    s.block("Shelf", [0.35, 0.75, 1.5], [4.7, -1.5], textured("wood"));
    s.block(
        "Counter",
        [2.2, 0.6, 0.5],
        [3.7, 3.6],
        plain([0xdd, 0xa0, 0x5b], 0.5),
    );
    s.block("Desk", [1.6, 0.55, 0.6], [-3.9, 3.5], textured("wood"));
    for at in [[-0.5, 3.4], [4.4, -3.4]] {
        s.tree(at);
    }
    for at in [[0.4, -3.5], [0.75, -3.45], [-1.6, 3.6]] {
        let place = [at[0], 0.23, at[1]];
        s.body(
            "Box",
            cube(0.46),
            place,
            Stuff(tinted("wood", 0xe5c79a), 5.0, 0.7),
        );
    }
    let robot = s.vehicle(
        "Robot",
        Chassis::Rover,
        [0.6, 0.6],
        varnished([0x2f, 0xb5, 0x8a]),
    );
    s.maker.change(robot, |n| {
        if let Kind::Vehicle { speed, .. } = &mut n.kind {
            *speed = 0.9;
        }
    });
    s.mount(robot, "LiDAR", Kind::lidar(), laser());
    s.eye(robot, 5.0);
    s.brain(robot, 0.1);
    s.lamp("Sun", Lamp::Sun, [4.0, 9.0, 5.0], [0.0; 3], (0xfff1dc, 2.4));
    s.camera([0.0, 10.5, 8.6], [0.0, 0.0, 0.5]);
}
