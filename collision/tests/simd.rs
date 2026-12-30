//! The boxes come out the same as with plain formulas, with and without the feature `simd`.

use collision::{local_point_cloud_aabb, ray_aabb, Aabb, Aabb2, Frustum};
use mathlib::math3d::Matrix4f;
use mathlib::monte_carlo::XorShift64;
use mathlib::Storage;

fn point(random: &mut XorShift64) -> [f32; 3] {
    [0; 3].map(|_| random.uniform_in_range(-4.0, 4.0) as f32)
}

fn smallest(points: &[[f32; 3]]) -> [f32; 3] {
    [0, 1, 2].map(|axis| points.iter().fold(f32::INFINITY, |low, p| low.min(p[axis])))
}

fn largest(points: &[[f32; 3]]) -> [f32; 3] {
    smallest(&points.iter().map(|p| p.map(|x| -x)).collect::<Vec<_>>()).map(|x| -x)
}

fn hit(origin: [f32; 3], dir: [f32; 3], aabb: &Aabb) -> Option<f32> {
    let (mut enter, mut leave) = (f32::NEG_INFINITY, f32::INFINITY);
    for axis in 0..3 {
        let inverse = 1.0 / dir[axis];
        let a = (aabb.min[axis] - origin[axis]) * inverse;
        let b = (aabb.max[axis] - origin[axis]) * inverse;
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    (enter <= leave && leave >= 0.0).then_some(if enter >= 0.0 { enter } else { leave })
}

#[test]
fn boxes_agree_with_plain_formulas() {
    let mut random = XorShift64::new(7);
    let mut hits = 0;
    for _ in 0..500 {
        let points = [0; 5].map(|_| point(&mut random));
        let all = local_point_cloud_aabb(points);
        assert_eq!((all.min, all.max), (smallest(&points), largest(&points)));

        let [a, b] = [&points[..2], &points[2..]].map(|p| Aabb::new(smallest(p), largest(p)));
        let both = a.union(&b);
        assert_eq!((both.min, both.max), (all.min, all.max));

        let flat = |p: [f32; 3]| [p[0], p[1]];
        let both =
            Aabb2::new(flat(a.min), flat(a.max)).union(&Aabb2::new(flat(b.min), flat(b.max)));
        assert_eq!((both.min, both.max), (flat(all.min), flat(all.max)));

        let (origin, dir) = (point(&mut random), point(&mut random));
        assert_eq!(ray_aabb(&origin, &dir, &all), hit(origin, dir, &all));
        hits += usize::from(hit(origin, dir, &all).is_some());
    }
    assert!((50..450).contains(&hits), "{hits} hits test only one case");
}

#[test]
fn a_frustum_drops_only_boxes_outside_of_a_plane() {
    let mut random = XorShift64::new(8);
    let mut inside = 0;
    for _ in 0..500 {
        // The planes are the sums and differences of the last row and the other three.
        let rows = [0; 3].map(|_| point(&mut random));
        let mut matrix = Matrix4f::with_storage(4, 4, Storage::Column);
        matrix.set_zero();
        matrix.set(3, 3, 6.0);
        for (i, row) in rows.iter().enumerate() {
            (0..3).for_each(|j| matrix.set(i, j, row[j]));
        }
        let planes = rows.iter().flat_map(|row| [*row, row.map(|x| -x)]);

        let points = [0; 2].map(|_| point(&mut random));
        let aabb = Aabb::new(smallest(&points), largest(&points));
        // The corner that lies farthest along the plane decides.
        let expected = planes.into_iter().all(|plane| {
            let far = |i: usize| (plane[i] * aabb.min[i]).max(plane[i] * aabb.max[i]);
            far(0) + far(1) + far(2) + 6.0 >= 0.0
        });
        let frustum = Frustum::from_view_proj(&matrix);
        assert_eq!(frustum.intersects_aabb(&aabb), expected);
        inside += usize::from(expected);
    }
    assert!(
        (50..450).contains(&inside),
        "{inside} inside test only one case"
    );
}
