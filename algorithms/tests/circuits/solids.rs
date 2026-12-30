use algorithms::circuits::solids::{bracket, steps, wedge};

#[test]
fn all_parts_are_closed_and_have_their_size() {
    let sizes = [[60.0, 50.0, 40.0], [60.0, 40.0, 30.0], [55.0, 36.0, 28.0]];
    for (solid, size) in [bracket(), steps(), wedge()].into_iter().zip(sizes) {
        let solid = solid.unwrap();
        for k in 0..3 {
            let along = solid.points().iter().map(|p| p[k]);
            let (low, high) = along.fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
            assert!(low.abs() < 1e-9 && (high - low - size[k]).abs() < 1e-9);
        }
        // Around a closed part, all sides of all faces add up to nothing.
        let mut sum = [0.0; 3];
        for face in 0..solid.faces() {
            for &[a, b] in solid.border(face) {
                let [a, b] = [a, b].map(|i| solid.points()[i as usize]);
                (0..3).for_each(|k| sum[k] += b[k] - a[k]);
            }
        }
        assert!(sum.iter().all(|x| x.abs() < 1e-9));
        // Each edge has two faces, so each edge is twice in the borders.
        let borders = (0..solid.faces()).map(|face| solid.border(face).len());
        assert_eq!(borders.sum::<usize>(), 2 * solid.edges().len());
    }
}
