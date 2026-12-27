use algorithms::robots::models;
use algorithms::robots::pose::{Pose, product, roll_pitch_yaw, transposed, turn_around};
use algorithms::robots::urdf::{Geometry, Kind, Robot, main_moments, solid_moments};
use std::f64::consts::{FRAC_PI_2, PI};

fn close(a: &[f64], b: &[f64], tolerance: f64) {
    let good = a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < tolerance);
    assert!(good, "{a:?} is not {b:?}");
}

#[test]
fn roll_comes_first_and_yaw_last() {
    let [roll, pitch, yaw] = [0.3, -0.8, 1.9];
    let around = |axis: usize, angle| {
        let mut direction = [0.0; 3];
        direction[axis] = 1.0;
        turn_around(direction, angle)
    };
    let one_by_one = product(
        &around(2, yaw),
        &product(&around(1, pitch), &around(0, roll)),
    );
    let at_once = roll_pitch_yaw([roll, pitch, yaw]);
    close(at_once.as_flattened(), one_by_one.as_flattened(), 1e-15);
    // Turning around the own axes gives the same if yaw comes first.
    let own = Pose::new([0.0; 3], [0.0, 0.0, yaw])
        .then(&Pose::new([0.0; 3], [0.0, pitch, 0.0]))
        .then(&Pose::new([0.0; 3], [roll, 0.0, 0.0]));
    close(at_once.as_flattened(), own.turn.as_flattened(), 1e-15);
    let back = product(&at_once, &transposed(&at_once));
    close(
        back.as_flattened(),
        Pose::IDENTITY.turn.as_flattened(),
        1e-15,
    );
}

#[test]
fn the_arm_stands_and_bends_as_its_file_says() {
    let robot = Robot::read(models::ARM).unwrap();
    assert!(robot.notes.is_empty(), "{:?}", robot.notes);
    let names: Vec<_> = robot.moving().map(|j| j.name.as_str()).collect();
    assert_eq!(names, ["waist", "shoulder", "elbow"]);
    let hand = |angles: [f64; 3]| robot.poses(&angles)[4].place;
    // Foot, turret, upper arm and forearm on top of each other.
    close(&hand([0.0; 3]), &[0.0, 0.0, 0.08 + 0.15 + 0.4 + 0.3], 1e-12);
    // The shoulder leans the arm forward, and the waist turns this to the left.
    close(&hand([0.0, FRAC_PI_2, 0.0]), &[0.7, 0.0, 0.23], 1e-12);
    close(&hand([FRAC_PI_2, FRAC_PI_2, 0.0]), &[0.0, 0.7, 0.23], 1e-12);
    // With a right angle at the elbow, the forearm hangs down.
    close(
        &hand([0.0, FRAC_PI_2, FRAC_PI_2]),
        &[0.4, 0.0, -0.07],
        1e-12,
    );
}

#[test]
fn fingers_slide_and_wheels_turn() {
    let gripper = Robot::read(models::GRIPPER).unwrap();
    let poses = gripper.poses(&[PI, 0.03, 0.01]);
    // Half a turn swaps left and right.
    close(&poses[2].place, &[0.0, -0.03, 0.08], 1e-12);
    close(&poses[3].place, &[0.0, 0.01, 0.08], 1e-12);
    let rover = Robot::read(models::ROVER).unwrap();
    assert_eq!(rover.moving().count(), 6);
    let continuous = rover.joints.iter().filter(|j| j.kind == Kind::Continuous);
    assert!(
        continuous.clone().count() == 4 && continuous.clone().all(|j| j.lower == f64::NEG_INFINITY)
    );
    // Looking down by a quarter turn, the lens of the camera points to the ground.
    let camera = rover.poses(&[0.0, 0.0, 0.0, 0.0, 0.0, FRAC_PI_2])[6];
    close(&camera.direction([1.0, 0.0, 0.0]), &[0.0, 0.0, -1.0], 1e-12);
}

