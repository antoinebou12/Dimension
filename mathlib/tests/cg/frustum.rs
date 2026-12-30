//! The view volume against its definition in the coordinates of the camera.

use mathlib::frustum::{
    between_lenses, clip_to_view, cube_to_world, depth_step, distance_at, is_in_view,
    project_point, squeeze_matrix,
};
use mathlib::math3d::Matrix4f;
use mathlib::{
    Perspective3, Vector3f, look_at_rh, new_orthographic, new_perspective, transform_point, vector3,
};

const NEAR: f32 = 1.5;
const FAR: f32 = 12.0;
const FOV: f32 = 0.9;
const ASPECT: f32 = 1.6;

struct Camera {
    view: Matrix4f,
    projection: Matrix4f,
    both: Matrix4f,
}

fn camera() -> Camera {
    let view = look_at_rh(
        &vector3(4.0, 3.0, 6.0),
        &vector3(0.0, 0.5, 0.0),
        &vector3(0.0, 1.0, 0.0),
    );
    let projection = new_perspective(ASPECT, FOV, NEAR, FAR);
    let both = &projection * &view;
    Camera {
        view,
        projection,
        both,
    }
}

fn array(p: &Vector3f) -> [f32; 3] {
    [p.get(0), p.get(1), p.get(2)]
}

