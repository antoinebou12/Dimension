use std::f64::consts::TAU;

use algorithms::mechanics::manifolds::{
    RawContact, area, cluster_contacts, four, islands, patches,
};
use algorithms::statistic::random::Pcg32;

#[test]
fn four_contacts_have_the_deepest_one_and_most_of_the_area() {
    // A rim with n corners. The best four are a square with an area of 2 r².
    for n in [8, 16, 40] {
        let at = |i: usize| (TAU * i as f64 / n as f64).sin_cos();
        let rim: Vec<_> = (0..n).map(|i| [at(i).1, at(i).0]).collect();
        let depths: Vec<_> = (0..n).map(|i| if i == 3 { 2.0 } else { 1.0 }).collect();
        let kept = four(&rim, &depths);
        assert_eq!((kept[0], kept.len()), (3, 4));
        let kept: Vec<_> = kept.iter().map(|i| rim[*i]).collect();
        assert!((area(&kept) - 2.0).abs() < 1e-9, "{}", area(&kept));
        let whole = 0.5 * n as f64 * (TAU / n as f64).sin();
        assert!((area(&rim) - whole).abs() < 1e-9);
    }
    // Any cloud, also if the deepest point is in the middle.
    let mut random = Pcg32::new(7);
    let mut least = f64::INFINITY;
    for _ in 0..2000 {
        let count = 5 + (random.unit() * 30.0) as usize;
        let mut number = || random.unit();
        let cloud: Vec<_> = (0..count).map(|_| [number(), number()]).collect();
        let depths: Vec<_> = (0..count).map(|_| number()).collect();
        let kept = four(&cloud, &depths);
        assert!(depths.iter().all(|depth| *depth <= depths[kept[0]]));
        let kept: Vec<_> = kept.iter().map(|i| cloud[*i]).collect();
        least = least.min(area(&kept) / area(&cloud));
    }
    assert!(least > 0.4, "{least}");
}

#[test]
fn islands_are_the_parts_that_a_search_finds() {
    let mut random = Pcg32::new(3);
    let count = 80;
    for links in [0, 20, 40, 60, 120] {
        let mut any = || (random.unit() * count as f64) as usize;
        let links: Vec<_> = (0..links).map(|_| (any(), any())).collect();
        let found = islands(count, links.iter().copied());
        for start in 0..count {
            // Goes from one to the next until nothing new is found.
            let mut reached = vec![false; count];
            reached[start] = true;
            while let Some((a, b)) = links.iter().find(|(a, b)| reached[*a] != reached[*b]) {
                (reached[*a], reached[*b]) = (true, true);
            }
            assert_eq!(Some(found[start]), reached.iter().position(|r| *r));
        }
    }
}

#[test]
fn a_patch_ends_at_a_gap_and_at_an_edge() {
    let point = |x: f64, angle: f64| RawContact {
        pos: [x, 0.0, 0.0],
        normal: [-angle.sin(), angle.cos(), 0.0],
        depth: 0.01 - 1e-3 * x,
    };
    // Four on a floor, two behind a gap, and three on a wall that starts where the floor ends.
    let floor = [0.0, 0.1, 0.2, 0.3].map(|x| point(x, 0.0));
    let far = [0.9, 1.0].map(|x| point(x, 0.0));
    let wall = [0.31, 0.32, 0.33].map(|x| point(x, 1.5));
    let all = [&floor[..], &far, &wall].concat();
    let sizes = |reach: f64, angle: f64| {
        let mut sizes: Vec<_> = patches(&all, reach, angle).iter().map(Vec::len).collect();
        sizes.sort_unstable();
        sizes
    };
    assert_eq!(sizes(0.15, 0.5), [2, 3, 4]);
    assert_eq!(sizes(0.7, 0.5), [3, 6]);
    assert_eq!(sizes(0.7, 1.6), [9]);
    assert_eq!(sizes(0.05, 0.5), [1, 1, 1, 1, 1, 1, 3]);

    let floor = &cluster_contacts(&all, 0.15, 30.0)[0];
    assert!((floor.centroid[0] - 0.15).abs() < 1e-12);
    assert_eq!(floor.tangent_v[0].abs(), 1.0);
    assert!((floor.extents[1] - 0.15).abs() < 1e-12);
    assert_eq!((floor.normal, floor.max_depth), ([0.0, 1.0, 0.0], 0.01));
}
