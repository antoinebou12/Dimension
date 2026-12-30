//! Sample parts to draw, with sizes in millimeters.

use super::drawing::{Point, Solid, SolidError};
use std::f64::consts::TAU;

/// Points on a circle with the radius 1, as pairs of cosine and sine.
fn circle(corners: u32) -> impl Iterator<Item = (f64, f64)> + Clone {
    (0..corners).map(move |i| {
        let (sin, cos) = (TAU * f64::from(i) / f64::from(corners)).sin_cos();
        (cos, sin)
    })
}

/// An angle of two plates with a round hole in each of them, 60 × 50 × 40 mm.
///
/// # Errors
///
/// Never: the faces fit together. The answer has the type of [`Solid::new`].
pub fn bracket() -> Result<Solid, SolidError> {
    const ROUND: u32 = 20;
    let profile = [
        [0., 0.],
        [60., 0.],
        [60., 10.],
        [10., 10.],
        [10., 50.],
        [0., 50.],
    ];
    let ring = |place: &dyn Fn(f64, f64) -> Point| -> Vec<Point> {
        circle(ROUND)
            .map(|(c, s)| place(8.0 * c, 8.0 * s))
            .collect()
    };
    let reversed = |mut corners: Vec<Point>| {
        corners.reverse();
        corners
    };
    // The hole in the lower plate goes up, and the one in the upright plate goes to the right.
    let floor = |y: f64| ring(&move |a, b| [36.0 + a, y, 20.0 + b]);
    let wall = |x: f64| ring(&move |a, b| [x, 31.0 + a, 20.0 + b]);
    let lift = |z: f64| -> Vec<Point> { profile.iter().map(|&[x, y]| [x, y, z]).collect() };
    let mut faces = vec![
        vec![lift(40.0)],
        vec![reversed(lift(0.0))],
        // Below, and on the lower plate. Seen from its side, each hole runs clockwise.
        vec![
            vec![[0., 0., 0.], [60., 0., 0.], [60., 0., 40.], [0., 0., 40.]],
            reversed(floor(0.0)),
        ],
        vec![
            vec![
                [10., 10., 40.],
                [60., 10., 40.],
                [60., 10., 0.],
                [10., 10., 0.],
            ],
            floor(10.0),
        ],
        // Left of the upright plate, and right of it.
        vec![
            vec![[0., 0., 0.], [0., 0., 40.], [0., 50., 40.], [0., 50., 0.]],
            wall(0.0),
        ],
        vec![
            vec![
                [10., 10., 0.],
                [10., 50., 0.],
                [10., 50., 40.],
                [10., 10., 40.],
            ],
            reversed(wall(10.0)),
        ],
        vec![vec![
            [0., 50., 40.],
            [10., 50., 40.],
            [10., 50., 0.],
            [0., 50., 0.],
        ]],
        vec![vec![
            [60., 0., 40.],
            [60., 0., 0.],
            [60., 10., 0.],
            [60., 10., 40.],
        ]],
    ];
    let mut tunnel = |from: Vec<Point>, to: Vec<Point>| {
        for i in 0..from.len() {
            let next = (i + 1) % from.len();
            faces.push(vec![vec![from[i], from[next], to[next], to[i]]]);
        }
    };
    tunnel(floor(0.0), floor(10.0));
    tunnel(wall(10.0), wall(0.0));
    Solid::new(&faces)
}

/// Three steps with a round hole below them, 60 × 40 × 30 mm.
///
/// # Errors
///
/// Never, as for [`bracket`].
pub fn steps() -> Result<Solid, SolidError> {
    let outline = [
        [0., 0.],
        [60., 0.],
        [60., 12.],
        [40., 12.],
        [40., 26.],
        [20., 26.],
        [20., 40.],
        [0., 40.],
    ];
    let hole = circle(20).map(|(c, s)| [11.0 + 5.0 * c, 13.0 + 5.0 * s]);
    Solid::extrude(&outline, &[&hole.collect::<Vec<_>>()], 30.0)
}

/// A wedge with a square hole, 55 × 36 × 28 mm.
///
/// # Errors
///
/// Never, as for [`bracket`].
pub fn wedge() -> Result<Solid, SolidError> {
    let outline = [[0., 0.], [55., 0.], [55., 8.], [0., 36.]];
    let hole = [[8., 8.], [20., 8.], [20., 18.], [8., 18.]];
    Solid::extrude(&outline, &[&hole], 28.0)
}
