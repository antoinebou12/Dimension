use algorithms::shapes::subdivision::{Edge, Mesh, MeshError};
use algorithms::statistic::random::Pcg32;
use std::collections::BTreeSet;

type Points = Vec<[f64; 3]>;

fn from_cubes(cubes: &[[i32; 3]]) -> Mesh {
    Mesh::around_cubes(cubes).unwrap()
}

fn cube() -> Mesh {
    from_cubes(&[[0, 0, 0]])
}

/// Eight cubes around a hole.
fn frame() -> Mesh {
    let cells = (0..9).filter(|&i| i != 4).map(|i| [i % 3, i / 3, 0]);
    from_cubes(&cells.collect::<Vec<_>>())
}

fn tetrahedron() -> Mesh {
    let points = [
        [1.0, 1.0, 1.0],
        [1.0, -1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
    ];
    Mesh::new(&points, &[[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]]).unwrap()
}

/// A prism with five sides, and a house with a roof of triangles next to larger faces.
fn mixed() -> Mesh {
    let ring = |z: f64| {
        (0..5).map(move |i| {
            let (y, x) = (f64::from(i) * 1.2566).sin_cos();
            [x, y, z]
        })
    };
    let mut points: Points = ring(0.0).chain(ring(1.0)).collect();
    points.push([0.0, 0.1, 2.0]);
    let mut faces = vec![vec![4, 3, 2, 1, 0]];
    for i in 0..5 {
        let next = (i + 1) % 5;
        faces.push(vec![i, next, next + 5, i + 5]);
        faces.push(vec![i + 5, next + 5, 10]);
    }
    Mesh::new(&points, &faces).unwrap()
}

/// A net of `size` × `size` points with a height for each. Its x and y are the numbers of the
/// column and the row.
fn net(size: u32, height: impl Fn(u32, u32) -> f64) -> Mesh {
    let place = |i: u32| (i % size, i / size);
    let points: Points = (0..size * size)
        .map(place)
        .map(|(x, y)| [f64::from(x), f64::from(y), height(x, y)])
        .collect();
    let cells = (0..size * size).filter(|&i| i % size + 1 < size && i / size + 1 < size);
    let faces: Vec<_> = cells.map(|i| [i, i + 1, i + size + 1, i + size]).collect();
    Mesh::new(&points, &faces).unwrap()
}

fn wild(size: u32, seed: u64) -> (Mesh, Points) {
    let mut random = Pcg32::new(seed);
    let heights: Vec<f64> = (0..size * size)
        .map(|_| random.unit() * 4.0 - 2.0)
        .collect();
    let mesh = net(size, |x, y| heights[(y * size + x) as usize]);
    let points = mesh.points().to_vec();
    (mesh, points)
}

fn shapes() -> [(&'static str, Mesh, i64); 6] {
    [
        ("cube", cube(), 2),
        ("tetrahedron", tetrahedron(), 2),
        ("mixed", mixed(), 2),
        ("frame", frame(), 0),
        (
            "two holes",
            from_cubes(&[
                [0, 0, 0],
                [1, 0, 0],
                [2, 0, 0],
                [3, 0, 0],
                [4, 0, 0],
                [0, 1, 0],
                [2, 1, 0],
                [4, 1, 0],
                [0, 2, 0],
                [1, 2, 0],
                [2, 2, 0],
                [3, 2, 0],
                [4, 2, 0],
            ]),
            -2,
        ),
        ("net", net(4, |x, y| f64::from(x * y)), 1),
    ]
}

/// For each point, whether it is on the border.
fn border(mesh: &Mesh) -> Vec<bool> {
    let mut faces_at = vec![0; mesh.points().len()];
    mesh.faces()
        .flatten()
        .for_each(|&i| faces_at[i as usize] += 1);
    let edges = mesh.edges_at_points().into_iter();
    edges
        .zip(faces_at)
        .map(|(edges, faces)| edges != faces)
        .collect()
}

fn far(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f64::max)
}

fn sharpen(mesh: &mut Mesh, sharpness: f64, choose: impl Fn([f64; 3], [f64; 3]) -> bool) -> usize {
    let points = mesh.points().to_vec();
    let mut count = 0;
    for ([a, b], value) in mesh.sharpness_mut() {
        if choose(points[a as usize], points[b as usize]) {
            *value = sharpness;
            count += 1;
        }
    }
    count
}

fn rounds(mesh: &Mesh, count: usize) -> Mesh {
    (0..count).fold(mesh.clone(), |mesh, _| mesh.round())
}

#[test]
fn a_round_makes_four_corners_and_keeps_the_holes() {
    for (name, mut mesh, euler) in shapes() {
        for level in 0..3 {
            let (points, edges) = (mesh.points().len(), mesh.edges().len());
            let faces = mesh.faces().count();
            let corners: usize = mesh.faces().map(<[u32]>::len).sum();
            assert_eq!(points as i64 - edges as i64 + faces as i64, euler, "{name}");
            // Points inside with another number of edges than four. After one round, no new ones.
            let special = |mesh: &Mesh| {
                let count = mesh.edges_at_points();
                let border = border(mesh);
                count
                    .iter()
                    .zip(border)
                    .filter(|&(&n, border)| !border && n != 4)
                    .count()
            };
            let next = mesh.round();
            assert_eq!(next.points().len(), points + faces + edges, "{name}");
            assert_eq!(next.edges().len(), 2 * edges + corners, "{name}");
            assert_eq!(next.faces().count(), corners, "{name}");
            assert!(next.faces().all(|face| face.len() == 4), "{name}");
            if level > 0 {
                assert_eq!(special(&next), special(&mesh), "{name}");
            }
            // The edges are the same as if they were searched for.
            let faces: Vec<_> = next.faces().collect();
            let again = Mesh::new(next.points(), &faces).unwrap();
            let sorted = |mesh: &Mesh| {
                let ends = |edge: &Edge| {
                    (
                        edge.ends[0].min(edge.ends[1]),
                        edge.ends[0].max(edge.ends[1]),
                    )
                };
                mesh.edges().iter().map(ends).collect::<BTreeSet<_>>()
            };
            assert_eq!(sorted(&again), sorted(&next), "{name}");
            mesh = next;
        }
    }
}

/// The weights of the four points around a place on a curve of cubic B-splines.
fn b_spline(t: f64) -> [f64; 4] {
    [
        (1.0 - t).powi(3) / 6.0,
        (3.0 * t.powi(3) - 6.0 * t * t + 4.0) / 6.0,
        (-3.0 * t.powi(3) + 3.0 * t * t + 3.0 * t + 1.0) / 6.0,
        t.powi(3) / 6.0,
    ]
}

/// Height of the bicubic B-spline surface over a net at a place.
fn surface(points: &[[f64; 3]], size: usize, x: f64, y: f64) -> f64 {
    let [column, row] = [x, y].map(|v| (v.floor() as usize).min(size - 3));
    let (across, up) = (b_spline(x - column as f64), b_spline(y - row as f64));
    let mut height = 0.0;
    for j in 0..4 {
        for i in 0..4 {
            height += across[i] * up[j] * points[(row + j - 1) * size + column + i - 1][2];
        }
    }
    height
}

#[test]
fn on_a_net_the_limit_is_the_bicubic_b_spline_surface() {
    let size = 7;
    let (mesh, points) = wild(size, 5);
    // One point: 1/6, 4/6 and 1/6 in both directions.
    let near = |i: i32, j: i32| points[((3 + j) * size as i32 + 3 + i) as usize][2];
    let mut height = 0.0;
    for (j, up) in [(-1, 1.0 / 6.0), (0, 4.0 / 6.0), (1, 1.0 / 6.0)] {
        for (i, across) in [(-1, 1.0 / 6.0), (0, 4.0 / 6.0), (1, 1.0 / 6.0)] {
            height += up * across * near(i, j);
        }
    }
    let limit = mesh.limit_point((3 * size + 3) as usize);
    assert!(far(limit, [3.0, 3.0, height]) < 1e-14, "{limit:?} {height}");
    // All points after two rounds that are far enough from the border.
    let fine = rounds(&mesh, 2);
    let mut count = 0;
    for (i, &[x, y, _]) in fine.points().iter().enumerate() {
        if [x, y].iter().all(|v| (1.0..=5.0).contains(v)) {
            let limit = fine.limit_point(i);
            let wanted = [x, y, surface(&points, size as usize, x, y)];
            assert!(far(limit, wanted) < 1e-13, "{limit:?} {wanted:?}");
            count += 1;
        }
    }
    assert_eq!(count, 17 * 17);
}

#[test]
fn weights_are_the_ones_of_the_paper() {
    let mesh = net(5, |_, _| 0.0);
    let old = 25;
    let sorted = |new: usize| {
        let mut all: Vec<f64> = mesh.weights(new);
        assert!((all.iter().sum::<f64>() - 1.0).abs() < 1e-15);
        all.retain(|&w| w != 0.0);
        all.sort_by(f64::total_cmp);
        all
    };
    // The point in the middle of the net, a face next to it, and an edge.
    let point = [[1.0 / 64.0; 4], [3.0 / 32.0; 4]].concat();
    assert_eq!(sorted(12), [point, vec![9.0 / 16.0]].concat());
    assert_eq!(sorted(old + 5), [0.25; 4]);
    let edge = mesh
        .edges()
        .iter()
        .position(|e| e.ends == [11, 12])
        .unwrap();
    assert_eq!(
        sorted(old + 16 + edge),
        [1.0 / 16.0, 1.0 / 16.0, 1.0 / 16.0, 1.0 / 16.0, 0.375, 0.375]
    );
    // On the border: a curve with 1/8, 6/8 and 1/8. The four corners stay.
    assert_eq!(sorted(2), [0.125, 0.125, 0.75]);
    assert_eq!(sorted(24), [1.0]);
    // All rules take averages: no weight is negative, and together they are 1.
    for (name, mesh, _) in shapes() {
        for new in 0..mesh.round().points().len() {
            let weights = mesh.weights(new);
            assert!((weights.iter().sum::<f64>() - 1.0).abs() < 1e-14, "{name}");
            assert!(weights.iter().all(|&w| w >= 0.0), "{name}");
        }
    }
}

#[test]
fn moving_first_or_last_is_the_same() {
    // Turn, stretch, shear and shift.
    let moved = |p: [f64; 3]| {
        [
            2.0 * p[0] - 0.5 * p[1] + 7.0,
            0.3 * p[0] + p[1] + 0.25 * p[2] - 2.0,
            -p[0] + 0.1 * p[1] + 3.0 * p[2],
        ]
    };
    for (name, mut mesh, _) in shapes() {
        sharpen(&mut mesh, 1.5, |a, b| a[2] == b[2]);
        let after = rounds(&mesh, 3);
        mesh.points_mut().iter_mut().for_each(|p| *p = moved(*p));
        let before = rounds(&mesh, 3);
        for (&a, &b) in after.points().iter().zip(before.points()) {
            assert!(far(moved(a), b) < 1e-12, "{name}");
        }
    }
}

#[test]
fn flat_stays_flat() {
    let mesh = rounds(&net(5, |x, y| 0.5 * f64::from(x) - 2.0 * f64::from(y)), 3);
    for (i, &[x, y, z]) in mesh.points().iter().enumerate() {
        assert!((z - (0.5 * x - 2.0 * y)).abs() < 1e-13);
        let [x, y, z] = mesh.limit_point(i);
        assert!((z - (0.5 * x - 2.0 * y)).abs() < 1e-13);
    }
    // A closed shape with a flat side that has sharp edges around it.
    let mut cube = cube();
    assert_eq!(
        sharpen(&mut cube, f64::INFINITY, |a, b| a[2] == 1.0 && b[2] == 1.0),
        4
    );
    let cube = rounds(&cube, 4);
    let on_top = cube.points().iter().filter(|p| p[2] == 1.0).count();
    // One of six sides with 16 × 16 faces.
    assert_eq!(on_top, 17 * 17);
}

#[test]
fn a_point_goes_where_the_limit_says() {
    let mut all: Vec<_> = shapes()
        .into_iter()
        .map(|(name, mesh, _)| (name, mesh))
        .collect();
    for (name, sharpness) in [
        ("round", 0.7),
        ("sharp", 2.0),
        ("always sharp", f64::INFINITY),
    ] {
        let mut mesh = frame();
        assert_eq!(
            sharpen(&mut mesh, sharpness, |a, b| a[2] == 1.0
                && b[2] == 1.0
                && a[0] == b[0]),
            12
        );
        all.push((name, mesh));
        // A line of sharp edges that ends on the way.
        let mut mesh = net(6, |x, y| f64::from((x * 7 + y * 5) % 4));
        assert_eq!(
            sharpen(&mut mesh, sharpness, |a, b| a[0] == 2.0
                && b[0] == 2.0
                && a[1] > 0.0
                && b[1] > 0.0
                && a[1] + b[1] < 7.0),
            2
        );
        all.push((name, mesh));
    }
    for (name, mesh) in all {
        let coarse = rounds(&mesh, 2);
        let fine = rounds(&coarse, 4);
        for i in 0..mesh.points().len() {
            let limit = mesh.limit_point(i);
            assert!(far(fine.points()[i], limit) < 2e-3, "{name} {i}");
            // The limit is the same from every round on.
            assert!(far(coarse.limit_point(i), limit) < 1e-12, "{name} {i}");
        }
    }
}

#[test]
fn sharpness_is_a_number_of_rounds() {
    let top = |a: [f64; 3], b: [f64; 3]| a[2] == 1.0 && b[2] == 1.0;
    for shape in [cube(), frame()] {
        let with = |sharpness: f64| {
            let mut mesh = shape.clone();
            sharpen(&mut mesh, sharpness, top);
            mesh
        };
        // Two rounds with edges that are always sharp, and then smooth ones.
        let mut by_hand = rounds(&with(f64::INFINITY), 2);
        by_hand
            .sharpness_mut()
            .for_each(|(_, sharpness)| *sharpness = 0.0);
        let by_hand = rounds(&by_hand, 2);
        assert_eq!(rounds(&with(2.0), 4).points(), by_hand.points());
        // A fraction is a mixture of its two neighbors.
        let [one, half, two] = [1.0, 1.5, 2.0].map(|s| rounds(&with(s), 4));
        for i in 0..one.points().len() {
            let [a, b, c] = [&one, &half, &two].map(|mesh| mesh.points()[i]);
            let middle = [0, 1, 2].map(|k| 0.5 * (a[k] + c[k]));
            assert!(far(b, middle) < 1e-14);
        }
        // With more sharpness, a corner at the top ends closer to its place in the cage.
        let corner = shape.points().iter().position(|p| p[2] == 1.0).unwrap();
        let height = |sharpness: f64| with(sharpness).limit_point(corner)[2];
        let heights = [0.0, 0.5, 1.0, 2.0, 3.0, f64::INFINITY].map(height);
        assert!(
            heights.windows(2).all(|pair| pair[0] < pair[1]),
            "{heights:?}"
        );
        assert!(heights[5] == 1.0);
    }
}

#[test]
fn a_line_of_sharp_edges_is_a_b_spline_curve() {
    // The surface on both sides has no influence on the line.
    let size = 7;
    let (mut mesh, points) = wild(size, 12);
    let edges = sharpen(&mut mesh, f64::INFINITY, |a, b| a[0] == 3.0 && b[0] == 3.0);
    assert_eq!(edges, 6);
    let fine = rounds(&mesh, 3);
    let mut count = 0;
    for (i, &[x, y, _]) in fine.points().iter().enumerate() {
        if x == 3.0 && (1.0..=5.0).contains(&y) {
            let row = (y.floor() as usize).min(4);
            let line =
                (0..4).map(|k| b_spline(y - row as f64)[k] * points[(row + k - 1) * 7 + 3][2]);
            let wanted = [3.0, y, line.sum()];
            assert!(far(fine.limit_point(i), wanted) < 1e-13);
            count += 1;
        }
    }
    assert_eq!(count, 33);
}

#[test]
fn wrong_faces_are_an_error() {
    let points = [
        [0.0; 3],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0; 3],
    ];
    let mesh = |faces: &[&[u32]]| Mesh::new(&points, faces).map(|_| ());
    assert_eq!(mesh(&[&[0, 1]]), Err(MeshError::NoFace(0)));
    assert_eq!(mesh(&[&[0, 1, 2], &[0, 1, 1]]), Err(MeshError::NoFace(1)));
    assert_eq!(mesh(&[&[0, 1, 5]]), Err(MeshError::NoPoint(5)));
    let three: [&[u32]; 3] = [&[0, 1, 2], &[1, 0, 3], &[0, 1, 4]];
    assert_eq!(mesh(&three), Err(MeshError::Crowded(0, 1)));
    // Two cubes that only touch at an edge.
    assert!(Mesh::around_cubes(&[[0, 0, 0], [1, 1, 0]]).is_err());
    // Nothing at all is a mesh, and points without faces stay where they are.
    assert_eq!(mesh(&[]), Ok(()));
    let lonely = Mesh::new::<[u32; 3]>(&points, &[]).unwrap();
    assert_eq!(lonely.round().points(), points);
    assert_eq!(lonely.limit_point(4), points[4]);
}

