use algorithms::mechanics::wind_suction::{SuctionCupSim, WindWorld};

#[test]
fn wind_pushes_flag_and_lighter_block_farther() {
    let mut world = WindWorld::new();
    world.wind_speed = 11.0;
    world.gustiness = 1.5;
    let foam_start = world.blocks[0].pos[0];
    let steel_start = world.blocks[2].pos[0];
    for _ in 0..100 {
        world.step(1.0 / 60.0);
    }
    assert!(
        world.flag_reach() > 1.2,
        "flag reach = {}",
        world.flag_reach()
    );
    let foam_dx = world.blocks[0].pos[0] - foam_start;
    let steel_dx = world.blocks[2].pos[0] - steel_start;
    assert!(
        foam_dx > steel_dx + 0.1,
        "foam_dx={foam_dx}, steel_dx={steel_dx}"
    );
}

#[test]
fn suction_cup_holds_under_capacity_and_pops_off_on_peel_or_overload() {
    let mut cup = SuctionCupSim::new();
    cup.pull_force = 60.0;
    cup.peel_angle_deg = 0.0;
    let safe = cup.step();
    assert!(safe.attached);
    assert!(safe.seal_integrity > 0.5);

    // Peel at steep angle with moderate load pops off.
    cup.pull_force = 260.0;
    cup.peel_angle_deg = 65.0;
    let popped = cup.step();
    assert!(!popped.attached);
    assert_eq!(popped.seal_integrity, 0.0);

    // Reattach restores sealed state.
    cup.pull_force = 40.0;
    cup.peel_angle_deg = 0.0;
    cup.reattach();
    assert!(cup.step().attached);
}
