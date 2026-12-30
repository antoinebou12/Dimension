//! Rows through a mesh against the winding number of single points.

mod common;

use common::moved;
use geometry::{InsideTest, TriMesh};

/// Two balls, one of them inside out, so that some places count twice, and some less than nothing.
fn two_balls(inward: bool) -> TriMesh {
    let mut both = TriMesh::icosphere(1.0, 3);
    let other = moved(&both, [0.9, 0.1, 0.0]);
    let first = both.positions.len() as u32;
    both.positions.extend(other.positions);
    let turned = |[a, b, c]: [u32; 3]| if inward { [a, c, b] } else { [a, b, c] };
    let shifted = other.indices.iter().map(|t| turned(t.map(|v| v + first)));
    both.indices.extend(shifted);
    both
}

#[test]
fn stretches_agree_with_every_point_of_the_row() {
    for inward in [false, true] {
        let test = InsideTest::new(&two_balls(inward));
        let mut seen = Vec::new();
        for row in 0..20 {
            let height = [0.13 * f64::from(row) - 1.2, 0.05];
            let stretches = test.stretches(height);
            for i in 0..400 {
                let x = 0.01 * f64::from(i) - 1.5031;
                let here = |s: &&geometry::Stretch| s.range[0] < x && x < s.range[1];
                let number = stretches.iter().find(here).map_or(0, |s| s.winding);
                assert_eq!(number, test.winding([x, height[0], height[1]]), "{x}");
                seen.push(number);
            }
        }
        let range = (seen.iter().min(), seen.iter().max());
        let want = if inward { (-1, 1) } else { (0, 2) };
        assert_eq!(range, (Some(&want.0), Some(&want.1)));
    }
}

#[test]
fn ordered_crossings_go_from_near_to_far() {
    let test = InsideTest::new(&two_balls(false));
    let crossings = test.ordered_crossings([-3.0, 0.05, 0.02]);
    assert_eq!(crossings.len(), 4);
    assert!(crossings.windows(2).all(|pair| pair[0].x <= pair[1].x));
    let turns: Vec<_> = crossings.iter().map(|c| c.turn).collect();
    assert_eq!(turns, [-1, -1, 1, 1]);
}
