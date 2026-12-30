//! Heat on a surface, distances along it, and shortest ways.

mod common;

use common::{noise, rough_ball};
use geometry::geodesic::{
    nested_dissection, HeatFlow, HeatMethod, SparseCholesky, SurfacePaths, SurfacePoint,
    SymmetricMatrix,
};
use geometry::TriMesh;

fn at(mesh: &TriMesh, vertex: usize) -> SurfacePoint {
    SurfacePoint::at_vertex(mesh, vertex).unwrap()
}

/// A point somewhere on the mesh, the same on every run.
fn somewhere(mesh: &TriMesh, i: usize) -> SurfacePoint {
    let part = |k: usize| 0.5 + 0.5 * f64::from(noise(4 * i + k));
    let triangle = ((part(0) * mesh.num_triangles() as f64) as usize).min(mesh.num_triangles() - 1);
    let [a, b, c] = [1, 2, 3].map(|k| part(k) + 1e-3);
    SurfacePoint {
        triangle,
        weights: [a, b, c].map(|w| w / (a + b + c)),
    }
}

fn apart(p: [f64; 3], q: [f64; 3]) -> f64 {
    (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt()
}

fn place(mesh: &TriMesh, v: usize) -> [f64; 3] {
    mesh.positions[v].map(f64::from)
}

/// A square sheet from 0 to 1 with `n` cells per side, whose inner vertices are moved by up to
/// `uneven` of a cell. That also gives triangles with wide angles. From 0.25 on, some would flip.
fn sheet(n: usize, uneven: f32) -> TriMesh {
    let at = |i: usize, j: usize| (j * (n + 1) + i) as u32;
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let inner = |v: usize| v > 0 && v < n;
            let shift = |along: bool, k: usize| {
                let by = noise(k + 2 * at(i, j) as usize);
                if along {
                    uneven * by
                } else {
                    0.0
                }
            };
            let x = i as f32 + shift(inner(i), 0);
            let y = j as f32 + shift(inner(j), 1);
            positions.push([x / n as f32, y / n as f32, 0.0]);
            if i < n && j < n {
                let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                indices.extend(if (i + j) % 2 == 0 {
                    [[a, b, c], [a, c, d]]
                } else {
                    [[a, b, d], [b, c, d]]
                });
            }
        }
    }
    TriMesh::from_positions_and_indices(positions, indices).unwrap()
}

/// Every triangle cut into four at the middles of its sides.
fn quartered(mesh: &TriMesh) -> TriMesh {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for i in 0..mesh.num_triangles() {
        let [a, b, c] = mesh.triangle(i);
        let middle = |p: [f32; 3], q: [f32; 3]| [0, 1, 2].map(|k| 0.5 * (p[k] + q[k]));
        let [d, e, f] = [middle(a, b), middle(b, c), middle(c, a)];
        for t in [[a, d, f], [d, b, e], [f, e, c], [d, e, f]] {
            let first = positions.len() as u32;
            positions.extend(t);
            indices.push([first, first + 1, first + 2]);
        }
    }
    TriMesh::from_positions_and_indices(positions, indices).unwrap()
}

/// Largest and average error of the distances to a vertex, relative to the largest distance.
fn errors(mesh: &TriMesh, source: usize, truth: impl Fn([f64; 3]) -> f64) -> (f64, f64) {
    let method = HeatMethod::new(mesh).unwrap();
    let distance = method.distances(&[at(mesh, source)]).unwrap().distance;
    let all = (0..mesh.num_vertices()).map(|v| (distance[v], truth(place(mesh, v))));
    let largest = all.clone().fold(0.0, |m: f64, (_, t)| m.max(t));
    let each: Vec<f64> = all.map(|(d, t)| (d - t).abs() / largest).collect();
    let mean = each.iter().sum::<f64>() / each.len() as f64;
    (each.into_iter().fold(0.0, f64::max), mean)
}

