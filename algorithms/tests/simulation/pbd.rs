use algorithms::simulation::pbd::PbdComparison;

#[test]
fn xpbd_stays_more_iteration_invariant_than_classic_pbd() {
    let run = |iters: usize, xpbd: bool| {
        let mut sim = PbdComparison::new(10);
        sim.set_params(iters, 1.0 / 60.0, 0.25, 0.00025);
        for _ in 0..90 {
            sim.step();
        }
        sim.tip_sag(xpbd)
    };

    let pbd_low = run(2, false);
    let pbd_high = run(20, false);
    let xpbd_low = run(2, true);
    let xpbd_high = run(20, true);

    let pbd_shift = (pbd_high - pbd_low).abs();
    let xpbd_shift = (xpbd_high - xpbd_low).abs();
    assert!(
        pbd_shift > 0.05,
        "PBD should depend on iteration count: {pbd_shift}"
    );
    assert!(
        xpbd_shift < pbd_shift,
        "XPBD shift ({xpbd_shift}) should be smaller than PBD shift ({pbd_shift})"
    );
    let mut sim = PbdComparison::new(10);
    sim.poke();
    sim.step();
    assert!(sim.stretch_pct(true).is_finite());
}
