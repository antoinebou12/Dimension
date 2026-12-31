//! The plans for the graphics card. None of this needs one.

use physics::gpu::{
    GpuFluid, GpuRigid, GpuRules, GpuTank, Pass, Plan, RIGID_COLORS, Role, TankMotion, Work,
};
use physics::{CollisionShape, RigidBody};

const BALL: CollisionShape = CollisionShape::Sphere { radius: 0.5 };

fn pile(count: usize) -> GpuRigid {
    let floor = CollisionShape::Box {
        half_extents: [50.0, 1.0, 50.0],
    };
    let mut bodies = vec![RigidBody::kinematic([0.0, -1.0, 0.0], floor)];
    bodies.extend((1..count).map(|i| RigidBody::new([0.0, i as f32, 0.0], 1.0, BALL)));
    GpuRigid::new(&bodies, 1, GpuRules::default()).unwrap()
}

fn water() -> GpuFluid {
    let block = [[0.0, 0.0, 0.0], [5.0, 5.0, 8.0]];
    let tank = GpuTank {
        pillar: Some([3.0, 4.0, 1.0]),
        ..GpuTank::new([16.0, 8.0, 8.0], vec![block], 50_000)
    };
    GpuFluid::new(tank, || 0.5)
}

fn entries(plan: &Plan, passes: &[Pass]) -> Vec<&'static str> {
    let entry = |pass: &Pass| plan.kernels[pass.kernel].entry;
    passes.iter().map(entry).collect()
}

fn words(plan: &Plan, name: &str) -> Vec<usize> {
    let named = plan.buffers.iter().filter(|b| b.name == name);
    named.map(|b| b.words).collect()
}

#[test]
fn every_kernel_finds_all_buffers_that_its_shader_names() {
    for plan in [pile(100).plan(), water().plan()] {
        for kernel in &plan.kernels {
            assert!(!kernel.bindings.is_empty(), "{}", kernel.entry);
            for binding in &kernel.bindings {
                let what = format!("{} in {}", binding.name, kernel.entry);
                assert!(!binding.buffers.is_empty(), "nothing for {what}");
                let uniform = format!("var<uniform> {}:", binding.name);
                let uniform = kernel.shader.contains(&uniform);
                for &buffer in &binding.buffers {
                    let role = plan.buffers[buffer].role;
                    assert_eq!(role == Role::Uniform, uniform, "{what}");
                }
            }
        }
    }
}

#[test]
fn forty_thousand_bodies_fit_into_the_buffers_of_every_browser() {
    let world = pile(40_000);
    let plan = world.plan();
    assert_eq!(words(plan, "bodies"), [16 * 40_000]);
    assert_eq!(words(plan, "shapes"), [4 * 40_000]);
    // This much is promised by WebGPU, and more only by some cards.
    let most = plan.buffers.iter().map(|b| 4 * b.words).max().unwrap();
    assert!(most <= 128 << 20, "{most} bytes");
}

#[test]
fn a_step_colors_the_contacts_and_then_solves_color_by_color_in_each_substep() {
    let mut world = pile(500);
    world.learn(&[0, 9, 0, 0, 4], 0);
    let colors = world.likely_colors();
    let passes = world.step();
    let names = entries(world.plan(), &passes);
    let place = |name| names.iter().position(|&n| n == name).unwrap();
    let order = "reset enter clear hand_out find_pairs find_contacts keep bid settle count_colors \
                 sum_colors sort_colors fall forget remember";
    assert!(order.split(' ').is_sorted_by_key(place), "{names:?}");

    let (from, to) = (place("fall"), place("forget"));
    let length = 2 + 3 * colors;
    assert_eq!(to - from, 6 * length);
    for start in (from..to).step_by(length) {
        let one =
            ["repeat_pushes", "press", "calm"].map(|name| (0..colors).map(move |c| (name, c)));
        let [repeat, press, calm] = one;
        let wanted: Vec<_> = [("fall", 0)]
            .into_iter()
            .chain(repeat)
            .chain(press)
            .chain([("travel", 0)])
            .chain(calm)
            .collect();
        let rounds = passes[start..start + length].iter().map(|pass| pass.round);
        let found: Vec<_> = names[start..].iter().copied().zip(rounds).collect();
        assert_eq!(found, wanted);
    }
}

