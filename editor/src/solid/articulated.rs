//! Articulated prefabs built from editable bodies and joints.

use super::catalog::{Maker, plain, steel};
use super::document::{Joined, Kind, Motion};

pub(super) fn drive(m: &mut Maker<'_>, name: &str) {
    let group = Some(m.group(name));
    let stand = m.add(
        "Stand",
        Kind::Box {
            size: [0.26, 1.0, 0.3],
        },
        |n| {
            n.parent = group;
            n.transform.position = [0.0, 0.5, -0.21];
            n.physics.motion = Motion::Static;
            n.material = steel();
        },
    );
    let arm = m.add(
        "Crank",
        Kind::Box {
            size: [0.76, 0.14, 0.1],
        },
        |n| {
            n.parent = group;
            n.transform.position = [0.3, 0.9, 0.0];
            n.physics.mass = 1.0;
            n.material = plain([235, 102, 42], 0.35);
        },
    );
    let motor = m.joint(Joined::Motor, [stand, arm], [0.0, 0.9, 0.0], group);
    m.change(motor, |n| {
        if let Kind::Joint { speed, torque, .. } = &mut n.kind {
            *speed = 180.0;
            *torque = 20.0;
        }
    });
}

pub(super) fn ragdoll(m: &mut Maker<'_>, name: &str) {
    let group = Some(m.group(name));
    let blue = [49, 105, 171];
    let orange = [231, 130, 55];
    let part = |m: &mut Maker<'_>, name: &str, size, position, mass, color| {
        m.add(name, Kind::Box { size }, |n| {
            n.parent = group;
            n.transform.position = position;
            n.physics.mass = mass;
            n.material = plain(color, 0.55);
        })
    };
    let hips = part(m, "Pelvis", [0.36, 0.16, 0.22], [0.0, 0.94, 0.0], 7.0, blue);
    let chest = part(m, "Chest", [0.4, 0.44, 0.23], [0.0, 1.26, 0.0], 12.0, blue);
    let head = m.add("Head", Kind::Sphere { radius: 0.145 }, |n| {
        n.parent = group;
        n.transform.position = [0.0, 1.65, 0.0];
        n.physics.mass = 4.0;
        n.material = plain(orange, 0.55);
    });
    m.joint(Joined::Ball, [hips, chest], [0.0, 1.03, 0.0], group);
    m.joint(Joined::Ball, [chest, head], [0.0, 1.49, 0.0], group);
    for (side, s) in [("Left", -1.0), ("Right", 1.0)] {
        let x = s * 0.105;
        let thigh = part(
            m,
            &format!("{side} thigh"),
            [0.16, 0.4, 0.18],
            [x, 0.64, 0.0],
            6.0,
            blue,
        );
        let shin = part(
            m,
            &format!("{side} shin"),
            [0.14, 0.42, 0.15],
            [x, 0.21, 0.0],
            3.0,
            orange,
        );
        let arm = part(
            m,
            &format!("{side} arm"),
            [0.13, 0.31, 0.14],
            [s * 0.29, 1.285, 0.0],
            2.0,
            blue,
        );
        let forearm = part(
            m,
            &format!("{side} forearm"),
            [0.11, 0.3, 0.12],
            [s * 0.29, 0.96, 0.0],
            1.5,
            orange,
        );
        m.joint(Joined::Ball, [hips, thigh], [x, 0.85, 0.0], group);
        m.joint(Joined::Ball, [chest, arm], [s * 0.21, 1.4, 0.0], group);
        for (ends, at, limits) in [
            ([thigh, shin], [x, 0.43, 0.0], (0.0, 135.0)),
            ([arm, forearm], [s * 0.29, 1.12, 0.0], (-140.0, 0.0)),
        ] {
            let hinge = m.joint(Joined::Hinge, ends, at, group);
            m.change(hinge, |n| {
                if let Kind::Joint {
                    axis,
                    limited,
                    low,
                    high,
                    ..
                } = &mut n.kind
                {
                    *axis = [1.0, 0.0, 0.0];
                    *limited = true;
                    (*low, *high) = limits;
                }
            });
        }
    }
}
