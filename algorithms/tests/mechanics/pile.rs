use algorithms::mechanics::pile::shape::Shape;
use algorithms::mechanics::pile::{Keep, Pile, UPRIGHT};
use algorithms::mechanics::rigid_body::{length, sub};

const STEP: f64 = 1.0 / 120.0;

fn run(pile: &mut Pile, seconds: f64) {
    for _ in 0..(seconds / STEP).round() as usize {
        pile.step(STEP);
    }
}

/// Drums with a rim of 16 corners, one on top of the other.
fn tower(pile: &mut Pile, x: f64, count: usize) {
    for i in 0..count {
        let place = [x, 0.081 + 0.162 * i as f64, 0.0];
        let number = pile.add(Shape::drum(0.15, 0.08, 16), place, 700.0);
        pile.bodies[number].rigid.set_orientation(UPRIGHT);
    }
}

#[test]
fn a_tower_stands_as_well_on_four_contacts_as_on_all_of_them() {
    for keep in [Keep::All, Keep::Four] {
        let mut pile = Pile::new(keep);
        pile.sleep = false;
        tower(&mut pile, 0.0, 5);
        run(&mut pile, 5.0);
        let kept = pile.contacts.iter().filter(|c| c.order.is_some()).count();
        assert!(pile.contacts.len() >= 5 * 16, "{}", pile.contacts.len());
        assert!(keep == Keep::All || kept == 5 * 4, "{kept}");
        for (i, body) in pile.bodies.iter().enumerate() {
            let place = sub(body.rigid.position, [0.0, 0.08 + 0.16 * i as f64, 0.0]);
            assert!(length(place) < 5e-3, "{keep:?} {i}: {place:?}");
            let up = body.rigid.direction([0.0, 0.0, 1.0])[1];
            assert!(up > 0.9999, "{keep:?} {i}: {up}");
            let spin = length(body.rigid.spin);
            assert!(spin < 1e-2, "{keep:?} {i}: {spin}");
        }
        let [all, four] = pile.areas();
        assert!(four > 0.6 * all, "{four} of {all}");
    }
}

#[test]
fn a_box_slides_down_a_slope_as_the_friction_says() {
    // tan 0.45 is less than 0.6, and tan 0.7 is more.
    for angle in [0.45_f64, 0.7] {
        let mut pile = Pile::new(Keep::Four);
        (pile.friction, pile.sleep) = (0.6, false);
        let turn = [(angle / 2.0).cos(), 0.0, 0.0, (angle / 2.0).sin()];
        let slope = pile.add(Shape::cuboid([3.0, 0.1, 1.0]), [0.0, 3.0, 0.0], 0.0);
        pile.bodies[slope].rigid.set_orientation(turn);
        let start = pile.bodies[slope].rigid.to_world([1.0, 0.2, 0.0]);
        let number = pile.add(Shape::cuboid([0.1, 0.1, 0.1]), start, 500.0);
        pile.bodies[number].rigid.set_orientation(turn);
        run(&mut pile, 0.5);
        let gone = length(sub(pile.bodies[number].rigid.position, start));
        let speeding = 9.81 * (angle.sin() - 0.6 * angle.cos()).max(0.0);
        let expected = 0.5 * speeding * 0.5_f64.powi(2);
        let far = (gone - expected).abs();
        assert!(far < 0.03 * expected + 1e-4, "{gone} {expected}");
    }
}

#[test]
fn only_the_tower_that_was_hit_wakes_up() {
    let mut pile = Pile::new(Keep::Four);
    for x in [-1.0, 0.0, 1.0] {
        tower(&mut pile, x, 4);
    }
    run(&mut pile, 2.0);
    assert!(pile.bodies.iter().all(|body| body.asleep));
    assert_eq!([0, 5, 11].map(|i| pile.bodies[i].island), [0, 4, 8]);

    let ball = pile.add(Shape::Ball(0.08), [-2.0, 0.5, 0.0], 3000.0);
    pile.bodies[ball].rigid.velocity = [6.0, 0.0, 0.0];
    run(&mut pile, 0.2);
    assert!(pile.bodies[..4].iter().all(|body| !body.asleep));
    assert!(pile.bodies[4..12].iter().all(|body| body.asleep));

    // Everything on the floor is one island if the floor connects.
    pile.floor_connects = true;
    run(&mut pile, STEP);
    assert!(pile.bodies[..12].iter().all(|body| !body.asleep));
}

#[test]
fn in_the_plane_a_fast_ball_does_not_get_past_a_thin_slice() {
    let mut pile = Pile::new(Keep::All);
    (pile.flat, pile.gravity) = (true, 0.0);
    let ball = pile.add(Shape::Ball(0.09), [-0.5, 2.0, 0.0], 700.0);
    pile.bodies[ball].rigid.velocity = [10.0, 0.0, 0.0];
    pile.add(Shape::cuboid([0.12, 0.1, 0.02]), [0.0, 2.0, 0.0], 700.0);
    run(&mut pile, 0.3);
    let [ball, slice] = [0, 1].map(|i| pile.bodies[i].rigid.position);
    assert!(ball[0] + 0.2 < slice[0], "{ball:?} {slice:?}");
    assert_eq!((ball[2], slice[2]), (0.0, 0.0));
}

#[test]
fn a_hit_in_the_air_keeps_the_momentum() {
    let mut pile = Pile::new(Keep::All);
    (pile.gravity, pile.bounce) = (0.0, 0.5);
    let ball = pile.add(Shape::Ball(0.1), [-0.6, 2.1, 0.02], 1000.0);
    pile.bodies[ball].rigid.velocity = [4.0, 0.0, 0.0];
    pile.add(Shape::drum(0.2, 0.1, 6), [0.0, 2.0, 0.0], 500.0);
    let momentum = |pile: &Pile| {
        let each = pile.bodies.iter();
        let each = each.map(|b| b.rigid.velocity.map(|v| b.rigid.mass() * v));
        each.fold([0.0; 3], |sum, p| [0, 1, 2].map(|k| sum[k] + p[k]))
    };
    let (before, energy) = (momentum(&pile), pile.energy());
    run(&mut pile, 0.5);
    let lost = length(sub(momentum(&pile), before));
    assert!(lost < 1e-9 * length(before), "{lost}");
    let hit = &pile.bodies[1].rigid;
    assert!(hit.velocity[0] > 1.0 && length(hit.spin) > 0.1);
    assert!(pile.energy() < energy);
}
