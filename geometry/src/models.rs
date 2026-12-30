//! Sample models to try the algorithms on, made from distance fields.

use crate::{isosurface, TriMesh};
use collision::sdf::{smooth_union, Ellipsoid, RoundCylinder, Sdf};
use collision::{Aabb, Capsule, Sphere};

/// Triangles around a field that is negative inside, for a shape around the origin that is smaller
/// than `half` to each side. The cells of the grid are about `cell` large.
///
/// # Examples
///
/// ```
/// use geometry::{models::{mesh_around, mug}, topology::Topology};
/// let mesh = mesh_around([1.3, 0.8, 0.75], 0.1, mug(0.0));
/// // The handle makes one hole.
/// assert_eq!(Topology::of(&mesh)?.genus(), 1);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
#[must_use]
pub fn mesh_around(half: [f32; 3], cell: f32, field: impl Fn([f32; 3]) -> f32) -> TriMesh {
    // Not a round number of cells, so that no corner of a cell is exactly on a flat side.
    let bounds = Aabb::new(half.map(|h| -h - 0.013), half.map(|h| h + 0.017));
    isosurface(&bounds, half.map(|h| (2.0 * h / cell) as usize), field)
}

/// The field of a [`duck`].
pub fn duck_field() -> impl Fn([f32; 3]) -> f32 {
    let ball = |center, radii| Ellipsoid { center, radii };
    let body = ball([-0.1, -0.05, 0.0], [1.0, 0.58, 0.68]);
    let tail = Capsule::new([-0.85, 0.15, 0.0], [-1.2, 0.5, 0.0], 0.13);
    let neck = Capsule::new([0.45, 0.2, 0.0], [0.62, 0.65, 0.0], 0.24);
    let head = Sphere::new([0.68, 0.92, 0.0], 0.4);
    let beak = ball([1.12, 0.85, 0.0], [0.3, 0.09, 0.2]);
    let wing = |side: f32| ball([-0.25, 0.08, 0.62 * side], [0.52, 0.27, 0.13]);
    let trunk = smooth_union(smooth_union(body, tail, 0.35), neck, 0.3);
    let bird = smooth_union(smooth_union(trunk, head, 0.12), beak, 0.08);
    let bird = smooth_union(smooth_union(bird, wing(1.0), 0.05), wing(-1.0), 0.05);
    move |p| bird.distance(p)
}

/// A duck that looks along X and is about 2.75 long. `cells` is the number of cells along its
/// length, from 4 to 96.
#[must_use]
pub fn duck(cells: usize) -> TriMesh {
    let step = 3.0 / cells.clamp(4, 96) as f32;
    let count = [3.0_f32, 2.2, 1.8].map(|size| (size / step).ceil() as usize);
    let min = [-1.5, -0.75, -0.5 * count[2] as f32 * step];
    let max = std::array::from_fn(|k| min[k] + count[k] as f32 * step);
    isosurface(&Aabb::new(min, max), count, duck_field())
}

/// The field of a mug that becomes a ring while `t` goes from 0 to 1.
///
/// First its inside fills up from below. Then the rest of it shrinks into the handle, which gets
/// thicker. Nothing is ever torn or glued, so all shapes in between have one hole. They fit into a
/// box with the half sizes 1.3, 0.92 and 0.75, and the mug at the start is only 0.8 high.
pub fn mug(t: f32) -> impl Fn([f32; 3]) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let (fill, s) = ((t / 0.45).min(1.0), ((t - 0.45) / 0.55).max(0.0));
    let s = s * s * (3.0 - 2.0 * s);
    let mix = |a: f32, b: f32| a + s * (b - a);
    let (major, minor) = (mix(0.4, 0.62), mix(0.1, 0.27));
    let center = mix(0.72, 0.0);
    // The body always holds the left side of the handle.
    let body = RoundCylinder {
        center: [center - major - mix(0.52, 0.0), 0.0, 0.0],
        radius: mix(0.6, 0.2),
        half_height: mix(0.66, 0.2),
        round: mix(0.15, 0.2),
    };
    let handle = move |p: [f32; 3]| ((p[0] - center).hypot(p[1]) - major).hypot(p[2]) - minor;
    let whole = smooth_union(body, handle, mix(0.06, 0.02));
    let ground = -0.48 + 1.3 * fill;
    move |p| {
        let inside = (p[0] + 0.2).hypot(p[2]) - 0.44;
        let hollow = inside.max(ground - p[1]);
        // The solid without the hollow, with a round rim.
        let outside = |p: [f32; 3]| -whole.distance(p);
        -smooth_union(outside, move |_: [f32; 3]| hollow, 0.07).distance(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::topology::Topology;

    #[test]
    fn the_duck_is_closed_and_as_long_as_it_says() {
        for cells in [0, 24, 60] {
            let duck = duck(cells);
            assert!(duck.is_closed() && duck.volume() > 0.0, "{cells}");
        }
        let bounds = duck(60).bounds().unwrap();
        let length = bounds.max[0] - bounds.min[0];
        assert!((length - 2.75).abs() < 0.05, "{length}");
    }

    #[test]
    fn a_mug_keeps_its_hole_on_the_way_to_a_ring() {
        for i in 0..=20 {
            let mesh = mesh_around([1.3, 0.92, 0.75], 0.05, mug(i as f32 / 20.0));
            let found = Topology::of(&mesh).unwrap();
            assert_eq!(
                (found.parts, found.borders, found.genus()),
                (1, 0, 1),
                "{i}"
            );
        }
    }
}