#[test]
fn the_files_have_the_inertia_of_their_forms() {
    for text in [models::ARM, models::GRIPPER, models::ROVER] {
        let robot = Robot::read(text).unwrap();
        for link in &robot.links {
            let Some(inertial) = link.inertial else {
                continue;
            };
            let form = &link.visual[0];
            // The moments of a lying cylinder belong to other axes.
            let mut expected = solid_moments(&form.geometry, inertial.mass).unwrap();
            if form.origin.turn[2][2].abs() < 0.5 {
                expected.swap(1, 2);
            }
            for (i, wanted) in expected.into_iter().enumerate() {
                let written = inertial.moments[i][i];
                assert!(
                    (written / wanted - 1.0).abs() < 0.03,
                    "{}: {written} for {wanted}",
                    link.name
                );
            }
        }
    }
}

/// Adds up many small cubes and compares with the formulas.
#[test]
fn moments_of_solid_forms() {
    let forms = [
        Geometry::Box([0.4, 0.2, 0.6]),
        Geometry::Cylinder {
            radius: 0.3,
            length: 0.5,
        },
        Geometry::Sphere(0.35),
    ];
    for form in forms {
        let inside = |[x, y, z]: [f64; 3]| match form {
            Geometry::Box([a, b, c]) => x.abs() < a / 2.0 && y.abs() < b / 2.0 && z.abs() < c / 2.0,
            Geometry::Cylinder { radius, length } => x.hypot(y) < radius && z.abs() < length / 2.0,
            Geometry::Sphere(radius) => x.hypot(y).hypot(z) < radius,
            Geometry::Mesh(_) => false,
        };
        let line = || (0..80).map(|i| (f64::from(i) - 39.5) / 100.0);
        let (mut count, mut sums) = (0.0, [0.0; 3]);
        for x in line() {
            for y in line() {
                for z in line().filter(|&z| inside([x, y, z])) {
                    count += 1.0;
                    sums[0] += y * y + z * z;
                    sums[1] += x * x + z * z;
                    sums[2] += x * x + y * y;
                }
            }
        }
        let expected = solid_moments(&form, 3.0).unwrap();
        for (sum, expected) in sums.into_iter().zip(expected) {
            assert!((3.0 * sum / count / expected - 1.0).abs() < 0.01);
        }
    }
}

#[test]
fn main_moments_do_not_depend_on_the_axes() {
    for moments in [[1.0, 2.0, 2.5], [0.3, 0.3, 0.6], [2.0; 3], [1e-9, 1.0, 1.0]] {
        for i in 0..20 {
            let angle = 0.37 * f64::from(i);
            let turn = roll_pitch_yaw([angle, 2.0 * angle, 0.5 - angle]);
            let mut matrix = [[0.0; 3]; 3];
            for (k, moment) in moments.into_iter().enumerate() {
                matrix[k][k] = moment;
            }
            let turned = product(&product(&turn, &matrix), &transposed(&turn));
            close(&main_moments(&turned), &moments, 1e-7);
        }
    }
}

/// Replaces a part of the arm and returns the first problem or note.
fn broken(find: &str, replace: &str) -> (bool, usize, String) {
    assert!(models::ARM.contains(find), "{find}");
    let text = models::ARM.replacen(find, replace, 1);
    match Robot::read(&text) {
        Ok(robot) => (true, robot.notes[0].line, robot.notes[0].text.clone()),
        Err(problems) => (false, problems[0].line, problems[0].text.clone()),
    }
}

