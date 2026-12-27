use algorithms::linear::solve_in_place;
use algorithms::more_statistic::Pcg32;
use algorithms::robots::dynamics::{EARTH, Mechanism};
use algorithms::robots::models;
use algorithms::robots::pose::Pose;
use algorithms::robots::urdf::{Inertial, Joint, Kind, Link, Robot};

/// A chain, a comb or a bush out of random links and joints.
fn random_robot(random: &mut Pcg32, joints: usize) -> Robot {
    let mut any = |low: f64, high: f64| low + (high - low) * random.unit();
    let mut pose = || {
        Pose::new(
            [0; 3].map(|_| any(-0.5, 0.5)),
            [0; 3].map(|_| any(-3.0, 3.0)),
        )
    };
    let poses: Vec<_> = (0..2 * joints + 2).map(|_| pose()).collect();
    let links = (0..=joints).map(|i| {
        let (a, b, c) = (any(0.01, 0.2), any(0.01, 0.2), any(0.01, 0.2));
        Link {
            name: format!("link {i}"),
            line: 0,
            visual: Vec::new(),
            collision: Vec::new(),
            inertial: Some(Inertial {
                origin: poses[2 * i],
                mass: any(0.1, 3.0),
                moments: [[a + b, 0.0, 0.0], [0.0, b + c, 0.0], [0.0, 0.0, a + c]],
            }),
        }
    });
    let links: Vec<_> = links.collect();
    let joints = (0..joints).map(|i| {
        let axis = [0; 3].map(|_| any(-1.0, 1.0));
        let length = axis.iter().map(|x| x * x).sum::<f64>().sqrt();
        let kinds = [
            Kind::Revolute,
            Kind::Prismatic,
            Kind::Continuous,
            Kind::Fixed,
        ];
        Joint {
            name: format!("joint {i}"),
            line: 0,
            // Mostly hinges.
            kind: kinds[(any(0.0, 1.0).powi(2) * 3.99) as usize],
            parent: any(0.0, i as f64 + 0.999) as usize,
            child: i + 1,
            origin: poses[2 * i + 1],
            axis: axis.map(|x| x / length),
            lower: -1.0,
            upper: 1.0,
            effort: 1.0,
            velocity: 1.0,
            damping: 0.0,
            friction: 0.0,
        }
    });
    Robot {
        name: "random".into(),
        links,
        joints: joints.collect(),
        root: 0,
        notes: Vec::new(),
    }
}

fn robots() -> Vec<Robot> {
    let mut random = Pcg32::new(11);
    let files =
        [models::ARM, models::GRIPPER, models::ROVER].map(|text| Robot::read(text).unwrap());
    let made = (0..20).map(|i| random_robot(&mut random, 1 + i / 2));
    let all = files.into_iter().chain(made);
    all.filter(|robot| robot.moving().count() > 0).collect()
}

fn list(random: &mut Pcg32, count: usize, size: f64) -> Vec<f64> {
    (0..count)
        .map(|_| size * (2.0 * random.unit() - 1.0))
        .collect()
}

fn largest_gap(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}

#[test]
fn forward_and_inverse_dynamics_undo_each_other() {
    let mut random = Pcg32::new(5);
    for robot in robots() {
        let mut mechanism = Mechanism::new(&robot).unwrap();
        let n = mechanism.joints();
        mechanism.extra = (0..n).map(|_| 0.1 * random.unit()).collect();
        for _ in 0..5 {
            let [q, v, torques] = [2.0, 3.0, 10.0].map(|size| list(&mut random, n, size));
            let (mut a, mut back) = (vec![0.0; n], vec![0.0; n]);
            mechanism.accelerations(&q, &v, &torques, &mut a);
            mechanism.torques(&q, &v, &a, &mut back);
            assert!(largest_gap(&torques, &back) < 1e-7, "{torques:?} {back:?}");
        }
    }
}

