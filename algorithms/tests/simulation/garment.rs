use algorithms::simulation::garment::{Fabric, Garment, Solver, form::Form, pattern::Pattern};
use std::f32::consts::FRAC_PI_2;

fn dressed(pattern: &Pattern, grain: f32) -> Garment {
    let mut garment = Garment::new(pattern, Fabric::COTTON, grain);
    garment.form = Some(Form::default());
    garment.sew();
    garment
}

fn run(garment: &mut Garment, steps: usize) {
    for _ in 0..steps {
        garment.step();
    }
}

fn height_of(garment: &Garment, pick: fn(f32, f32) -> f32) -> f32 {
    garment.positions.iter().map(|p| p[1]).reduce(pick).unwrap()
}

/// Force of a strip of cloth for each meter of width, divided by the stretch.
fn stiffness(fabric: Fabric, grain: f32, stretch: f32) -> f32 {
    let (width, length) = (0.02, 0.3);
    let pattern = Pattern::strip(width, length, 300);
    let mut strip = Garment::new(&pattern, fabric, grain);
    strip.gravity = false;
    let end = |y: f64| -> Vec<usize> {
        let near = |p: &[f32; 2]| (f64::from(p[1]) - y).abs() < 1e-6;
        (0..pattern.flat.len())
            .filter(|&i| near(&pattern.flat[i]))
            .collect()
    };
    let (low, high) = (end(0.0), end(length));
    for &i in low.iter().chain(&high) {
        strip.pinned[i] = true;
    }
    for &i in &high {
        strip.positions[i][1] *= 1.0 + stretch;
    }
    run(&mut strip, 150);
    -strip.force_on(&high)[1] / width as f32 / stretch
}

#[test]
fn a_strip_is_as_stiff_as_the_formula_says() {
    // A stiffer shear than that of cotton, or the clamped ends would need a very long strip.
    let fabric = Fabric {
        shear: 100.0,
        ..Fabric::COTTON
    };
    for degrees in [0.0_f32, 45.0, 90.0] {
        let grain = degrees.to_radians();
        let (measured, formula) = (stiffness(fabric, grain, 0.01), fabric.stiffness_at(grain));
        let error = measured / formula - 1.0;
        assert!(error.abs() < 0.08, "{degrees}: {measured} and {formula}");
    }
    // Across the threads, cotton gives way 15 times as easily.
    let cotton = Fabric::COTTON;
    let soft = cotton.stiffness_at(0.5 * FRAC_PI_2);
    assert!(cotton.warp / soft > 15.0 && soft < 60.0);
}

#[test]
fn each_round_goes_down_with_any_solver() {
    let pattern = Pattern::skirt(0.76, 0.3, 0.5, 250);
    for solver in [Solver::OneByOne, Solver::Plain, Solver::Blocks] {
        let mut skirt = Garment::new(&pattern, Fabric::COTTON, 0.3);
        // Somebody crumples the cloth.
        for (i, p) in skirt.positions.iter_mut().enumerate() {
            p[2] += 0.02 * (i as f32 * 1.7).sin();
            p[0] *= 0.9 + 0.05 * (i as f32).cos();
        }
        (skirt.solver, skirt.inner_rounds) = (solver, 3);
        skirt.sew();
        skirt.begin();
        let mut before = skirt.energy();
        for _ in 0..30 {
            skirt.round();
            let now = skirt.energy();
            assert!(
                now <= before * (1.0 + 1e-5),
                "{solver:?}: {before} to {now}"
            );
            before = now;
        }
    }
}

#[test]
fn seams_close_and_the_skirt_stays_on_the_hips() {
    let pattern = Pattern::skirt(0.76, 0.4, 0.4, 400);
    let mut skirt = dressed(&pattern, 0.0);
    run(&mut skirt, 240);
    assert!(skirt.is_sewn());
    for thread in pattern.threads.iter().filter(|t| t.is_seam) {
        let [a, b] = thread.ends.map(|e| skirt.positions[e as usize]);
        let gap = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
        assert!(gap < 2e-3, "a seam is {gap} m open");
    }
    let [top, hem] = [height_of(&skirt, f32::max), height_of(&skirt, f32::min)];
    assert!(top > 0.95 && top < 1.15, "{top}");
    assert!(hem > 0.5 && hem < 0.75, "{hem}");
    // Nothing is inside of the form.
    let form = Form::default();
    let deep = |p: &[f32; 3]| form.depth(*p, 0.0).map_or(0.0, |d| d.0);
    let deepest = skirt.positions.iter().map(deep).fold(0.0, f32::max);
    assert!(deepest < 2e-3, "{deepest}");
}

#[test]
fn a_wide_waist_lets_the_skirt_fall() {
    let pattern = Pattern::skirt(1.08, 0.45, 0.3, 250);
    let mut skirt = dressed(&pattern, 0.0);
    run(&mut skirt, 240);
    assert!(height_of(&skirt, f32::max) < 0.8);
}

#[test]
fn a_bias_cut_hangs_lower() {
    let pattern = Pattern::skirt(0.76, 0.5, 0.2, 400);
    let hems = [0.0, 0.5 * FRAC_PI_2].map(|grain| {
        let mut skirt = dressed(&pattern, grain);
        run(&mut skirt, 360);
        height_of(&skirt, f32::min)
    });
    assert!(hems[0] - hems[1] > 0.005, "{hems:?}");
}

/// Average height of the hem and its average distance from the middle of the form.
fn hem_of(pattern: &Pattern, garment: &Garment) -> [f32; 2] {
    let hem = pattern.hem();
    let mean = |f: &dyn Fn([f32; 3]) -> f32| {
        let places = hem.iter().map(|&i| garment.positions[i as usize]);
        places.map(f).sum::<f32>() / hem.len() as f32
    };
    [mean(&|p| p[1]), mean(&|p| p[0].hypot(p[2]))]
}