#[test]
fn the_usual_mistakes_are_found_with_their_line() {
    let line_of = |part: &str| 1 + models::ARM.lines().position(|l| l.contains(part)).unwrap();
    let elbow = line_of(r#"name="elbow""#);
    for (find, replace, line, part) in [
        // A name that does not exist, and with it a part without a joint.
        (
            r#"<child link="forearm"/>"#,
            r#"<child link="forarm"/>"#,
            elbow + 2,
            "no link with the name “forarm”",
        ),
        (
            r#"<parent link="turret"/>"#,
            r#"<parent link="hand"/>"#,
            line_of(r#"name="shoulder""#),
            "loop",
        ),
        (
            r#"<child link="hand"/>"#,
            r#"<child link="turret"/>"#,
            line_of(r#"<link name="hand""#),
            "hang on nothing",
        ),
        (
            r#"<axis xyz="0 1 0"/>"#,
            r#"<axis xyz="0 0 0"/>"#,
            line_of(r#"<axis xyz="0 1 0""#),
            "length 0",
        ),
        (
            r#"<limit lower="-2.4" upper="2.4" effort="15" velocity="4"/>"#,
            "",
            elbow,
            "needs a <limit>",
        ),
        (
            r#"lower="-2.4""#,
            r#"lower="2.4""#,
            elbow + 5,
            "lower must be less",
        ),
        (
            r#" effort="30""#,
            "",
            line_of(r#"effort="30""#),
            "needs effort",
        ),
        (
            r#"size="0.07 0.07 0.36""#,
            r#"size="0.07 0.07""#,
            line_of("0.07 0.07 0.36"),
            "needs 3 numbers, but has 2",
        ),
        (
            r#"radius="0.11""#,
            r#"radius="11cm""#,
            line_of(r#"radius="0.11""#),
            "“11cm”",
        ),
        (
            r#"radius="0.11""#,
            r#"radius="-1""#,
            line_of(r#"radius="0.11""#),
            "more than 0",
        ),
        (
            r#"type="fixed""#,
            r#"type="hinge""#,
            line_of(r#"type="fixed""#),
            "not hinge",
        ),
        (
            r#"<link name="hand">"#,
            r#"<link name="foot">"#,
            line_of(r#"<link name="hand""#),
            "two links",
        ),
    ] {
        let (fine, found, text) = broken(find, replace);
        assert!(!fine && text.contains(part), "{replace}: {text}");
        assert_eq!(found, line, "{replace}: {text}");
    }
}

#[test]
fn doubtful_masses_are_noted_and_do_not_stop_the_picture() {
    for (find, replace, part) in [
        (r#"<mass value="1.5"/>"#, r#"<mass value="0"/>"#, "no mass"),
        // The largest moment is more than the other two together.
        (r#"izz="0.00368""#, r#"izz="0.02""#, "no solid body"),
        (r#"ixx="0.00364""#, r#"ixx="-0.1""#, "more than 0"),
        (
            r#"<material name="blue"/>"#,
            r#"<material name="pink"/>"#,
            "pink",
        ),
        ("<collision>", "<bumper>", "<bumper>"),
    ] {
        let (find, replace) = if find == "<collision>" {
            // Both tags, so that the XML stays right.
            let start = models::ARM.find(find).unwrap();
            let end = start + models::ARM[start..].find("</collision>").unwrap() + 12;
            let block = &models::ARM[start..end];
            (block.to_owned(), block.replace("collision", "bumper"))
        } else {
            (find.to_owned(), replace.to_owned())
        };
        let (fine, _, text) = broken(&find, &replace);
        assert!(fine && text.contains(part), "{replace}: {text}");
    }
}

#[test]
fn a_robot_can_be_a_single_link_but_not_nothing() {
    let one = Robot::read(r#"<robot name="stone"><link name="stone"/></robot>"#).unwrap();
    assert_eq!(one.poses(&[]), [Pose::IDENTITY]);
    assert!(Robot::read(r#"<robot name="stone"/>"#).is_err());
    assert!(Robot::read("<sdf/>").is_err());
    let circle = r#"<robot name="r"><link name="a"/><link name="b"/><link name="c"/>
        <joint name="x" type="fixed"><parent link="b"/><child link="c"/></joint>
        <joint name="y" type="fixed"><parent link="c"/><child link="b"/></joint></robot>"#;
    let problems = Robot::read(circle).unwrap_err();
    assert!(
        problems[0].line == 2 && problems[0].text.contains("loop"),
        "{problems:?}"
    );
}
