//! Check the motion of the articulated prefabs through Studio.

use super::{Run, apart, json};

#[test]
fn crank_tracks_quarter_turns_in_both_directions() {
    for sign in [1.0, -1.0] {
        let mut run = Run::open("motor-crank");
        if sign < 0.0 {
            let motor = run
                .nodes()
                .into_iter()
                .find(|n| n["name"] == "Motor")
                .unwrap();
            let id = &motor["id"];
            run.tool(
                "edit_scene",
                json!({"commands": [
                    {"type": "set", "id": id, "path": "joint.speed", "value": -180}
                ]}),
            );
        }
        for quarter in 1..=4 {
            // Lifting the arm adds energy, which Studio flags for passive scenes.
            run.tool("step_simulation", json!({"steps": 30}));
            let angle = sign * f64::from(quarter) * std::f64::consts::FRAC_PI_2;
            let expected = [0.3 * angle.cos(), 0.9 + 0.3 * angle.sin(), 0.0];
            let actual = run.places()["Crank"];
            assert!(apart(actual, expected) < 0.04, "{actual:?} vs {expected:?}");
        }
    }
}

#[test]
fn ragdoll_hits_the_beam_and_stays_connected() {
    let mut run = Run::open("ragdoll-drop");
    let start = run.places();
    let mut split: f64 = 0.0;
    for _ in 0..18 {
        run.steps(5);
        let now = run.places();
        split = split.max(now["Left shin"][1] - now["Right shin"][1]);
        for (joint, a, b) in [
            ("Ball joint", "Pelvis", "Chest"),
            ("Ball joint 2", "Chest", "Head"),
            ("Ball joint 3", "Pelvis", "Left thigh"),
            ("Ball joint 4", "Chest", "Left arm"),
            ("Ball joint 5", "Pelvis", "Right thigh"),
            ("Ball joint 6", "Chest", "Right arm"),
            ("Hinge", "Left thigh", "Left shin"),
            ("Hinge 2", "Left arm", "Left forearm"),
            ("Hinge 3", "Right thigh", "Right shin"),
            ("Hinge 4", "Right arm", "Right forearm"),
        ] {
            for body in [a, b] {
                let error = apart(now[body], now[joint]) - apart(start[body], start[joint]);
                assert!(
                    error.abs() < 0.015,
                    "{joint} to {body} changed by {error} m"
                );
            }
        }
    }
    assert!(split > 0.25, "shin height difference {split}");
    assert!(run.places()["Head"][1] < 1.2);
}
