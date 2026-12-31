//! What the pages about sweeps, dolls and characters show is true.

use demos::topics::world::{DollMap, Sweep, WorldLab};

const DT: f32 = 1.0 / 60.0;

fn distance(a: &[f32], b: &[f32]) -> f32 {
    let sum: f32 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
    sum.sqrt()
}

#[test]
fn a_sweep_goes_down_to_the_first_zero_of_the_gap() {
    for turns in [0.0_f32, 0.4, 1.5] {
        let spin = [0.0, 0.0, std::f32::consts::TAU * turns];
        let sweep = Sweep::new(
            "box",
            &[0.5, 0.15, 0.2],
            &[-3.0, 0.2, 0.0],
            &[],
            &[4.0, 0.0, 0.0],
            &spin,
            "ball",
            &[0.4],
            &[0.0; 3],
        )
        .unwrap();
        let steps = sweep.steps();
        let hit = sweep.hit()[0];
        let mut before = 0.0;
        for step in steps.chunks(9) {
            assert!(step[0] >= before && step[0] <= hit + 1e-6);
            before = step[0];
            assert!((distance(&step[3..6], &step[6..9]) - step[1]).abs() < 1e-3);
        }
        let gaps = sweep.gaps(401);
        for (i, gap) in gaps.iter().enumerate() {
            let fraction = i as f32 / 400.0;
            if fraction < hit - 0.003 {
                assert!(*gap > 0.0, "{turns} turns: closed at {fraction}, hit {hit}");
            }
            // The gap never closes faster than the steps assume.
            for step in steps.chunks(9).filter(|s| s[0] <= fraction) {
                assert!(*gap > step[1] - step[2] * (fraction - step[0]) - 2e-3);
            }
        }
        assert!(gaps[(hit * 400.0) as usize + 2] < 0.03);
    }
}

#[test]
fn a_doll_follows_each_movement_without_coming_apart() {
    for clip in ["stand", "walk", "wave", "jump"] {
        let mut lab = WorldLab::new();
        lab.add_doll(&[0.0, 1.0, 0.0]).unwrap();
        for i in 0..150 {
            let t = i as f32 * DT;
            lab.move_doll("keyed", clip, t, &[0.0, 1.0, 0.0], 1.0, 0.0, DT)
                .unwrap();
            lab.step(DT);
            let want = lab.clip_pose(clip, t + DT, &[0.0, 1.0, 0.0]).unwrap();
            let got = lab.poses();
            if i == 0 {
                continue;
            }
            for (a, b) in got.chunks(7).zip(want.chunks(7)) {
                assert!(distance(&a[..3], &b[..3]) < 0.004, "{clip} at {t}");
            }
        }
        // As a loose figure, the joints find almost nothing to correct.
        lab.move_doll("limp", clip, 2.5, &[0.0, 1.0, 0.0], 0.0, 0.0, DT)
            .unwrap();
        lab.step(DT);
        for (a, b) in lab.poses().chunks(7).zip(
            lab.clip_pose(clip, 2.5, &[0.0, 1.0, 0.0])
                .unwrap()
                .chunks(7),
        ) {
            assert!(distance(&a[..3], &b[..3]) < 0.08, "{clip} comes apart");
        }
    }
}

#[test]
fn motors_hold_a_doll_that_hangs_and_let_it_go() {
    let mut lab = WorldLab::new();
    let hips = lab.add_doll(&[0.0, 1.0, 0.0]).unwrap();
    let hook = lab
        .add_body("ball", &[0.02], &[0.0, 3.2, 0.0], &[], 0.0)
        .unwrap();
    lab.connect(
        hips + 1,
        hook,
        "fixed",
        &[0.0, 2.2, 0.0],
        &[0.0, 1.0, 0.0],
        &[],
    )
    .unwrap();
    let hand = 7 * (hips + 8);
    let mut run = |way: &str, strength: f32| {
        for _ in 0..180 {
            lab.move_doll(way, "wave", 0.0, &[0.0, 1.0, 0.0], strength, 0.0, DT)
                .unwrap();
            lab.step(DT);
        }
        lab.poses()[hand + 1]
    };
    // The raised arm is up with strong motors and down without.
    let (up, down) = (run("driven", 200.0), run("limp", 0.0));
    assert!(up > 2.3 && down < 2.1, "{up} {down}");
}

#[test]
fn poses_go_to_many_bones_and_back() {
    let map = DollMap::new();
    let bones = map.partners();
    assert_eq!(bones.iter().filter(|b| **b == 1).count(), 11);
    for clip in ["stand", "walk", "wave"] {
        let coarse = map.coarse(clip, 0.7);
        let drawn = map.drawn(&coarse);
        assert_eq!(drawn.len(), 6 * bones.len());
        // The spine is one row without gaps, up to the chest.
        for i in 0..5 {
            let (end, start) = (&drawn[6 * i + 3..6 * i + 6], &drawn[6 * i + 6..6 * i + 9]);
            assert!(distance(end, start) < 0.05, "{clip}: gap after bone {i}");
        }
    }
}
