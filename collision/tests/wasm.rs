//! The JavaScript bindings, called from Rust. Run with `cargo test -p collision --features wasm`.

#![cfg(feature = "wasm")]

use collision::wasm::{Bvh, Dop, Shape};

const NO_TURN: [f32; 4] = [1.0, 0.0, 0.0, 0.0];

#[test]
fn contact_is_the_same_from_both_sides() {
    let shapes = [
        Shape::cuboid(&[0.0; 3], &[1.0; 3], &NO_TURN).unwrap(),
        Shape::sphere(&[1.3, 0.2, 0.1], 0.5).unwrap(),
        Shape::capsule(&[1.2, -1.0, 0.0], &[1.2, 1.0, 0.0], 0.4).unwrap(),
        Shape::hull(
            &[1.0, 0.0, 0.0, 2.0, 1.0, 0.0, 2.0, 0.0, 1.0, 0.9, 0.5, 0.5],
            0.1,
        )
        .unwrap(),
    ];
    for a in &shapes {
        for b in &shapes {
            if std::ptr::eq(a, b) {
                continue;
            }
            let (ab, ba) = (a.contact(b, 0.0), b.contact(a, 0.0));
            assert_eq!(ab.len() % 7, 3, "normal and seven numbers per point");
            for k in 0..3 {
                assert!((ab[k] + ba[k]).abs() < 1e-3, "{ab:?} {ba:?}");
            }
        }
    }
    assert!(shapes[0]
        .contact(&Shape::sphere(&[9.0, 0.0, 0.0], 1.0).unwrap(), 0.1)
        .is_empty());
}

#[test]
fn traces_have_the_documented_layout() {
    let a = Shape::cuboid(&[0.0; 3], &[1.0; 3], &NO_TURN).unwrap();
    let b = Shape::cuboid(&[2.5, 0.3, 0.0], &[1.0; 3], &NO_TURN).unwrap();
    assert!((a.distance(&b)[0] - 0.5).abs() < 1e-5);
    assert_eq!(a.sat_axes(&b).len(), 15 * 4);

    let trace = a.gjk_trace(&b);
    let (mut i, mut steps) = (0, 0);
    while i < trace.len() {
        let n = trace[i] as usize;
        assert!((1..=4).contains(&n));
        i += 1 + 3 * n;
        steps += 1;
    }
    assert_eq!(i, trace.len());
    assert!(steps >= 2);
}

#[test]
fn bvh_answers_like_brute_force() {
    let boxes: Vec<f32> = (0..40)
        .flat_map(|i| {
            let (x, y) = ((i * 7 % 13) as f32, (i * 5 % 11) as f32);
            [x, y, 0.0, x + 1.5, y + 1.5, 1.0]
        })
        .collect();
    for strategy in ["median", "sah", "morton"] {
        let mut tree = Bvh::new(&boxes, strategy).unwrap();
        let mut found = tree.query(&[2.0, 2.0, 0.0], &[5.0, 5.0, 1.0]).unwrap();
        found.sort_unstable();
        let expected: Vec<u32> = (0..40)
            .filter(|i| {
                let b = &boxes[6 * i..6 * i + 6];
                b[0] <= 5.0 && b[3] >= 2.0 && b[1] <= 5.0 && b[4] >= 2.0
            })
            .map(|i| i as u32)
            .collect();
        assert_eq!(found, expected, "{strategy}");
        assert_eq!(tree.nodes().len() % 9, 0);
        assert_eq!(tree.items().len(), 40);
        assert!(tree.cost() > 0.0);
        let hit = tree.raycast(&[-5.0, 0.5, 0.5], &[1.0, 0.0, 0.0]).unwrap();
        assert!((hit[1] - 5.0).abs() < 1e-5);

        let moved: Vec<f32> = boxes.iter().map(|c| c + 100.0).collect();
        tree.refit(&moved).unwrap();
        assert!(tree.query(&[0.0; 3], &[20.0; 3]).unwrap().is_empty());
    }
}

#[test]
fn more_planes_fit_tighter() {
    let octahedron = [
        1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0,
    ];
    let volume = |k| Dop::new(&octahedron, k).unwrap().volume();
    assert!((volume(6) - 8.0).abs() < 1e-4);
    assert!(
        (volume(14) - 4.0 / 3.0).abs() < 1e-4,
        "exact with corner planes"
    );
    assert!(volume(18) < volume(6) && volume(26) <= volume(14) + 1e-4);
    let dop = Dop::new(&octahedron, 14).unwrap();
    assert!(dop.intersects(&dop).unwrap());
    assert!(!dop.faces().is_empty());
}