#[test]
fn the_mass_matrix_is_symmetric_and_explains_the_torques() {
    let mut random = Pcg32::new(6);
    for robot in robots() {
        let mut mechanism = Mechanism::new(&robot).unwrap();
        let n = mechanism.joints();
        let [q, v, a, x] = [2.0, 3.0, 5.0, 1.0].map(|size| list(&mut random, n, size));
        let matrix = mechanism.mass_matrix(&q);
        let still = vec![0.0; n];
        let (mut whole, mut bias) = (vec![0.0; n], vec![0.0; n]);
        mechanism.torques(&q, &v, &a, &mut whole);
        mechanism.torques(&q, &v, &still, &mut bias);
        let product = |x: &[f64]| -> Vec<f64> {
            matrix
                .chunks(n)
                .map(|row| row.iter().zip(x).map(|(m, x)| m * x).sum())
                .collect()
        };
        let together: Vec<_> = product(&a).iter().zip(&bias).map(|(m, b)| m + b).collect();
        assert!(largest_gap(&whole, &together) < 1e-9);
        for i in 0..n {
            for j in 0..i {
                assert_eq!(matrix[i * n + j], matrix[j * n + i]);
            }
        }
        // Twice the energy of the motion is never negative.
        let energy: f64 = product(&x).iter().zip(&x).map(|(m, x)| m * x).sum();
        assert!(energy > 0.0);
        let (motion, _) = mechanism.energy(&q, &x);
        assert!((energy - 2.0 * motion).abs() < 1e-9 * energy);
    }
}

#[test]
fn a_push_has_the_answer_of_the_inverse_mass_matrix() {
    let mut random = Pcg32::new(7);
    for robot in robots() {
        let mut mechanism = Mechanism::new(&robot).unwrap();
        let n = mechanism.joints();
        let q = list(&mut random, n, 2.0);
        let matrix = mechanism.mass_matrix(&q);
        let mut answer = vec![0.0; n];
        mechanism.accelerations(&q, &list(&mut random, n, 2.0), &vec![0.0; n], &mut answer);
        for joint in 0..n {
            mechanism.answer_to_push(joint, &mut answer);
            let mut expected = vec![0.0; n];
            expected[joint] = 1.0;
            solve_in_place(&mut matrix.clone(), &mut expected).unwrap();
            let size = expected.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
            assert!(largest_gap(&answer, &expected) < 1e-8 * size);
        }
    }
}

/// Rods that hang down from hinges along y, with a small ball at each end.
fn pendulum(rods: &[(f64, f64)], moment: f64) -> Mechanism {
    let mut text = r#"<robot name="pendulum"><link name="0"/>"#.to_owned();
    let mut above = 0.0;
    for (i, (mass, length)) in rods.iter().enumerate() {
        text += &format!(
            r#"<link name="{}"><inertial><origin xyz="0 0 {}"/><mass value="{mass}"/>
                <inertia ixx="{moment}" iyy="{moment}" izz="{moment}"/></inertial></link>
            <joint name="{i}" type="continuous"><parent link="{i}"/><child link="{}"/>
                <origin xyz="0 0 {}"/><axis xyz="0 -1 0"/></joint>"#,
            i + 1,
            -length,
            i + 1,
            -above
        );
        above = *length;
    }
    Mechanism::new(&Robot::read(&(text + "</robot>")).unwrap()).unwrap()
}

#[test]
fn one_pendulum_follows_its_formula() {
    let (mass, length, moment) = (1.3, 0.7, 0.05);
    let mut mechanism = pendulum(&[(mass, length)], moment);
    for i in 0..20 {
        let angle = 0.4 * f64::from(i) - 4.0;
        let mut a = [0.0];
        mechanism.accelerations(&[angle], &[1.7], &[0.3], &mut a);
        let inertia = moment + mass * length * length;
        let expected = (0.3 - mass * 9.81 * length * angle.sin()) / inertia;
        assert!((a[0] - expected).abs() < 1e-10);
    }
}

/// The equations that textbooks give for two balls on rods without mass, with both angles
/// measured from straight down.
#[test]
fn two_pendulums_follow_the_textbook() {
    let ([m1, m2], [l1, l2], g) = ([1.2, 0.8], [0.6, 0.9], 9.81);
    let mut mechanism = pendulum(&[(m1, l1), (m2, l2)], 1e-12);
    let mut random = Pcg32::new(8);
    for _ in 0..50 {
        let [a, b, va, vb] = [3.0, 3.0, 4.0, 4.0].map(|size| size * (2.0 * random.unit() - 1.0));
        let d = a - b;
        let below = 2.0 * m1 + m2 - m2 * (2.0 * d).cos();
        let first = (-g * (2.0 * m1 + m2) * a.sin()
            - m2 * g * (a - 2.0 * b).sin()
            - 2.0 * d.sin() * m2 * (vb * vb * l2 + va * va * l1 * d.cos()))
            / (l1 * below);
        let second = 2.0
            * d.sin()
            * (va * va * l1 * (m1 + m2) + g * (m1 + m2) * a.cos() + vb * vb * l2 * m2 * d.cos())
            / (l2 * below);
        let mut found = [0.0; 2];
        mechanism.accelerations(&[a, b - a], &[va, vb - va], &[0.0; 2], &mut found);
        let gap = largest_gap(&found, &[first, second - first]);
        assert!(gap < 1e-7, "{found:?} {first} {second}");
    }
}