#[test]
fn distances_on_a_ball_get_better_with_finer_triangles() {
    let radius = 2.0;
    let mut before = (f64::INFINITY, f64::INFINITY);
    for (subdivisions, limit) in [(2, 0.06), (3, 0.03), (4, 0.015)] {
        let ball = TriMesh::icosphere(radius as f32, subdivisions);
        let p = place(&ball, 0);
        let along_the_ball = |q: [f64; 3]| {
            let cosine = (0..3).map(|k| p[k] * q[k]).sum::<f64>() / (radius * radius);
            radius * cosine.clamp(-1.0, 1.0).acos()
        };
        let (largest, mean) = errors(&ball, 0, along_the_ball);
        assert!(largest < limit, "{subdivisions}: {largest}");
        assert!(
            mean < 0.7 * before.1,
            "{subdivisions}: {mean}, was {}",
            before.1
        );
        before = (largest, mean);
    }
}

#[test]
fn the_distance_of_a_point_is_between_those_of_the_corners() {
    let ball = rough_ball(3, 0.05);
    let field = HeatMethod::new(&ball).unwrap();
    let field = field.distances(&[at(&ball, 0)]).unwrap();
    for vertex in [0, 5, 100] {
        let found = field.at(&ball, &at(&ball, vertex)).unwrap();
        assert!((found - field.distance[vertex]).abs() < 1e-12);
    }
    for i in 0..50 {
        let point = somewhere(&ball, i);
        let corners = ball.indices[point.triangle].map(|v| field.distance[v as usize]);
        let (low, high) = corners
            .iter()
            .fold((f64::MAX, 0.0_f64), |(a, b), d| (a.min(*d), b.max(*d)));
        let found = field.at(&ball, &point).unwrap();
        assert!((low - 1e-12..=high + 1e-12).contains(&found), "{i}");
    }
    let nowhere = SurfacePoint {
        triangle: ball.num_triangles(),
        weights: [1.0, 0.0, 0.0],
    };
    assert_eq!(field.at(&ball, &nowhere), None);
}

#[test]
fn distances_in_a_flat_sheet_are_straight_lines() {
    for (uneven, limit) in [(0.0, 0.035), (0.24, 0.035)] {
        let mut before = f64::INFINITY;
        for n in [10, 20, 40] {
            let mesh = sheet(n, uneven);
            let middle = (n + 1) * (n / 2) + n / 2;
            let p = place(&mesh, middle);
            let (largest, mean) = errors(&mesh, middle, |q| apart(p, q));
            assert!(mean < before, "{uneven} {n}: {mean}");
            before = mean;
            if n == 40 {
                assert!(largest < limit, "{uneven}: {largest}");
            }
        }
    }
}

#[test]
fn the_way_back_is_as_long() {
    let mesh = rough_ball(4, 0.05);
    let method = HeatMethod::new(&mesh).unwrap();
    for i in 0..10 {
        let (a, b) = (37 * i, 2500 - 41 * i);
        let there = method.distances(&[at(&mesh, a)]).unwrap().distance[b];
        let back = method.distances(&[at(&mesh, b)]).unwrap().distance[a];
        assert!((there - back).abs() < 0.03 * there, "{there} and {back}");
    }
}

#[test]
fn several_sources_give_the_distance_to_the_closest() {
    let mesh = sheet(30, 0.2);
    let method = HeatMethod::new(&mesh).unwrap();
    let ends = [0, 30, 31 * 31 - 1].map(|v| at(&mesh, v));
    let together = method.distances(&ends).unwrap().distance;
    for (v, found) in together.iter().enumerate() {
        let truth = [0, 30, 31 * 31 - 1]
            .map(|e| apart(place(&mesh, e), place(&mesh, v)))
            .into_iter()
            .fold(f64::INFINITY, f64::min);
        assert!((found - truth).abs() < 0.06, "{v}: {} {truth}", found);
    }
}