#[test]
fn normals_have_the_size_of_the_faces_and_point_outward() {
    let mut mesh = cube();
    let center = [0, 1, 2].map(|k| {
        let along = mesh.points().iter().map(|p| p[k]);
        along.sum::<f64>() / mesh.points().len() as f64
    });
    let sides = mesh.face_normals();
    for (face, normal) in mesh.faces().zip(&sides) {
        let middle = [0, 1, 2].map(|k| {
            let corners = face.iter().map(|&i| mesh.points()[i as usize][k]);
            corners.sum::<f64>() / face.len() as f64 - center[k]
        });
        // Twice the area, and away from the center, which is half a side below each face.
        let across: f64 = (0..3).map(|k| normal[k] * middle[k]).sum();
        let length = normal.iter().map(|x| x * x).sum::<f64>().sqrt();
        assert!((length - 2.0).abs() < 1e-12 && (across - 1.0).abs() < 1e-12);
    }
    // On a closed mesh, all of them together are zero, also after some rounds.
    for _ in 0..3 {
        mesh = mesh.round();
        let normals = mesh.face_normals();
        for k in 0..3 {
            assert!(normals.iter().map(|n| n[k]).sum::<f64>().abs() < 1e-12);
        }
        let corners = mesh.corner_normals(0.9);
        assert_eq!(corners.len(), mesh.faces().flatten().count());
        for normal in corners {
            assert!((normal.iter().map(|x| x * x).sum::<f64>() - 1.0).abs() < 1e-12);
        }
    }
    // The whole cube became round, so faces at the same point now share their direction.
    let smooth = mesh.corner_normals(0.5);
    let mut at = vec![None; mesh.points().len()];
    for (&point, normal) in mesh.faces().flatten().zip(smooth) {
        let first = at[point as usize].get_or_insert(normal);
        assert!((0..3).all(|k| (first[k] - normal[k]).abs() < 1e-12));
    }
}