/// Runge-Kutta with tiny steps, so that any missing energy comes from the forces.
#[test]
fn energy_stays_without_friction() {
    let mut random = Pcg32::new(9);
    for robot in robots().into_iter().skip(1).step_by(4) {
        let mut mechanism = Mechanism::new(&robot).unwrap();
        let n = mechanism.joints();
        let mut state = list(&mut random, 2 * n, 1.0);
        let total = |mechanism: &mut Mechanism, state: &[f64]| {
            let (motion, height) = mechanism.energy(&state[..n], &state[n..]);
            motion + height
        };
        let before = total(&mut mechanism, &state);
        let mut slope = |state: &[f64]| {
            let mut a = vec![0.0; n];
            mechanism.accelerations(&state[..n], &state[n..], &vec![0.0; n], &mut a);
            [&state[n..], &a].concat()
        };
        let dt = 1e-3;
        for _ in 0..300 {
            let moved = |by: &[f64], dt: f64| -> Vec<f64> {
                state.iter().zip(by).map(|(x, d)| x + dt * d).collect()
            };
            let a = slope(&state);
            let b = slope(&moved(&a, 0.5 * dt));
            let c = slope(&moved(&b, 0.5 * dt));
            let d = slope(&moved(&c, dt));
            for i in 0..2 * n {
                state[i] += dt / 6.0 * (a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i]);
            }
        }
        let after = total(&mut mechanism, &state);
        assert!((after - before).abs() < 1e-5, "{before} {after}");
    }
}

#[test]
fn glued_links_act_as_one() {
    // A ball on a hinge, once as one link and once as two halves that are glued together.
    let text = |parts: &str| {
        format!(
            r#"<robot name="r"><link name="ground"/>{parts}
            <joint name="hinge" type="continuous"><parent link="ground"/><child link="a"/>
            <axis xyz="0 1 0"/></joint></robot>"#
        )
    };
    let half = |name: &str, z: f64| {
        format!(
            r#"<link name="{name}"><inertial><origin xyz="0 0 {z}"/><mass value="1"/>
            <inertia ixx="0.1" iyy="0.1" izz="0.1"/></inertial></link>"#
        )
    };
    let glue = r#"<joint name="glue" type="fixed"><parent link="a"/><child link="b"/>
        <origin xyz="0 0 1"/></joint>"#;
    let two = text(&(half("a", 0.5) + &half("b", 0.5) + glue));
    // Together: 2 kg at a height of 1 m, and two halves that are 0.5 m from there.
    let one = text(
        r#"<link name="a"><inertial><origin xyz="0 0 1"/><mass value="2"/>
        <inertia ixx="0.7" iyy="0.7" izz="0.2"/></inertial></link>"#,
    );
    let [one, two] = [one, two].map(|text| {
        let mut mechanism = Mechanism::new(&Robot::read(&text).unwrap()).unwrap();
        assert_eq!(mechanism.gravity, EARTH);
        let mut a = [0.0];
        mechanism.accelerations(&[0.4], &[1.0], &[0.2], &mut a);
        a[0]
    });
    assert!((one - two).abs() < 1e-12, "{one} {two}");
}

#[test]
fn a_joint_that_moves_nothing_is_an_error() {
    let text = models::ARM.replacen(r#"<mass value="0.7"/>"#, r#"<mass value="0"/>"#, 1);
    // The hand is glued to the forearm, so together they still have a mass.
    assert!(Mechanism::new(&Robot::read(&text).unwrap()).is_ok());
    let bare = r#"<robot name="r"><link name="a"/><link name="b"/>
        <joint name="j" type="continuous"><parent link="a"/><child link="b"/></joint></robot>"#;
    let error = Mechanism::new(&Robot::read(bare).unwrap()).unwrap_err();
    assert_eq!(error.to_string(), "the joint j moves b, which has no mass");
}
