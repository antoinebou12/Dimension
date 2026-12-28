use algorithms::more_statistic::Pcg32;
use algorithms::simulation::hash_grid::HashGrid;

fn distance([a, b]: [[f32; 3]; 2]) -> f32 {
    let d = [0, 1, 2].map(|k| a[k] - b[k]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Every point against every other one.
fn slow_pairs(points: &[[f32; 3]], reach: f32) -> Vec<(u32, u32)> {
    let mut found = Vec::new();
    for i in 0..points.len() {
        for j in 0..i {
            if distance([points[i], points[j]]) <= reach {
                found.push((j as u32, i as u32));
            }
        }
    }
    found.sort_unstable();
    found
}

fn fast_pairs(grid: &HashGrid, points: &[[f32; 3]], reach: f32) -> Vec<(u32, u32)> {
    let mut found = Vec::new();
    grid.visit_pairs(points, reach, |a, b| found.push((a.min(b), a.max(b))));
    found.sort_unstable();
    found
}

#[test]
fn it_finds_the_same_pairs_as_the_slow_search() {
    let mut random = Pcg32::new(3);
    let mut grid = HashGrid::default();
    // Few points in a small table, many points in few cells, and a cloud far away from 0.
    for (count, size, center) in [(5, 3.0, 0.0), (300, 1.0, 0.0), (400, 9.0, -2000.0)] {
        for _ in 0..10 {
            let mut place = || size * (random.unit_f32() - 0.5) + center;
            let points: Vec<_> = (0..count).map(|_| [place(), place(), place()]).collect();
            for (cell, reach) in [(0.5, 0.5), (0.7, 0.3)] {
                grid.rebuild(&points, cell);
                let fast = fast_pairs(&grid, &points, reach);
                assert_eq!(fast, slow_pairs(&points, reach));
            }
        }
    }
}

#[test]
fn a_visit_sees_each_near_point_once() {
    let mut random = Pcg32::new(4);
    let points: Vec<_> = (0..200)
        .map(|_| [0; 3].map(|_| 4.0 * random.unit_f32() - 2.0))
        .collect();
    let mut grid = HashGrid::default();
    grid.rebuild(&points, 0.8);
    for point in &points {
        let mut seen = vec![0; points.len()];
        grid.visit_near(*point, |i| seen[i as usize] += 1);
        for (count, other) in seen.iter().zip(&points) {
            assert!(*count <= 1);
            assert!(*count == 1 || distance([*point, *other]) > 0.8);
        }
    }
}

#[test]
fn the_work_grows_with_the_number_of_points_only() {
    let mut random = Pcg32::new(5);
    let mut tested = |count: usize| {
        // The same number of points for each cell.
        let size = (count as f32).cbrt();
        let points: Vec<_> = (0..count)
            .map(|_| [0; 3].map(|_| size * random.unit_f32()))
            .collect();
        let mut grid = HashGrid::default();
        grid.rebuild(&points, 1.0);
        grid.visit_pairs(&points, 1.0, |_, _| {}) as f64 / count as f64
    };
    let (few, many) = (tested(1_000), tested(16_000));
    assert!(many < 14.0 && many / few < 1.3, "{few} {many}");
}

#[test]
fn the_table_covers_all_points() {
    let points = [[0.1, 0.1, 0.0], [2.1, 0.0, 0.0], [0.2, 0.3, 0.0]];
    let mut grid = HashGrid::default();
    grid.rebuild(&points, 1.0);
    assert_eq!(grid.starts().len(), 5);
    assert_eq!(grid.starts()[0], 0);
    assert_eq!(grid.starts()[4], 3);
    let order: Vec<_> = grid.sorted().collect();
    let slot = grid.slot(grid.cell(points[0]));
    let range = grid.starts()[slot] as usize..grid.starts()[slot + 1] as usize;
    assert!(order[range.clone()].contains(&0) && order[range].contains(&2));
    // Below zero, a cell must not be larger than the others.
    assert_eq!(grid.cell([-0.5, 0.5, -1.0]), [-1, 0, -1]);

    grid.rebuild(&[], 1.0);
    grid.visit_near([0.0; 3], |_| unreachable!());
    assert_eq!(grid.visit_pairs(&[], 1.0, |_, _| unreachable!()), 0);
}
