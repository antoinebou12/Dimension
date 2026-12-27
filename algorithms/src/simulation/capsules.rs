//! How near two rods with round ends come to each other.
//!
//! A capsule is everything that is nearer to a line than its radius. So two capsules touch when
//! their lines come nearer than both radii together, and no other shape with a length is as easy to
//! test. Pieces of a rope, arms and legs are capsules in most games. The answer takes a fixed number
//! of steps.
//!
//! Source: C. Ericson, *Real-Time Collision Detection*, 2005, section 5.1.9.

use super::joints::{add, dot, length, scale, sub};

/// A rod with round ends. A ball is a capsule whose ends are at the same place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capsule {
    /// The middles of the two round ends.
    pub ends: [[f64; 3]; 2],
    /// Distance from the line between them to the surface.
    pub radius: f64,
}

/// Where two lines from end to end are nearest to each other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Closest {
    /// Where on each line, from 0 at the first end to 1 at the second one.
    pub along: [f64; 2],
    /// The two places.
    pub places: [[f64; 3]; 2],
    /// How far apart they are.
    pub distance: f64,
}

/// Finds the nearest places on two lines, each given by its ends.
///
/// ```
/// use algorithms::simulation::capsules::closest;
///
/// // Two lines that cross like an X, one 0.5 above the other.
/// let low = [[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
/// let high = [[0.0, 0.5, -1.0], [0.0, 0.5, 1.0]];
/// let found = closest(low, high);
/// assert_eq!(found.along, [0.5, 0.5]);
/// assert_eq!(found.distance, 0.5);
/// ```
#[must_use]
pub fn closest(a: [[f64; 3]; 2], b: [[f64; 3]; 2]) -> Closest {
    let (u, v, between) = (sub(a[1], a[0]), sub(b[1], b[0]), sub(a[0], b[0]));
    let (uu, vv, uv) = (dot(u, u), dot(v, v), dot(u, v));
    let (ub, vb) = (dot(u, between), dot(v, between));
    let share = |part: f64, whole: f64| {
        if whole > 0.0 {
            (part / whole).clamp(0.0, 1.0)
        } else {
            0.0 // both ends are at the same place
        }
    };
    // The nearest place on the endless lines. For parallel ones every place is as good.
    let flat = uu * vv - uv * uv;
    let mut s = if flat > 1e-12 * uu * vv {
        share(uv * vb - vv * ub, flat)
    } else {
        0.0
    };
    // The best partner of that place on the second line. If it is beyond an end, the end is the best
    // partner, and then the place on the first line has to move once more.
    let t = share(uv * s + vb, vv);
    s = share(uv * t - ub, uu);
    let places = [add(a[0], scale(u, s)), add(b[0], scale(v, t))];
    Closest {
        along: [s, t],
        places,
        distance: length(sub(places[1], places[0])),
    }
}
