use algorithms::mechanics::truss::*;
use algorithms::more_statistic::Pcg32;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9 * (1.0 + a.abs().max(b.abs()))
}

#[test]
fn a_triangle_solved_by_hand() {
    // Joints at (0, 0), (2, 0) and (1, 1). A load of 10 on the top splits into two halves.
    let truss = Truss {
        joints: vec![[0.0, 0.0], [2.0, 0.0], [1.0, 1.0]],
        bars: vec![[0, 1], [0, 2], [2, 1]],
        supports: vec![(0, Support::Pin), (1, Support::Roller)],
    };
    let forces = truss
        .solve(&[[0.0, 0.0], [0.0, 0.0], [0.0, -10.0]])
        .unwrap();
    let side = -5.0 * 2.0_f64.sqrt();
    let expected = [5.0, side, side];
    assert!(forces.bars.iter().zip(expected).all(|(a, b)| close(*a, b)));
    assert_eq!(forces.reactions.len(), 2);
    assert!(close(forces.reactions[0][0], 0.0) && close(forces.reactions[0][1], 5.0));
    assert!(close(forces.reactions[1][1], 5.0));
}

#[test]
fn all_forces_and_moments_add_up_to_zero() {
    let mut random = Pcg32::new(4);
    for kind in [Bridge::Warren, Bridge::Pratt, Bridge::Howe] {
        let truss = bridge(kind, 8, 4.0, 3.5);
        let mut load = || [0; 2].map(|_| 200.0 * random.unit() - 100.0);
        let loads: Vec<_> = truss.joints.iter().map(|_| load()).collect();
        let forces = truss.solve(&loads).unwrap();

        // The structure as a whole: loads and ground.
        let feet = truss.supports.iter().map(|(joint, _)| truss.joints[*joint]);
        let ground = feet.zip(forces.reactions.iter().copied());
        let outside = truss.joints.iter().copied().zip(loads.iter().copied());
        let mut sum = [0.0; 3];
        for ([x, y], [fx, fy]) in ground.chain(outside) {
            sum[0] += fx;
            sum[1] += fy;
            sum[2] += x * fy - y * fx;
        }
        assert!(sum.iter().all(|s| s.abs() < 1e-9), "{kind:?}: {sum:?}");

        // Each joint alone.
        for joint in 0..truss.joints.len() {
            let parts = truss.forces_at(joint, &loads, &forces);
            let total = |axis: usize| parts.iter().map(|(_, f)| f[axis]).sum::<f64>();
            assert!(total(0).abs() < 1e-9 && total(1).abs() < 1e-9);
        }
    }
}

#[test]
fn bridges_agree_with_a_cut_through_the_middle() {
    // For a load P in the middle of a span L, the moment there is P L / 4. The chords carry it as a
    // pair of forces at the distance of the height.
    let (load, height) = (100.0, 4.0);
    let expected = load * 24.0 / 4.0 / height;
    for kind in [Bridge::Pratt, Bridge::Howe] {
        let truss = bridge(kind, 6, 4.0, height);
        let loads = weight_on_deck(&truss.joints, 7, 12.0, load);
        let forces = truss.solve(&loads).unwrap();
        let largest = forces.bars.iter().fold(0.0_f64, |m, f| m.max(f.abs()));
        assert!(close(largest, expected), "{kind:?}: {largest}");
        assert!(close(forces.reactions[0][1], 0.5 * load));
        // The diagonals of a Pratt bridge are pulled, the ones of a Howe bridge are pushed.
        let diagonals = &forces.bars[truss.bars.len() - 4..];
        assert!(
            diagonals
                .iter()
                .all(|f| (*f > 0.0) == (kind == Bridge::Pratt))
        );
        // A symmetric load gives symmetric forces in the deck.
        assert!((0..6).all(|i| close(forces.bars[i], forces.bars[5 - i])));
    }
}

#[test]
fn a_weight_between_two_joints_obeys_the_lever() {
    let joints = [[0.0, 0.0], [4.0, 0.0], [8.0, 0.0], [4.0, 3.0]];
    let down = |x: f64| -> Vec<f64> {
        let loads = weight_on_deck(&joints, 3, x, 12.0);
        loads.iter().map(|[_, y]| y.abs()).collect()
    };
    assert_eq!(down(5.0), [0.0, 9.0, 3.0, 0.0]);
    assert_eq!(down(4.0), [0.0, 12.0, 0.0, 0.0]);
    assert_eq!(down(8.0), [0.0, 0.0, 12.0, 0.0]);
    assert_eq!(down(-1.0), [12.0, 0.0, 0.0, 0.0]);
}

#[test]
fn loose_and_overdetermined_trusses_are_told_apart() {
    let mut square = Truss {
        joints: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        bars: vec![[0, 1], [1, 2], [2, 3], [3, 0]],
        supports: vec![(0, Support::Pin), (1, Support::Roller)],
    };
    let push = [[0.0; 2], [0.0; 2], [1.0, 0.0], [0.0; 2]];
    assert_eq!(square.solve(&push), Err(TrussError::Loose { missing: 1 }));

    // The square folds to the right, and no bar changes its length at first.
    let steps = square.collapse(&push).unwrap().expect("it folds");
    assert!((steps[2][0] - 1.0).abs() < 1e-6 && (steps[3][0] - 1.0).abs() < 1e-6);
    for &[a, b] in &square.bars {
        let along = |axis: usize| {
            (square.joints[b][axis] - square.joints[a][axis]) * (steps[b][axis] - steps[a][axis])
        };
        assert!((along(0) + along(1)).abs() < 1e-6);
    }

    square.bars.push([0, 2]);
    assert!(square.solve(&push).is_ok());
    assert_eq!(square.collapse(&push), Ok(None));
    square.bars.push([1, 3]);
    let extra = Err(TrussError::Overdetermined { extra: 1 });
    assert_eq!(square.solve(&push), extra);
    assert_eq!(square.collapse(&push), Ok(None));

    // The right number of bars, but one part has too many and the other too few.
    let mut bridge = bridge(Bridge::Pratt, 6, 4.0, 4.0);
    let last = bridge.bars.len() - 1;
    bridge.bars[last] = [2, 8];
    let loads = weight_on_deck(&bridge.joints, 7, 17.0, 1.0);
    assert_eq!(bridge.solve(&loads), Err(TrussError::Unstable));
    assert!(bridge.collapse(&loads).unwrap().is_some());
}

#[test]
fn wrong_input_is_an_error() {
    let mut truss = bridge(Bridge::Warren, 2, 1.0, 1.0);
    assert_eq!(truss.solve(&[]), Err(TrussError::NoSuchJoint(0)));
    let loads = vec![[0.0; 2]; truss.joints.len()];
    truss.joints[1] = truss.joints[0];
    assert_eq!(truss.solve(&loads), Err(TrussError::NoLength { bar: 0 }));
    truss.bars[0] = [0, 99];
    assert_eq!(truss.solve(&loads), Err(TrussError::NoSuchJoint(99)));
    assert!(Truss::default().solve(&[]).unwrap().bars.is_empty());
}
