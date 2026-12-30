use algorithms::rendering::decals::*;
use algorithms::rendering::vector::{Vec3, vec3};
use algorithms::statistic::Pcg32;
use std::f64::consts::{PI, TAU};

const FADE: Fade = Fade {
    full: 0.7,
    gone: 1.3,
    ends: 0.3,
};
const X: Vec3 = vec3(1.0, 0.0, 0.0);
const Y: Vec3 = vec3(0.0, 1.0, 0.0);
const Z: Vec3 = vec3(0.0, 0.0, 1.0);

type Mesh = (Vec<Vec3>, Vec<Vec3>, Vec<[usize; 3]>);

fn direction(random: &mut Pcg32) -> Vec3 {
    let z = 2.0 * random.unit() - 1.0;
    let (sin, cos) = (TAU * random.unit()).sin_cos();
    let around = (1.0 - z * z).sqrt();
    vec3(around * cos, around * sin, z)
}

fn random_decal(random: &mut Pcg32, fade: Fade) -> Decal {
    let normal = direction(random);
    let point = direction(random) * 3.0;
    let size = [0; 3].map(|_| 0.2 + 2.0 * random.unit());
    Decal::new(point, normal, upright(normal), size, fade).turned(TAU * random.unit())
}

/// A flat square with sides of 2 · `half` around a point, cut into `cells` × `cells` × 2 triangles.
fn square(middle: Vec3, [a, b]: [Vec3; 2], half: f64, cells: usize) -> Mesh {
    let at = |i: usize| half * (2.0 * i as f64 / cells as f64 - 1.0);
    let rows = cells + 1;
    let points: Vec<Vec3> = (0..rows * rows)
        .map(|i| middle + a * at(i % rows) + b * at(i / rows))
        .collect();
    let mut triangles = Vec::new();
    for (row, column) in (0..cells).flat_map(|r| (0..cells).map(move |c| (r, c))) {
        let i = row * rows + column;
        triangles.push([i, i + 1, i + rows + 1]);
        triangles.push([i, i + rows + 1, i + rows]);
    }
    let normals = vec![a.cross(b); points.len()];
    (points, normals, triangles)
}

#[test]
fn a_point_gets_its_place_in_the_picture_or_nothing() {
    let mut random = Pcg32::new(1);
    for _ in 0..500 {
        let decal = random_decal(&mut random, Fade::NONE);
        let [right, up, out] = decal.axes;
        let middle = decal.project(decal.center, out).unwrap();
        assert_eq!((middle.u, middle.v, middle.strength), (0.5, 0.5, 1.0));
        // Right-handed, so letters are not mirrored.
        assert!((right.cross(up) - out).length() < 1e-12);

        let place = [0; 3].map(|_| 3.0 * random.unit() - 1.5);
        let point = (0..3).fold(decal.center, |at, i| {
            at + decal.axes[i] * (place[i] * decal.half[i])
        });
        let inside = place.iter().all(|p| p.abs() < 1.0);
        let print = decal.project(point, out);
        assert_eq!(print.is_some(), inside, "{place:?}");
        if let Some(print) = print {
            assert!((print.u - 0.5 - 0.5 * place[0]).abs() < 1e-9);
            assert!((print.v - 0.5 - 0.5 * place[1]).abs() < 1e-9);
        }
    }
}

#[test]
fn a_back_side_never_shows_the_picture() {
    let mut random = Pcg32::new(3);
    for fade in [FADE, Fade::NONE] {
        for _ in 0..500 {
            let decal = random_decal(&mut random, fade);
            let normal = direction(&mut random);
            let facing = normal.dot(decal.axes[2]);
            let shown = decal.project(decal.center, normal).is_some();
            assert_eq!(shown, facing > fade.gone.cos().max(1e-9), "{facing}");
        }
    }

    // A thin wall that is completely inside of the box: only its front gets the picture.
    let (mut points, mut normals, mut triangles) = square(Z * 0.05, [X, Y], 1.0, 1);
    let (back, away, behind) = square(Z * -0.05, [Y, X], 1.0, 1);
    triangles.extend(behind.iter().map(|t| t.map(|i| i + points.len())));
    points.extend(back);
    normals.extend(away);
    let decal = Decal::new(Z * 0.05, Z, Y, [1.0, 1.0, 0.8], Fade::NONE);
    let patch = decal.patch(&points, &normals, &triangles, 0.0);
    assert_eq!(patch.touched, 2);
    assert!((patch.area() - 1.0).abs() < 1e-12);
    assert!(patch.points.iter().all(|p| p.z > 0.0));
}

