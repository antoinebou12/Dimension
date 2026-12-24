//! Regression tests: each one failed on the code it was written against.

use collision::{obb_obb_contact, ray_capsule, Aabb, BvhBuildStrategy, BvhTree, Capsule, Obb};

const IDENTITY: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

/// Column-major rotation about Z.
fn rot_z(angle: f32) -> [f32; 9] {
    let (s, c) = angle.sin_cos();
    [c, s, 0.0, -s, c, 0.0, 0.0, 0.0, 1.0]
}

/// A box turned by 135° has local axes with negative components, which used to shrink
/// its projected radius below the true value and report a miss.
#[test]
fn obb_projection_uses_absolute_value_of_the_dot_product() {
    let a = Obb::new([0.0; 3], [1.0, 1.0, 1.0], IDENTITY);
    let b = Obb::new(
        [2.2, 0.0, 0.0],
        [1.0, 1.0, 1.0],
        rot_z(135.0_f32.to_radians()),
    );
    // Support of the rotated cube along -X is sqrt(2), so the gap is 2.2 - 1 - 1.414 < 0.
    let m = obb_obb_contact(&a, &b).expect("rotated boxes overlap by 0.214");
    assert!(
        (m.depth - (1.0 + 2.0_f32.sqrt() - 2.2)).abs() < 1e-4,
        "depth {}",
        m.depth
    );
}

/// A box resting flat on another needs the whole face patch, or it cannot stay upright.
#[test]
fn face_contact_produces_four_points() {
    let a = Obb::new([0.0; 3], [2.0, 0.5, 2.0], IDENTITY);
    let b = Obb::new([0.0, 0.95, 0.0], [0.5, 0.5, 0.5], IDENTITY);
    let m = obb_obb_contact(&a, &b).expect("overlap");
    assert_eq!(m.points.len(), 4);
    assert!(
        m.normal[1] > 0.999,
        "normal must point from A to B: {:?}",
        m.normal
    );
    assert!((m.depth - 0.05).abs() < 1e-5);
}

/// The Morton spread kept only bit 0, so every tree node covered most of the scene.
#[test]
fn morton_build_is_spatially_coherent() {
    let mut items = Vec::new();
    for i in 0..4096u32 {
        // Scatter ids so the input order carries no spatial information.
        let k = i.wrapping_mul(2_654_435_761) % 4096;
        let p = [(k % 16) as f32, ((k / 16) % 16) as f32, (k / 256) as f32];
        items.push((i, Aabb::new(p, [p[0] + 0.5, p[1] + 0.5, p[2] + 0.5])));
    }
    let median = BvhTree::build_with_strategy(&items, BvhBuildStrategy::Median);
    let morton = BvhTree::build_with_strategy(&items, BvhBuildStrategy::Morton);
    assert!(
        morton.sah_cost() < 2.0 * median.sah_cost(),
        "morton cost {} vs median {}",
        morton.sah_cost(),
        median.sah_cost()
    );
}

/// The first hit is on the capsule surface, not at the closest approach to its axis.
#[test]
fn ray_capsule_returns_the_surface_hit() {
    let cap = Capsule::new([-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5);
    let t = ray_capsule(&[0.0, 0.0, 3.0], &[0.0, 0.0, -1.0], &cap).expect("side hit");
    assert!((t - 2.5).abs() < 1e-5, "side: {t}");
    let t = ray_capsule(&[4.0, 0.0, 0.0], &[-1.0, 0.0, 0.0], &cap).expect("cap hit");
    assert!((t - 2.5).abs() < 1e-5, "cap: {t}");
    let ball = Capsule::new([0.0; 3], [0.0; 3], 0.5);
    let t = ray_capsule(&[0.0, 0.0, 3.0], &[0.0, 0.0, -1.0], &ball).expect("degenerate capsule");
    assert!((t - 2.5).abs() < 1e-5, "ball: {t}");
}