#[test]
fn no_heat_gets_lost_for_steps_of_any_size() {
    let shapes = [
        TriMesh::icosphere(1.0, 3),
        TriMesh::torus(1.0, 0.3, 40, 16),
        sheet(12, 0.24),
        rough_ball(3, 0.2),
    ];
    for mesh in &shapes {
        // Rounding loses a little in very long steps, where the area hardly counts in the matrix.
        for (time, lost) in [(1e-9, 1e-9), (1e-3, 1e-9), (1.0, 1e-9), (1e6, 1e-5)] {
            let mut flow = HeatFlow::new(mesh, time).unwrap();
            for i in 0..30 {
                if i < 3 {
                    flow.add(somewhere(mesh, i), 2.0).unwrap();
                }
                flow.step();
            }
            assert!(
                (flow.total() - 6.0).abs() < lost,
                "{time}: {}",
                flow.total()
            );
            let t = flow.temperatures();
            assert!(t.iter().all(|t| t.is_finite()), "{time}");
            if time > 1e3 {
                // After such a long step the heat is even: its amount divided by the area.
                let even = 6.0 / f64::from(mesh.area());
                assert!(t.iter().all(|t| (t - even).abs() < 1e-3 * even), "{time}");
            }
        }
    }
}

#[test]
fn strange_meshes_give_an_error_or_a_number() {
    let empty = TriMesh::new();
    assert!(HeatMethod::new(&empty).is_err() && HeatFlow::new(&empty, 1.0).is_err());
    assert!(SurfacePaths::new(&empty).is_err());

    let ball = TriMesh::icosphere(1.0, 2);
    let join = |a: &TriMesh, b: &TriMesh| {
        let mut both = a.clone();
        let first = a.positions.len() as u32;
        both.positions.extend(&b.positions);
        both.indices
            .extend(b.indices.iter().map(|t| t.map(|v| v + first)));
        both
    };
    let one = |corners: [[f32; 3]; 3]| {
        TriMesh::from_positions_and_indices(corners.to_vec(), vec![[0, 1, 2]]).unwrap()
    };
    let triangle = one([[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let line = one([[0.0; 3], [1.0, 0.0, 0.0], [3.0, 0.0, 0.0]]);
    let point = one([[1.0; 3]; 3]);
    let needle = one([[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1e-7, 0.0]]);
    // Two caps with angles of almost half a turn, back to back.
    let caps = TriMesh::from_positions_and_indices(
        vec![
            [-1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1e-3, 0.0],
            [0.0, -1e-3, 0.0],
        ],
        vec![[0, 1, 2], [1, 0, 3]],
    )
    .unwrap();
    let mut spare = ball.clone();
    spare.positions.push([9.0; 3]);
    let mut book = triangle.clone(); // Three pages at one edge.
    book.positions.extend([[0.0, -1.0, 0.0], [0.0, 0.0, 1.0]]);
    book.indices.extend([[1, 0, 3], [0, 1, 4]]);
    let mut turned = sheet(6, 0.0); // Neighbors that do not agree on the front.
    turned
        .indices
        .iter_mut()
        .step_by(3)
        .for_each(|t| t.swap(0, 1));
    let long = TriMesh::cylinder(0.01, 1.0, 3).map_positions(|p| [p[0], 1e4 * p[1], p[2]]);
    let tiny = ball.map_positions(|p| p.map(|v| 1e-30 * v));
    let huge = ball.map_positions(|p| p.map(|v| 1e30 * v));
    // A flat triangle in the side of a ball.
    let mut split = ball.clone();
    let [a, b, c] = split.indices[7];
    let [p, q] = [a, b].map(|v| split.positions[v as usize]);
    split.positions.push([0, 1, 2].map(|k| 0.5 * (p[k] + q[k])));
    let new = split.positions.len() as u32 - 1;
    split.indices[7] = [a, new, c];
    split.indices.extend([[new, b, c], [a, b, new]]);

    let far = ball.map_positions(|p| [p[0] + 5.0, p[1], p[2]]);
    for (name, mesh) in [
        ("triangle", triangle),
        ("line", line),
        ("point", point),
        ("needle", needle),
        ("caps", caps),
        ("spare vertex", spare),
        ("three pages", book),
        ("turned", turned),
        ("long", long),
        ("tiny", tiny),
        ("huge", huge),
        ("flat triangle", split),
        ("two balls", join(&ball, &far)),
        (
            "not a number",
            ball.map_positions(|p| [p[0], f32::NAN, p[2]]),
        ),
    ] {
        let Ok(method) = HeatMethod::new(&mesh) else {
            assert!(["point", "not a number"].contains(&name), "{name}");
            assert!(HeatFlow::new(&mesh, 1.0).is_err() && SurfacePaths::new(&mesh).is_err());
            continue;
        };
        let source = somewhere(&mesh, 1);
        let field = method.distances(&[source]).unwrap();
        let size = mesh.bounds().unwrap();
        let size = f64::from((0..3).map(|k| size.max[k] - size.min[k]).sum::<f32>());
        assert_eq!(field.distance.len(), mesh.num_vertices());
        let mut unreachable = 0;
        for d in &field.distance {
            assert!(*d >= 0.0, "{name}: {d}");
            assert!(d.is_infinite() || *d < 4.0 * size, "{name}: {d}");
            unreachable += usize::from(d.is_infinite());
        }
        let expected = match name {
            "spare vertex" => 1,
            "two balls" => ball.num_vertices(),
            _ => 0,
        };
        assert_eq!(unreachable, expected, "{name}");
        let paths = SurfacePaths::new(&mesh).unwrap();
        for i in 2..12 {
            let to = somewhere(&mesh, i);
            let along = paths.along_edges(source, to).unwrap().length;
            let short = paths.shortest(source, to, &field.distance).unwrap().length;
            let straight = apart(source.position(&mesh), to.position(&mesh));
            assert!(short <= along + 1e-9 * size, "{name}: {short} {along}");
            assert!(
                short >= straight - 1e-9 * size,
                "{name}: {short} {straight}"
            );
        }
        let mut flow = HeatFlow::new(&mesh, size * size).unwrap();
        flow.add(source, 1.0).unwrap();
        flow.step();
        assert!(
            (flow.total() - 1.0).abs() < 1e-4,
            "{name}: {}",
            flow.total()
        );
    }
}

#[test]
fn wrong_input_is_an_error() {
    let ball = TriMesh::icosphere(1.0, 1);
    let mut method = HeatMethod::new(&ball).unwrap();
    assert!(method.distances(&[]).is_err());
    for (triangle, weights) in [
        (80, [1.0, 0.0, 0.0]),
        (0, [0.5, 0.0, 0.0]),
        (0, [-1.0, 1.0, 1.0]),
        (0, [f64::NAN, 0.5, 0.5]),
    ] {
        assert!(method
            .distances(&[SurfacePoint { triangle, weights }])
            .is_err());
    }
    for time in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(method.set_time(time).is_err() && HeatFlow::new(&ball, time).is_err());
    }
    let paths = SurfacePaths::new(&ball).unwrap();
    assert!(paths.shortest(at(&ball, 0), at(&ball, 5), &[0.0]).is_err());
    let mut broken = ball.clone();
    broken.indices[3][1] = 999;
    assert!(HeatMethod::new(&broken).is_err());
}

#[test]
fn a_long_strip_does_not_run_out_of_heat() {
    // 3000 triangles in a row. With the usual time, heat at the end would be 10⁻⁶⁰⁰.
    let n = 1500;
    let positions = (0..2 * (n + 1))
        .map(|i| [(i / 2) as f32, (i % 2) as f32, 0.0])
        .collect();
    let indices = (0..2 * n as u32)
        .map(|i| {
            if i % 2 == 0 {
                [i, i + 2, i + 1]
            } else {
                [i, i + 1, i + 2]
            }
        })
        .collect();
    let mesh = TriMesh::from_positions_and_indices(positions, indices).unwrap();
    let field = HeatMethod::new(&mesh)
        .unwrap()
        .distances(&[at(&mesh, 0)])
        .unwrap();
    let end = field.distance[2 * n];
    assert!((end - n as f64).abs() < 0.01 * n as f64, "{end}");
}

#[test]
fn more_time_makes_the_distance_worse() {
    let mesh = sheet(30, 0.2);
    let mut method = HeatMethod::new(&mesh).unwrap();
    let mut before = 0.0;
    for time in [1.0, 10.0, 100.0, 1000.0] {
        method.set_time(time).unwrap();
        let distance = method.distances(&[at(&mesh, 100)]).unwrap().distance;
        let off = |v: usize| (distance[v] - apart(place(&mesh, 100), place(&mesh, v))).abs();
        let mean = (0..distance.len()).map(off).sum::<f64>() / distance.len() as f64;
        assert!(mean > before && mean < 0.3, "{time}: {mean}");
        before = mean;
    }
}

#[test]
fn the_shortest_way_in_a_flat_sheet_is_a_straight_line() {
    let mesh = sheet(25, 0.24);
    let method = HeatMethod::new(&mesh).unwrap();
    let paths = SurfacePaths::new(&mesh).unwrap();
    for i in 0..60 {
        let (from, to) = (somewhere(&mesh, 2 * i), somewhere(&mesh, 2 * i + 1));
        let distance = method.distances(&[from]).unwrap().distance;
        let path = paths.shortest(from, to, &distance).unwrap();
        let straight = apart(from.position(&mesh), to.position(&mesh));
        assert!(
            (path.length - straight).abs() < 1e-6,
            "{i}: {} {straight}",
            path.length
        );
        // The start does not matter in a flat sheet, so a useless guide gives the same line.
        let bad: Vec<f64> = (0..distance.len())
            .map(|v| f64::from(noise(v)).abs())
            .collect();
        let same = paths.shortest(from, to, &bad).unwrap();
        assert!(
            (same.length - straight).abs() < 1e-6,
            "{i}: {}",
            same.length
        );
    }
}

#[test]
fn shortest_ways_over_a_box_match_its_unfoldings() {
    // A flat box, cut into small triangles. Every way unfolds into a plane.
    let mut block = TriMesh::cuboid([1.0, 0.25, 1.0]);
    for _ in 0..4 {
        block = quartered(&block);
    }
    let method = HeatMethod::new(&block).unwrap();
    let paths = SurfacePaths::new(&block).unwrap();
    let on = |x: f64, z: f64, up: f64| {
        SurfacePoint::under_ray(&block, [x, 5.0 * up, z], [0.0, -up, 0.0]).unwrap()
    };
    for i in 0..40 {
        let [x, z, u, w] = [0, 1, 2, 3].map(|k| 0.95 * f64::from(noise(4 * i + k)));
        let (from, to) = (on(x, z, 1.0), on(u, w, -1.0));
        // From the top to the bottom, straight over one of the four sides.
        let over = [
            (2.0 - x - u, w - z),
            (2.0 + x + u, w - z),
            (2.0 - z - w, u - x),
            (2.0 + z + w, u - x),
        ];
        let over = over.map(|(a, b)| (a + 0.5).hypot(b));
        let distance = method.distances(&[from]).unwrap().distance;
        let path = paths.shortest(from, to, &distance).unwrap();
        let least = over.into_iter().fold(f64::INFINITY, f64::min);
        // Over two sides in a row it can be a little shorter still. And if two ways are almost
        // equal, the distances from the heat may choose the wrong one.
        assert!(path.length > 0.9 * least, "{i}: {} {over:?}", path.length);
        assert!(path.length < 1.03 * least, "{i}: {} {over:?}", path.length);
        let known = over.iter().any(|o| (o - path.length).abs() < 1e-6);
        assert!(
            known || path.length < least,
            "{i}: {} {over:?}",
            path.length
        );
    }
}

#[test]
fn shortest_ways_agree_with_the_distances() {
    // The distances from the heat are off by about one edge.
    for (name, mesh, edge) in [
        ("ball", TriMesh::icosphere(1.0, 4), 0.07),
        ("rough ball", rough_ball(4, 0.04), 0.08),
        ("ring", TriMesh::torus(1.0, 0.4, 96, 40), 0.08),
    ] {
        let method = HeatMethod::new(&mesh).unwrap();
        let paths = SurfacePaths::new(&mesh).unwrap();
        for i in 0..25 {
            let from = somewhere(&mesh, i);
            let distance = method.distances(&[from]).unwrap().distance;
            for j in 0..4 {
                let to = somewhere(&mesh, 1000 + 4 * i + j);
                let t = mesh.indices[to.triangle].map(|v| distance[v as usize]);
                let heat: f64 = (0..3).map(|k| to.weights[k] * t[k]).sum();
                let path = paths.shortest(from, to, &distance).unwrap();
                let along = paths.along_edges(from, to).unwrap();
                assert!(path.length <= along.length + 1e-12, "{name} {i} {j}");
                assert!(
                    (path.length - heat).abs() < 0.01 * path.length + 1.5 * edge,
                    "{name} {i} {j}: {} {heat}",
                    path.length
                );
                assert_eq!(path.points[0], from.position(&mesh));
                assert_eq!(*path.points.last().unwrap(), to.position(&mesh));
                if name == "ball" {
                    let [p, q] = [from, to].map(|s| s.position(&mesh));
                    let cosine = (0..3).map(|k| p[k] * q[k]).sum::<f64>()
                        / (apart(p, [0.0; 3]) * apart(q, [0.0; 3]));
                    assert!((path.length - cosine.acos()).abs() < 0.004, "{i} {j}");
                }
            }
        }
    }
}

#[test]
fn sparse_factors_solve_random_systems() {
    for n in [1, 2, 7, 60, 300] {
        // Random links, and enough on the diagonal to make it positive.
        let mut rows = vec![std::collections::BTreeMap::new(); n];
        for i in 0..3 * n {
            let pick = |k: usize| (noise(2 * i + k).abs() * n as f32) as usize % n;
            let (a, b, value) = (pick(0), pick(1), f64::from(noise(9000 + i)));
            if a != b {
                *rows[a].entry(b).or_insert(0.0) += value;
                *rows[b].entry(a).or_insert(0.0) += value;
            }
        }
        let mut matrix = SymmetricMatrix {
            starts: vec![0],
            ..Default::default()
        };
        for (i, row) in rows.iter_mut().enumerate() {
            let sum: f64 = row.values().map(|v: &f64| v.abs()).sum();
            row.insert(i, 0.1 + sum);
            matrix.columns.extend(row.keys().map(|c| *c as u32));
            matrix.values.extend(row.values());
            matrix.starts.push(matrix.columns.len());
        }
        let places: Vec<[f64; 3]> = (0..n)
            .map(|i| [0, 1, 2].map(|k| f64::from(noise(3 * i + k))))
            .collect();
        let order = nested_dissection(&matrix, &places);
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert!(sorted.into_iter().eq(0..n as u32), "every unknown once");
        let want: Vec<f64> = (0..n).map(|i| f64::from(noise(77 + i))).collect();
        let right: Vec<f64> = (0..n)
            .map(|i| matrix.row(i).map(|(j, v)| v * want[j]).sum())
            .collect();
        let factor = SparseCholesky::new(&matrix, &order).unwrap();
        for (x, y) in factor.solve(&right).iter().zip(&want) {
            assert!((x - y).abs() < 1e-9, "{n}: {x} {y}");
        }
    }
    // Not positive, and orders that are no orders.
    let one = SymmetricMatrix {
        starts: vec![0, 1],
        columns: vec![0],
        values: vec![-1.0],
    };
    assert!(SparseCholesky::new(&one, &[0]).is_err());
    for order in [&[][..], &[1], &[0, 0]] {
        assert!(SparseCholesky::new(&one, order).is_err());
    }
}
