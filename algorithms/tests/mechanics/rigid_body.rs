use algorithms::mechanics::rigid_body::{RigidBody, Surface, Touch, length, resolve, sub};

const WOOD: Surface = Surface {
    friction: 0.5,
    bounce: 0.0,
};

fn brick(place: [f64; 3], half: [f64; 3], mass: f64) -> RigidBody {
    let [x, y, z] = half.map(|h| h * h * mass / 3.0);
    let inertia = [[y + z, 0.0, 0.0], [0.0, x + z, 0.0], [0.0, 0.0, x + y]];
    RigidBody::new(place, mass, inertia)
}

fn corners(half: [f64; 3]) -> impl Iterator<Item = [f64; 3]> {
    (0..8).map(move |i| [0, 1, 2].map(|k| if i >> k & 1 == 0 { half[k] } else { -half[k] }))
}

#[test]
fn a_free_body_keeps_its_angular_momentum_and_its_energy() {
    let mut book = brick([0.0; 3], [0.1, 0.02, 0.15], 0.8);
    // Around the middle axis, where the smallest disturbance makes it turn over (Dzhanibekov).
    book.spin = [6.0, 0.01, 0.02];
    let (turning, energy) = (book.angular_momentum(), book.energy());
    let mut turned_over = false;
    for _ in 0..40_000 {
        book.advance(2.5e-4);
        turned_over |= book.back(book.spin)[0] < 0.0;
    }
    assert!(turned_over, "the middle axis is not stable");
    assert!(length(sub(book.angular_momentum(), turning)) < 1e-9);
    assert!((book.energy() / energy - 1.0).abs() < 0.02);
}

#[test]
fn glue_keeps_mass_momentum_and_angular_momentum() {
    let mut parts = [
        brick([0.0, 0.1, 0.0], [0.1, 0.05, 0.02], 0.3),
        brick([0.3, 0.0, 0.1], [0.05, 0.05, 0.05], 0.7),
    ];
    parts[0].velocity = [1.0, 2.0, -0.5];
    parts[0].spin = [3.0, 0.0, 1.0];
    parts[1].spin = [0.0, -4.0, 2.0];
    let whole = RigidBody::merge(&parts);
    assert!((whole.mass() - 1.0).abs() < 1e-12);
    assert!((whole.velocity[1] - 0.6).abs() < 1e-12);
    // Around the origin: mass · place × velocity, and the own turn of each part.
    let around = |b: &RigidBody| {
        let ([x, y, z], [u, v, w], own) = (b.position, b.velocity, b.angular_momentum());
        let orbit = [y * w - z * v, z * u - x * w, x * v - y * u];
        [0, 1, 2].map(|k| own[k] + b.mass() * orbit[k])
    };
    let [a, b] = [around(&parts[0]), around(&parts[1])];
    for k in 0..3 {
        assert!((around(&whole)[k] - a[k] - b[k]).abs() < 1e-12);
    }
    assert!(whole.energy() < parts[0].energy() + parts[1].energy());
}

#[test]
fn a_cloud_of_points_turns_like_the_body_it_came_from() {
    let mut body = brick([0.2, 0.0, 0.1], [0.1, 0.2, 0.3], 1.0);
    body.velocity = [0.5, 0.0, -1.0];
    body.spin = [1.0, 2.0, 3.0];
    let points: Vec<_> = corners([0.1, 0.2, 0.3]).map(|p| body.to_world(p)).collect();
    let velocities: Vec<_> = points.iter().map(|p| body.velocity_at(*p)).collect();
    let found = RigidBody::of_points(&points, &velocities, &[0.125; 8]);
    assert!(length(sub(found.velocity, body.velocity)) < 1e-12);
    assert!(length(sub(found.spin, body.spin)) < 1e-12);
}

#[test]
fn a_box_slides_as_far_as_friction_allows() {
    let half = [0.1, 0.05, 0.1];
    let mut bodies = [brick([0.0, 0.05, 0.0], half, 2.0)];
    bodies[0].velocity = [2.0, 0.0, 0.0];
    let step = 1.0 / 1000.0;
    for _ in 0..1500 {
        bodies[0].velocity[1] -= 9.81 * step;
        let touches: Vec<_> = corners(half)
            .map(|p| bodies[0].to_world(p))
            .filter(|p| p[1] <= 1e-6)
            .map(|place| Touch {
                body: 0,
                other: None,
                place,
                normal: [0.0, 1.0, 0.0],
                depth: -place[1],
            })
            .collect();
        resolve(&mut bodies, &touches, WOOD, step, 12);
        bodies[0].advance(step);
    }
    // v² / (2 μ g)
    let expected = 4.0 / (2.0 * 0.5 * 9.81);
    let way = bodies[0].position[0];
    assert!((way / expected - 1.0).abs() < 0.03, "{way} not {expected}");
    assert!(length(bodies[0].velocity) < 1e-6);
}

#[test]
fn a_splinter_that_turns_fast_keeps_its_energy() {
    let inertia = [[2e-9, 0.0, 0.0], [0.0, 3e-8, 0.0], [0.0, 0.0, 3.1e-8]];
    let mut splinter = RigidBody::new([0.0; 3], 1e-3, inertia);
    splinter.spin = [40.0, 200.0, 150.0];
    let before = (splinter.energy(), splinter.angular_momentum());
    for _ in 0..1000 {
        splinter.advance(1.0 / 240.0);
    }
    assert!((splinter.energy() / before.0 - 1.0).abs() < 0.02);
    let after = splinter.angular_momentum();
    assert!((0..3).all(|k| (after[k] - before.1[k]).abs() < 1e-9));
}
