//! Per-frame update for the Aabb2d demo: Lissajous motion, collision Aabb2/Circle, world updates.

use collision::{Aabb2, Circle};
use render::demo::SHAPE_COLORS;
use render::{Aabb2dIds, Engine, Transform};

/// How far the small circle goes: far enough to leave the big circle, and then the loose box.
const PATH_SIZE: [f32; 2] = [3.4, 1.5];
/// Rounds per second.
const PATH_SPEED: f32 = 0.08;
const BALL1_RADIUS: f32 = 0.5;
const BALL2_RADIUS: f32 = 1.0;
const LOOSE_EXPAND: f32 = 1.5;
/// The small circle lies in front of the big one, and the boxes in front of both.
const LAYER: f32 = 0.01;

/// Colors for intersection and inclusion.
const BLUE: [f32; 4] = SHAPE_COLORS[0];
const GREEN: [f32; 4] = SHAPE_COLORS[2];
const RED: [f32; 4] = SHAPE_COLORS[3];
const VIOLET: [f32; 4] = SHAPE_COLORS[4];
const YELLOW: [f32; 4] = SHAPE_COLORS[5];

fn lissajous_2d(t: f32) -> [f32; 2] {
    use std::f32::consts::PI;
    [
        PATH_SIZE[0] * (2.0 * PI * t).sin(),
        PATH_SIZE[1] * (3.0 * PI * t).cos(),
    ]
}

/// Puts four unit lines around the box. New end points would make new meshes in every frame.
fn set_aabb_edges(
    world: &mut render::World,
    ids: &[render::EntityId; 4],
    aabb: &Aabb2,
    color: [f32; 4],
) {
    let corners = aabb.corners();
    for (i, &id) in ids.iter().enumerate() {
        let ([x0, y0], [x1, y1]) = (corners[i], corners[(i + 1) % 4]);
        let mut transform = Transform::with_position(x0, y0, 2.0 * LAYER);
        transform.rotation[2] = (y1 - y0).atan2(x1 - x0);
        transform.scale[0] = (x1 - x0).hypot(y1 - y0);
        world.set_transform(id, transform);
        world.set_color(id, color);
    }
}

/// Update the Aabb2d demo scene for this frame. Call before `render_frame` when demo is `RunDemo::Aabb2d`.
pub fn update_aabb2d_demo(engine: &mut Engine, ids: &Aabb2dIds, elapsed_secs: f32) {
    let t = elapsed_secs * PATH_SPEED;
    let ball1_xy = lissajous_2d(t);
    let circle1 = Circle::new(ball1_xy, BALL1_RADIUS);
    let circle2 = Circle::new([0.0, 0.0], BALL2_RADIUS);

    let aabb_ball1 = circle1.aabb();
    let aabb_ball2 = circle2.aabb();
    let bounding = aabb_ball1.union(&aabb_ball2);
    let loose_ball2 = aabb_ball2.expand(LOOSE_EXPAND);

    let intersect_color = if aabb_ball1.intersects(&aabb_ball2) {
        RED
    } else {
        GREEN
    };
    let include_color = if loose_ball2.contains(&aabb_ball1) {
        BLUE
    } else {
        VIOLET
    };

    let world = engine.world_mut();

    world.set_transform(
        ids.ball1,
        Transform::with_position(ball1_xy[0], ball1_xy[1], LAYER),
    );
    if let Some(node) = world.get_mut(ids.ball1) {
        node.transform.scale = [BALL1_RADIUS, BALL1_RADIUS, 1.0];
    }
    world.set_color(ids.ball1, intersect_color);

    world.set_transform(ids.ball2, Transform::with_position(0.0, 0.0, 0.0));
    if let Some(node) = world.get_mut(ids.ball2) {
        node.transform.scale = [BALL2_RADIUS, BALL2_RADIUS, 1.0];
    }
    // Darker, so that the small circle stands out.
    let [r, g, b, a] = intersect_color;
    world.set_color(ids.ball2, [0.3 * r, 0.3 * g, 0.3 * b, a]);

    set_aabb_edges(world, &ids.aabb1, &aabb_ball1, intersect_color);
    set_aabb_edges(world, &ids.aabb2, &aabb_ball2, intersect_color);
    set_aabb_edges(world, &ids.bounding, &bounding, YELLOW);
    set_aabb_edges(world, &ids.loose, &loose_ball2, include_color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_shows_every_case() {
        let big = Circle::new([0.0, 0.0], BALL2_RADIUS).aabb();
        let loose = big.expand(LOOSE_EXPAND);
        let mut seen = std::collections::HashSet::new();
        for i in 0..400 {
            let small = Circle::new(lissajous_2d(i as f32 / 200.0), BALL1_RADIUS).aabb();
            seen.insert((big.intersects(&small), loose.contains(&small)));
        }
        // Touching inside the loose box, apart inside it, and apart outside.
        assert_eq!(seen, [(true, true), (false, true), (false, false)].into());
    }

    #[test]
    fn edges_go_around_the_box() {
        let mut world = render::World::new();
        let root = world.root_entity();
        let ids = std::array::from_fn(|_| world.spawn(root));
        let aabb = Circle::new([1.0, 2.0], 0.5).aabb();
        set_aabb_edges(&mut world, &ids, &aabb, RED);
        let corners = aabb.corners();
        for (i, id) in ids.into_iter().enumerate() {
            let t = &world.get(id).unwrap().transform;
            // The end of the unit line after scaling, turning and moving it.
            let (sin, cos) = t.rotation[2].sin_cos();
            let end = [
                t.position[0] + t.scale[0] * cos,
                t.position[1] + t.scale[0] * sin,
            ];
            let next = corners[(i + 1) % 4];
            assert!((end[0] - next[0]).abs() < 1e-5 && (end[1] - next[1]).abs() < 1e-5);
        }
    }
}