fn distance(a: &Vector3f, b: &Vector3f) -> f32 {
    let (a, b) = (array(a), array(b));
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

fn area(polygon: &[Vector3f]) -> f32 {
    let mut total = [0.0_f32; 3];
    for pair in polygon.get(1..).unwrap_or_default().windows(2) {
        let origin = array(&polygon[0]);
        let u: [f32; 3] = std::array::from_fn(|i| pair[0].get(i) - origin[i]);
        let v: [f32; 3] = std::array::from_fn(|i| pair[1].get(i) - origin[i]);
        for i in 0..3 {
            total[i] += 0.5 * (u[(i + 1) % 3] * v[(i + 2) % 3] - u[(i + 2) % 3] * v[(i + 1) % 3]);
        }
    }
    total.iter().map(|x| x * x).sum::<f32>().sqrt()
}

#[test]
fn a_point_is_in_view_if_it_is_between_the_planes_and_the_sides() {
    let Camera { view, both, .. } = camera();
    let half_height = (FOV / 2.0).tan();
    let mut seen = 0;
    for i in 0..13 {
        for j in 0..13 {
            for k in 0..13 {
                let p = vector3(i as f32 - 6.1, j as f32 - 5.9, k as f32 - 5.2);
                let v = transform_point(&view, &p);
                let depth = -v.get(2);
                let expected = (NEAR..=FAR).contains(&depth)
                    && v.get(1).abs() <= depth * half_height
                    && v.get(0).abs() <= depth * half_height * ASPECT;
                assert_eq!(is_in_view(&both, &p), expected, "{:?}", array(&p));
                seen += usize::from(expected);
            }
        }
    }
    assert!(seen > 50, "{seen}");
}

#[test]
fn the_corners_of_the_cube_are_the_corners_of_the_frustum() {
    let Camera {
        view, projection, ..
    } = camera();
    for (z, depth) in [(-1.0, NEAR), (1.0, FAR)] {
        let corner = cube_to_world(&view, &projection, &vector3(1.0, 1.0, z));
        let v = transform_point(&view, &corner);
        let height = depth * (FOV / 2.0).tan();
        let known = vector3(height * ASPECT, height, -depth);
        assert!(distance(&v, &known) < 1e-3, "{:?}", array(&v));
    }
}

#[test]
fn a_projected_point_knows_its_distance() {
    let Camera { view, both, .. } = camera();
    let p = vector3(-0.7, 1.2, 0.9);
    let seen = transform_point(&view, &p);
    let [x, y, _, w] = project_point(&both, &p);
    let half_height = (FOV / 2.0).tan();
    assert!((w + seen.get(2)).abs() < 1e-4);
    assert!((x - seen.get(0) / (w * half_height * ASPECT)).abs() < 1e-4);
    assert!((y - seen.get(1) / (w * half_height)).abs() < 1e-4);
    // Behind the eye.
    assert!(project_point(&both, &vector3(8.0, 5.5, 12.0))[3] < 0.0);
}

#[test]
fn unproject_undoes_the_projection() {
    let lens = Perspective3::new(ASPECT, FOV, NEAR, FAR);
    for p in [vector3(0.3, -0.4, -2.0), vector3(-1.0, 0.5, -7.0)] {
        let there = transform_point(&lens.as_matrix(), &p);
        let back = lens.unproject_point(&there);
        assert!(distance(&back, &p) < 1e-4, "{:?}", array(&back));
    }
    // The middle of the picture looks straight ahead, and its right edge to the right.
    let (_, ahead) = mathlib::screen_to_view_ray(&lens, 80.0, 50.0, 160.0, 100.0);
    assert!(distance(&ahead, &vector3(0.0, 0.0, -1.0)) < 1e-4);
    let (origin, right) = mathlib::screen_to_view_ray(&lens, 160.0, 50.0, 160.0, 100.0);
    assert!((origin.get(2) + NEAR).abs() < 1e-4);
    assert!((right.get(0) / -right.get(2) - ASPECT * (FOV / 2.0).tan()).abs() < 1e-4);
}

#[test]
fn a_polygon_in_view_stays_whole_and_one_outside_vanishes() {
    let both = camera().both;
    let square = |x: f32, y: f32, z: f32| {
        [(-0.3, -0.3), (0.3, -0.3), (0.3, 0.3), (-0.3, 0.3)].map(|(a, b)| vector3(x + a, y + b, z))
    };
    let inside = square(0.0, 0.5, 0.0);
    let kept = clip_to_view(&both, &inside);
    assert_eq!(kept.len(), 4);
    assert!(kept.iter().zip(&inside).all(|(a, b)| distance(a, b) < 1e-6));
    // To the side, and behind the eye.
    assert!(clip_to_view(&both, &square(-9.0, 0.0, 3.0)).is_empty());
    assert!(clip_to_view(&both, &square(8.0, 5.5, 12.0)).is_empty());
    assert!(clip_to_view(&both, &[]).is_empty());
}

/// The floor reaches from behind the eye to beyond the far plane. The cut piece must have the area
/// that counting small tiles finds.
#[test]
fn the_cut_floor_has_the_area_in_view() {
    let both = camera().both;
    let size = 12.0_f32;
    let floor = [(-size, -size), (-size, size), (size, size), (size, -size)]
        .map(|(x, z)| vector3(x, 0.0, z));
    let kept = clip_to_view(&both, &floor);
    assert!(kept.len() >= 3);
    for p in &kept {
        assert!(p.get(1).abs() < 1e-4, "left the floor: {:?}", array(p));
        let c = transform_point(&both, p);
        assert!(array(&c).iter().all(|v| v.abs() < 1.001), "{:?}", array(&c));
    }
    let count = 400;
    let tile = 2.0 * size / count as f32;
    let place = |i: usize| -size + (i as f32 + 0.5) * tile;
    let seen = (0..count * count)
        .filter(|i| is_in_view(&both, &vector3(place(i / count), 0.0, place(i % count))))
        .count();
    let known = seen as f32 * tile * tile;
    assert!(
        (area(&kept) / known - 1.0).abs() < 0.01,
        "{} and {known}",
        area(&kept)
    );
}

/// An orthographic view that shows things at this distance as large as the lens of `camera`.
const DISTANCE: f32 = 5.0;

fn half_height() -> f32 {
    DISTANCE * (FOV / 2.0).tan()
}

fn orthographic() -> Matrix4f {
    let h = half_height();
    new_orthographic(-h * ASPECT, h * ASPECT, -h, h, NEAR, FAR)
}

#[test]
fn an_orthographic_view_leaves_out_the_distance() {
    let view = camera().view;
    let projection = orthographic();
    let both = &projection * &view;
    let h = half_height();
    let mut seen = 0;
    for i in 0..1728 {
        let place = [i % 12, i / 12 % 12, i / 144].map(|k| k as f32 - 5.4);
        let p = vector3(place[0], place[1], place[2]);
        let v = transform_point(&view, &p);
        let expected = (NEAR..=FAR).contains(&-v.get(2))
            && v.get(1).abs() <= h
            && v.get(0).abs() <= h * ASPECT;
        assert_eq!(is_in_view(&both, &p), expected, "{place:?}");
        seen += usize::from(expected);
        let [x, y, _, w] = project_point(&both, &p);
        assert!((x * h * ASPECT - v.get(0)).abs() < 1e-4 && (y * h - v.get(1)).abs() < 1e-4);
        assert!((w - 1.0).abs() < 1e-6);
    }
    assert!((50..1600).contains(&seen), "{seen}");
    // The way back, also if the picture has its middle beside the line of sight.
    for lens in [projection, new_orthographic(-1.0, 4.0, 0.5, 3.0, NEAR, FAR)] {
        for p in [vector3(1.0, 2.0, 0.5), vector3(-2.0, 0.0, -3.0)] {
            let [x, y, z, _] = project_point(&(&lens * &view), &p);
            let back = cube_to_world(&view, &lens, &vector3(x, y, z));
            assert!(distance(&back, &p) < 1e-4, "{:?}", array(&back));
        }
    }
}

/// On the way between the two lenses, the eye moves back and the field of view gets smaller. So each
/// mixture must show the same as a normal perspective from that place.
#[test]
fn a_mixture_of_both_lenses_is_a_camera_farther_away() {
    let (perspective, orthographic) = (camera().projection, orthographic());
    for amount in [0.0, 0.3, 0.8] {
        let eye = DISTANCE / (1.0 - amount);
        let back = eye - DISTANCE;
        let fov = 2.0 * (half_height() / eye).atan();
        let moved = new_perspective(ASPECT, fov, NEAR + back, FAR + back);
        let mixture = between_lenses(&perspective, &orthographic, DISTANCE, amount);
        for [x, y, z] in [[0.3, -0.8, -2.0], [-1.5, 0.4, -5.0], [2.0, 1.5, -11.0]] {
            let expected = project_point(&moved, &vector3(x, y, z - back));
            let seen = project_point(&mixture, &vector3(x, y, z));
            for i in 0..3 {
                let error = (seen[i] - expected[i]).abs();
                assert!(error < 1e-3, "{amount}: {seen:?} and {expected:?}");
            }
        }
    }
    for (amount, end) in [(0.0, &perspective), (1.0, &orthographic)] {
        let mixture = between_lenses(&perspective, &orthographic, DISTANCE, amount);
        for (i, j) in (0..16).map(|k| (k / 4, k % 4)) {
            assert!((mixture.get(i, j) - end.get(i, j)).abs() < 1e-6);
        }
    }
}

#[test]
fn squeezing_an_orthographic_view_only_stretches_it() {
    let view = camera().view;
    let lens = orthographic();
    let p = vector3(0.4, 1.0, 0.3);
    let still = squeeze_matrix(&view, &lens, 0.0, 2.0);
    assert!(distance(&transform_point(&still, &p), &p) < 1e-5);
    let cube = squeeze_matrix(&view, &lens, 1.0, 2.0);
    let corner = |x, y, z| transform_point(&cube, &cube_to_world(&view, &lens, &vector3(x, y, z)));
    // All edges get the length 4, at the front as at the back.
    for z in [-1.0, 1.0] {
        assert!((distance(&corner(-1.0, 1.0, z), &corner(1.0, 1.0, z)) - 4.0).abs() < 1e-3);
        assert!((distance(&corner(1.0, z, -1.0), &corner(1.0, z, 1.0)) - 4.0).abs() < 1e-3);
    }
}

#[test]
fn squeezing_starts_at_the_world_and_ends_at_the_cube() {
    let Camera {
        view,
        projection,
        both,
    } = camera();
    let points = [
        vector3(0.4, 1.0, 0.3),
        vector3(-1.0, 0.0, 2.0),
        vector3(1.0, 2.0, -3.0),
    ];
    let still = squeeze_matrix(&view, &projection, 0.0, 2.0);
    let cube = squeeze_matrix(&view, &projection, 1.0, 2.0);
    let corner =
        |x, y, z| transform_point(&cube, &cube_to_world(&view, &projection, &vector3(x, y, z)));
    // Each edge of the cube has the length 4, along x, y and z.
    let origin = corner(-1.0, -1.0, -1.0);
    for end in [
        corner(1.0, -1.0, -1.0),
        corner(-1.0, 1.0, -1.0),
        corner(-1.0, -1.0, 1.0),
    ] {
        assert!((distance(&origin, &end) - 4.0).abs() < 1e-3);
    }
    for p in &points {
        assert!(distance(&transform_point(&still, p), p) < 1e-5);
        // The place in the cube is the one of the projection.
        let c = transform_point(&both, p);
        let expected = corner(c.get(0), c.get(1), c.get(2));
        assert!(distance(&transform_point(&cube, p), &expected) < 1e-3);
    }
}

#[test]
fn a_straight_line_stays_straight_while_it_is_squeezed() {
    let Camera {
        view, projection, ..
    } = camera();
    let (a, b) = (vector3(-1.5, 0.0, 2.5), vector3(2.0, 1.0, -4.0));
    let on = |t: f32| vector3(-1.5 + 3.5 * t, t, 2.5 - 6.5 * t);
    for amount in [0.0, 0.3, 0.7, 1.0] {
        let m = squeeze_matrix(&view, &projection, amount, 2.0);
        let [p, q, r] = [&a, &on(0.4), &b].map(|x| transform_point(&m, x));
        // A point between two others on a line adds no length.
        let detour = distance(&p, &q) + distance(&q, &r) - distance(&p, &r);
        assert!(detour.abs() < 1e-3, "{amount}: {detour}");
    }
}

#[test]
fn a_depth_step_changes_the_stored_number_by_one() {
    let (near, far) = (0.5, 100.0);
    let perspective = |d: f64| (far + near) / (far - near) - 2.0 * far * near / ((far - near) * d);
    let orthographic = |d: f64| (2.0 * d - far - near) / (far - near);
    let lenses: [(Matrix4f, &dyn Fn(f64) -> f64); 2] = [
        (new_perspective(1.0, FOV, 0.5, 100.0), &perspective),
        (
            new_orthographic(-3.0, 3.0, -3.0, 3.0, 0.5, 100.0),
            &orthographic,
        ),
    ];
    for (lens, depth) in lenses {
        for d in [1.0, 10.0, 90.0] {
            let step = depth_step(&lens, d, 24);
            // The depth goes from -1 to 1, so one of 2^24 numbers covers 2 / 2^24.
            let numbers = (depth(d + step) - depth(d)) * 2.0_f64.powi(24) / 2.0;
            assert!((numbers - 1.0).abs() < 1e-3, "{d}: {numbers}");
            assert!((distance_at(&lens, depth(d)) / d - 1.0).abs() < 1e-3);
        }
    }
}