#[test]
#[ignore = "slow, it makes the numbers in the text of the page"]
fn the_bias_cut_of_the_page() {
    let pattern = Pattern::skirt(0.76, 0.45, 0.3, 900);
    let [straight, bias] = [0.0, 0.5 * FRAC_PI_2].map(|grain| {
        let mut skirt = dressed(&pattern, grain);
        run(&mut skirt, 480);
        hem_of(&pattern, &skirt)
    });
    println!("height and radius of the hem: {straight:?} and {bias:?}");
    assert!((straight[0] - bias[0] - 0.04).abs() < 0.01);
}

#[test]
#[ignore = "slow, it makes the numbers in the text of the page"]
fn rounds_until_a_hundredth_is_left() {
    let pattern = Pattern::skirt(0.76, 0.45, 0.5, 900);
    let mut skirt = dressed(&pattern, 0.0);
    (skirt.rounds, skirt.inner_rounds) = (5, 8);
    while !skirt.is_sewn() {
        skirt.step();
    }
    let all = skirt.compare(&[Solver::OneByOne, Solver::Plain, Solver::Blocks], 2000);
    let rounds = |k: usize, part: f32| {
        let mean = |e: &Vec<f32>| e.iter().sum::<f32>();
        all[k]
            .iter()
            .position(|e| mean(e) < part * mean(&all[k][0]))
    };
    let [plain, blocks] = [1, 2].map(|k| rounds(k, 0.01).unwrap());
    println!("{plain} rounds without blocks, {blocks} with blocks");
    assert_eq!(rounds(0, 0.1), None);
    assert!((150..180).contains(&plain) && (115..145).contains(&blocks));
}

#[test]
fn conjugate_gradients_beat_relaxation() {
    let pattern = Pattern::skirt(0.76, 0.45, 0.5, 400);
    let mut skirt = dressed(&pattern, 0.0);
    while !skirt.is_sewn() {
        skirt.step();
    }
    let all = skirt.compare(&[Solver::OneByOne, Solver::Plain, Solver::Blocks], 60);
    let mean = |e: &Vec<f32>| e.iter().sum::<f32>() / e.len() as f32;
    let [relaxed, plain, blocks] = [0, 1, 2].map(|k| mean(&all[k][60]) / mean(&all[k][0]));
    assert!(
        blocks < plain && plain < relaxed,
        "{relaxed} {plain} {blocks}"
    );
}

#[test]
fn every_garment_of_the_page_survives() {
    let survives = |make: fn(f64, f64, f64, usize) -> Pattern, length: f64| {
        for flare in [0.3, 1.0] {
            for waist in [0.7, 1.04] {
                for grain in [0.0, 0.5 * FRAC_PI_2] {
                    let pattern = make(waist, length, flare, 220);
                    let mut garment = dressed(&pattern, grain);
                    (garment.rounds, garment.inner_rounds) = (4, 8);
                    for step in 0..180 {
                        // The form turns, and a hand pulls.
                        let turn = (step as f32 * 0.07).sin();
                        garment.form.as_mut().unwrap().angle = 1.1 * turn;
                        let pulls = step > 140;
                        garment.hand = pulls.then_some((3, [1.0, 1.5, 1.0]));
                        garment.step();
                    }
                    assert!(garment.is_sewn());
                    let far = |p: &[f32; 3]| p.iter().any(|v| !v.is_finite() || v.abs() > 30.0);
                    assert!(!garment.positions.iter().any(far));
                    let [warp, weft, _] = garment.strain();
                    let name = format!("{length} {flare} {waist} {grain}: {warp} {weft}");
                    assert!(warp.abs() < 0.1 && weft.abs() < 0.1, "{name}");
                }
            }
        }
    };
    std::thread::scope(|all| {
        for make in [Pattern::skirt, Pattern::dress] {
            for length in [0.25, 0.7] {
                all.spawn(move || survives(make, length));
            }
        }
    });
}

#[test]
fn both_pieces_have_edges_that_fit() {
    for pattern in [
        Pattern::skirt(0.76, 0.5, 0.0, 500),
        Pattern::skirt(0.76, 0.5, 1.0, 500),
        Pattern::dress(0.82, 0.5, 0.6, 500),
    ] {
        let at = |i: u32| pattern.flat[i as usize];
        let area: f32 = pattern
            .triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(at);
                0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs()
            })
            .sum();
        assert!(area > 0.3 && pattern.flat.len() < 700);
        // Each particle belongs to a triangle, and each seam joins two pieces.
        let mut used = vec![false; pattern.flat.len()];
        pattern
            .triangles
            .as_flattened()
            .iter()
            .for_each(|i| used[*i as usize] = true);
        assert!(used.iter().all(|u| *u));
        for thread in pattern.threads.iter().filter(|t| t.is_seam) {
            let [a, b] = thread.ends;
            assert!(a < pattern.pieces[1] && b >= pattern.pieces[1]);
            assert!((at(a)[1] - at(b)[1]).abs() < 1e-6);
        }
    }
    // A full circle with a hole: π·((r + 0.5)² − r²) for a waist of 2π·r.
    let circle = Pattern::skirt(0.76, 0.5, 1.0, 2000);
    let at = |i: u32| circle.flat[i as usize];
    let area: f32 = circle
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(at);
            0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs()
        })
        .sum();
    let right = 0.76 * 0.5 + std::f32::consts::PI * 0.25;
    assert!((area / right - 1.0).abs() < 0.01, "{area} {right}");
}