#[test]
fn the_older_the_count_of_colors_is_the_more_colors_are_solved() {
    assert!(RIGID_COLORS.contains("const COLORS = 32u;"));
    let mut world = pile(10);
    assert_eq!(world.likely_colors(), 32);
    for _ in 0..5 {
        let _ = world.step();
    }
    let found = world.learn(&[20, 10, 1500, 0, 7], 5);
    assert!((found.depth - 0.0015).abs() < 1e-6);
    assert_eq!(world.likely_colors(), 10);
    let _ = world.step();
    let _ = world.step();
    assert_eq!(world.likely_colors(), 12);
    // An answer that was on its way for longer does not count any more.
    world.learn(&[0, 1, 0, 0, 1], 2);
    assert_eq!(world.likely_colors(), 12);
}

#[test]
fn the_sums_of_the_grid_go_up_until_one_block_is_left() {
    let world = pile(40_000);
    let plan = world.plan();
    let parts: Vec<_> = plan.buffers.iter().filter(|b| b.name == "part").collect();
    let (mut place, mut count) = (0, 131_072 + 2);
    for part in &parts {
        assert_eq!(part.content[..3], [place, count, place + count]);
        place += count;
        count = count.div_ceil(256);
    }
    assert_eq!((parts.len(), count), (3, 1));
    assert_eq!(words(plan, "starts"), [place as usize + 1]);
}

#[test]
fn only_balls_and_boxes_get_in() {
    let capsule = CollisionShape::Capsule {
        radius: 0.2,
        half_height: 0.5,
    };
    let capsule = [RigidBody::new([0.0; 3], 1.0, capsule)];
    assert!(GpuRigid::new(&capsule, 0, GpuRules::default()).is_none());
    let world = pile(10);
    let ball = [RigidBody::new([1.0, 2.0, 3.0], 4.0, BALL)];
    assert!(world.replace(3, &capsule).is_none());
    assert!(world.replace(10, &ball).is_none());
    let [state, shape] = world.replace(3, &ball).unwrap();
    assert_eq!((state.at, shape.at), (48, 12));
    let numbers: Vec<_> = state.words.iter().map(|&w| f32::from_bits(w)).collect();
    // The quaternion starts with its axis here, and with its angle in the body.
    assert_eq!(numbers[..8], [1.0, 2.0, 3.0, 0.25, 0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn water_fills_its_block_and_leaves_out_the_pillar() {
    let water = water();
    let tank = water.tank();
    let drops = &water.plan().buffers[water.drops()[0]].content;
    assert_eq!(drops.len(), 20 * water.count());
    // The pillar has π of the 40 m² on the ground. Rows of particles only come as a whole.
    let wanted = 50_000.0 * (1.0 - std::f32::consts::PI / 40.0);
    let share = water.count() as f32 / wanted;
    assert!((share - 1.0).abs() < 0.05, "{share}");
    for drop in drops.chunks(20) {
        let [x, y, z] = tank.place([0, 1, 2].map(|k| f32::from_bits(drop[k])));
        assert!(x > 0.0 && x < 5.0 && y > 0.0 && y < 5.0 && z > 0.0 && z < 8.0);
        assert!((x - 3.0).hypot(z - 4.0) > 0.99);
    }
}

#[test]
fn water_changes_its_buffer_whenever_it_is_sorted() {
    let mut water = water();
    let substeps = water.tank().substeps() as usize;
    for step in 0..9 {
        let before = water.drops();
        let (tank, passes) = water.step(TankMotion::default());
        assert_eq!(water.plan().buffers[tank.buffer].words, tank.words.len());
        let names = entries(water.plan(), &passes);
        let sorted = step % 4 == 0;
        assert_eq!(names.contains(&"sort_drops"), sorted);
        assert_eq!(water.drops() != before, sorted);
        let scatter = names.iter().filter(|&&name| name == "scatter");
        assert_eq!(scatter.count(), substeps);
        assert!(passes.iter().all(|pass| pass.work != Work::Teams(0)));
    }
}
