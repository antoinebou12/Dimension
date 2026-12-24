//! The rays and slices on the page about winding numbers.

use geometry::wasm::WasmTriMesh;
use learn::winding::Winding;

const DIRECTIONS: [f32; 5] = [0.0, 0.7, 1.9, -2.6, 3.1];

/// A box with a ball in its side. An inward ball takes away instead of adding.
fn box_and_ball(inward: bool) -> WasmTriMesh {
    let block = WasmTriMesh::cuboid(&[1.0, 0.7, 0.7]).unwrap();
    let ball = WasmTriMesh::ball(0.6, 3).moved(&[1.0, 0.0, 0.0]).unwrap();
    let first = block.positions().len() as u32 / 3;
    let mut positions = block.positions();
    positions.extend(ball.positions());
    let mut indices = block.indices();
    for t in ball.indices().as_chunks::<3>().0 {
        let [i, j, k] = t.map(|v| v + first);
        indices.extend(if inward { [i, k, j] } else { [i, j, k] });
    }
    WasmTriMesh::new(&positions, &indices).unwrap()
}

#[test]
fn every_direction_gives_the_same_number() {
    for (inward, want) in [(false, [0, 1, 2, 1]), (true, [0, 1, 0, -1])] {
        let mesh = box_and_ball(inward);
        for angle in DIRECTIONS {
            let rays = Winding::new(&mesh, angle);
            for (x, want) in [-1.5, 0.0, 0.8, 1.3].into_iter().zip(want) {
                let point = [x, 0.05, 0.0];
                assert_eq!(rays.number(&point).unwrap(), want, "{angle} {x}");
                let average = rays.average(&point).unwrap();
                assert!((average - f64::from(want)).abs() < 1e-5, "{average}");
            }
        }
    }
}

#[test]
fn crossings_come_in_order_and_lie_on_the_surface() {
    let ball = WasmTriMesh::ball(1.0, 4);
    for angle in DIRECTIONS {
        let point = [0.3, -0.2, 0.0];
        let found = Winding::new(&ball, angle).crossings(&point).unwrap();
        assert_eq!(found.len(), 3, "{angle}");
        let (x, y) = (
            point[0] + found[0] * angle.cos(),
            point[1] + found[0] * angle.sin(),
        );
        assert!((x.hypot(y) - 1.0).abs() < 0.01, "{angle}: {x} {y}");
        let outside = [-2.0 * angle.cos(), -2.0 * angle.sin(), 0.0];
        let found = Winding::new(&ball, angle).crossings(&outside).unwrap();
        assert_eq!((found[1], found[4]), (-1.0, 1.0));
        assert!(found[0] < found[3]);
    }
}

#[test]
fn the_rows_of_a_slice_match_the_numbers_at_its_points() {
    let rays = Winding::new(&box_and_ball(true), 0.0);
    let (low, high, count) = (-1.0, 1.0, 100);
    let rows = rays.rows(low, high, count);
    let step = (high - low) / count as f32;
    let mut area = [0.0_f32; 2];
    for &[row, from, to, number] in rows.as_chunks::<4>().0 {
        let middle = [0.5 * (from + to), low + (row + 0.5) * step, 0.0];
        assert_eq!(rays.number(&middle).unwrap() as f32, number, "{middle:?}");
        area[usize::from(number < 0.0)] += (to - from) * step;
    }
    // The ball covers half of its own size inside of the box, and as much outside.
    let half = 0.5 * std::f32::consts::PI * 0.6 * 0.6;
    assert!((area[0] - (2.0 * 1.4 - half)).abs() < 0.02, "{area:?}");
    assert!((area[1] - half).abs() < 0.02, "{area:?}");
}

#[test]
fn an_open_mesh_fades_through_its_hole() {
    let ball = WasmTriMesh::ball(1.0, 3);
    let points = ball.positions();
    let below = |t: &&[u32; 3]| t.iter().all(|v| points[3 * *v as usize + 1] < 0.3);
    let indices: Vec<u32> = ball
        .indices()
        .as_chunks::<3>()
        .0
        .iter()
        .filter(below)
        .flatten()
        .copied()
        .collect();
    let bowl = WasmTriMesh::new(&points, &indices).unwrap();
    assert!(bowl.open_edges() > 0);
    let average = |angle, y| Winding::new(&bowl, angle).average(&[0.0, y, 0.0]).unwrap();
    let heights = [-0.8, -0.3, 0.2, 0.6, 1.5].map(|y| average(0.0, y));
    assert!(heights.is_sorted_by(|a, b| a > b), "{heights:?}");
    assert!(heights[0] > 0.8 && heights[4] < 0.2);
    // Rays disagree, the average does not.
    let ray = |angle| Winding::new(&bowl, angle).number(&[0.0, 0.0, 0.0]).unwrap();
    assert_eq!((ray(1.5), ray(-1.5)), (0, 1));
    assert!((average(1.5, 0.0) - average(-1.5, 0.0)).abs() < 1e-5);
    let grid = Winding::new(&bowl, 0.4).averages(-1.0, -1.0, 1.0, 1.0, 5, 5);
    assert!((f64::from(grid[12]) - average(0.4, 0.0)).abs() < 1e-5);
}
