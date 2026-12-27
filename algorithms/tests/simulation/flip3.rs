use algorithms::simulation::flip3::FlipWater3;

const STEP: f32 = 1.0 / 60.0;

fn dam3() -> FlipWater3 {
    let mut w = FlipWater3::new(16, 12, 10, 0.06);
    w.fill([0.06, 0.06, 0.06], [0.36, 0.48, 0.54]);
    w
}

#[test]
fn flip3_dam_break_spreads_and_stays_inside_walls() {
    let mut w = dam3();
    let count = w.positions.len();
    assert!(count > 400);
    for _ in 0..80 {
        w.step(STEP, 18);
    }
    assert_eq!(w.positions.len(), count);
    assert!(w.positions.iter().any(|p| p[0] > 0.65));
    let [nx, ny, nz] = w.size();
    for p in &w.positions {
        assert!(p[0] >= 0.06 && p[0] <= (nx as f32 - 1.0) * 0.06);
        assert!(p[1] >= 0.06 && p[1] <= (ny as f32 - 1.0) * 0.06);
        assert!(p[2] >= 0.06 && p[2] <= (nz as f32 - 1.0) * 0.06);
    }
}

#[test]
fn flip3_pressure_reduces_interior_divergence() {
    let mut w = dam3();
    w.firmness = 0.0;
    for _ in 0..20 {
        w.step(STEP, 20);
    }
    w.move_particles(STEP);
    w.write_grid();
    w.solve_pressure(STEP, 0);
    let before = w.largest_divergence();
    w.solve_pressure(STEP, 120);
    assert!(
        w.largest_divergence() < 0.05 * before,
        "before={before} after={}",
        w.largest_divergence()
    );
}

#[test]
fn flip3_retains_more_energy_than_pic_and_firmness_prevents_collapse() {
    let run = |flip: f32, firmness: f32| {
        let mut w = dam3();
        w.flip = flip;
        w.firmness = firmness;
        let mut ke_sum = 0.0_f32;
        for i in 0..120 {
            w.step(STEP, 18);
            if i >= 60 {
                ke_sum += w.energy()[0];
            }
        }
        (ke_sum, w.wet_cells())
    };
    let (flip_ke, firm_cells) = run(0.95, 0.12);
    let (pic_ke, _) = run(0.0, 0.12);
    let (_, limp_cells) = run(0.95, 0.0);
    assert!(flip_ke > 1.8 * pic_ke, "flip={flip_ke} pic={pic_ke}");
    assert!(
        firm_cells >= limp_cells,
        "firm={firm_cells} limp={limp_cells}"
    );
}