/// On a surface that is tilted by an angle, the picture is 1 / cos times as large.
#[test]
fn clipped_pieces_have_the_exact_area_and_stay_in_the_box() {
    let mut random = Pcg32::new(4);
    for round in 0..60 {
        let angle = 1.2 * random.unit();
        let mut decal = random_decal(&mut random, Fade::NONE);
        // Deep enough for the whole tilted wall.
        decal.half[2] = 3.0 * (decal.half[0] + decal.half[1]) * (1.0 + angle.tan());
        let [right, up, out] = decal.axes;
        let tilted = up * angle.cos() + out * angle.sin();
        let half = 5.0 * (decal.half[0] + decal.half[1]) / angle.cos();
        let (points, normals, triangles) =
            square(decal.center, [right, tilted], half, 1 + round % 9);
        let patch = decal.patch(&points, &normals, &triangles, 0.0);

        let exact = 4.0 * decal.half[0] * decal.half[1] * stretch(normals[0], out);
        let area = patch.area();
        assert!((area - exact).abs() < 1e-9 * exact, "{area} {exact}");
        for (point, place) in patch.points.iter().zip(&patch.places) {
            assert!(place.iter().all(|p| p.abs() < 1.0 + 1e-9), "{place:?}");
            let again = decal.local(*point);
            assert!((0..3).all(|i| (again[i] - place[i]).abs() < 1e-9));
        }
    }
    // Over the side and over the corner of a wall, a half and a quarter are left.
    let (points, normals, triangles) = square(Vec3::ZERO, [X, Y], 1.0, 1);
    for (point, area) in [
        (Vec3::ZERO, 0.24),
        (X, 0.12),
        (X + Y, 0.06),
        (X * 1.31, 0.0),
    ] {
        let decal = Decal::new(point, Z, Y, [0.6, 0.4, 0.2], Fade::NONE);
        let patch = decal.patch(&points, &normals, &triangles, 0.0);
        assert!((patch.area() - area).abs() < 1e-12);
    }
}

/// Both ways to draw a decal have to give the same picture, also where the normals are bent.
#[test]
fn the_patch_and_the_projection_agree() {
    let mut random = Pcg32::new(5);
    // A piece of a ball with radius 1, cut into triangles.
    let (flat, _, triangles) = square(Z, [X, Y], 0.8, 8);
    let ball: Vec<Vec3> = flat.iter().map(|p| p.unit()).collect();
    let decal = Decal::new(Z, Z, Y, [0.9, 0.7, 0.6], FADE);
    let plain = decal.patch(&ball, &ball, &triangles, 0.0);
    let mut seen = 0;
    for triangle in &plain.triangles {
        let (a, b) = (random.unit(), random.unit());
        let weights = [1.0 - a.max(b), a.min(b), (a - b).abs()];
        let mix = |v: &[Vec3]| (0..3).fold(Vec3::ZERO, |s, i| s + v[triangle[i]] * weights[i]);
        let part = |axis: usize, i: usize| plain.places[triangle[i]][axis] * weights[i];
        let place = [0, 1, 2].map(|axis| (0..3).map(|i| part(axis, i)).sum::<f64>());
        let normal = mix(&plain.normals).unit();
        let strength = decal.strength(place[2], normal);
        match decal.project(mix(&plain.points), normal) {
            Some(print) => {
                assert!((print.u - 0.5 - 0.5 * place[0]).abs() < 1e-9);
                assert!((print.v - 0.5 - 0.5 * place[1]).abs() < 1e-9);
                assert!((print.strength - strength).abs() < 1e-9);
                seen += 1;
            }
            None => assert!(strength < 1e-9, "{strength}"),
        }
    }
    assert!(seen > 50, "{seen}");

    // The lift moves every corner out by the same way, so the ball cannot hide the decal.
    let lifted = decal.patch(&ball, &ball, &triangles, 0.01);
    for (i, normal) in plain.normals.iter().enumerate() {
        let way = lifted.points[i] - plain.points[i];
        assert!((way - *normal * 0.01).length() < 1e-12);
    }
}

#[test]
fn the_fade_starts_and_ends_where_it_says() {
    let decal = Decal::new(Vec3::ZERO, Z, Y, [1.0; 3], FADE);
    let at = |angle: f64| decal.strength(0.0, vec3(angle.sin(), 0.0, angle.cos()));
    assert_eq!([at(0.0), at(FADE.full - 1e-9)], [1.0; 2]);
    assert_eq!([at(FADE.gone + 1e-9), at(PI)], [0.0; 2]);
    let angles: Vec<f64> = (0..=100).map(|i| at(0.02 * f64::from(i))).collect();
    assert!(
        angles
            .windows(2)
            .all(|w| (0.0..0.1).contains(&(w[0] - w[1])))
    );
    for side in [-1.0, 1.0] {
        assert_eq!(decal.strength(0.69 * side, Z), 1.0);
        assert!((decal.strength(0.85 * side, Z) - 0.5).abs() < 1e-9);
        assert!(decal.strength(side, Z) < 1e-9);
    }
}

#[test]
fn the_pictures_end_inside_of_the_box() {
    for picture in PICTURES {
        let side = 48;
        let pixels = picture.pixels(side);
        assert_eq!(pixels.len(), 4 * side * side);
        let opacity = |x: usize, y: usize| pixels[4 * (y * side + x) + 3];
        // Colors are multiplied by the opacity, so they are never larger.
        for pixel in pixels.chunks(4) {
            assert!(pixel[..3].iter().all(|c| *c <= pixel[3]), "{pixel:?}");
        }
        assert!(opacity(side / 2, side / 2) > 200, "{picture:?}");
        if picture != Picture::Squares {
            for i in 0..side {
                for (x, y) in [(i, 0), (i, side - 1), (0, i), (side - 1, i)] {
                    assert_eq!(opacity(x, y), 0, "{picture:?} {x} {y}");
                }
            }
        }
    }
}
