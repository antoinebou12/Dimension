use algorithms::gradients::shading::{
    Material, SceneFit, UNKNOWNS, difference, draw, normals, picture,
};
use algorithms::gradients::tape::Tape;
use algorithms::more_statistic::Pcg32;

const MATERIALS: [Material; 3] = [Material::Matte, Material::Plastic, Material::Metal];
const TRUTH: [f64; UNKNOWNS] = [0.7, 0.5, 4.0, 3.5, 2.5, 0.7, 0.25, 0.1, 0.35];
const START: [f64; UNKNOWNS] = [-0.6, 0.0, 2.0, 2.0, 2.0, 0.5, 0.5, 0.5, 0.7];

fn ball(side: usize) -> Vec<[f64; 3]> {
    normals(side).into_iter().flatten().collect()
}

fn random_scene(random: &mut Pcg32) -> [f64; UNKNOWNS] {
    let mut between = |low: f64, high: f64| low + (high - low) * random.unit();
    let mut scene = [0.0; UNKNOWNS];
    scene[0] = between(-1.4, 1.4);
    scene[1] = between(-1.2, 1.2);
    for light in &mut scene[2..5] {
        *light = between(0.5, 6.0);
    }
    for color in &mut scene[5..8] {
        *color = between(0.05, 0.95);
    }
    scene[8] = between(0.2, 1.0);
    scene
}

#[test]
fn both_renderers_draw_the_same_picture() {
    let ball = ball(24);
    let mut random = Pcg32::new(1);
    for material in MATERIALS {
        for _ in 0..5 {
            let scene = random_scene(&mut random);
            let tape = Tape::silent();
            let taped = draw(&tape.inputs(scene), material, &ball);
            for (a, b) in taped.iter().zip(picture(&scene, material, &ball)) {
                for (a, b) in a.iter().zip(b) {
                    assert!(
                        (a.value - b).abs() < 1e-10 * (1.0 + b),
                        "{material:?} {} {b}",
                        a.value
                    );
                }
            }
        }
    }
}

#[test]
fn every_slope_fits_a_small_change_of_the_scene() {
    let ball = ball(24);
    let mut random = Pcg32::new(2);
    for material in MATERIALS {
        let target = picture(&random_scene(&mut random), material, &ball);
        for _ in 0..4 {
            let scene = random_scene(&mut random);
            let mut fit = SceneFit::new(scene, material, ball.clone(), target.clone());
            let (_, slope) = fit.slope();
            for number in 0..UNKNOWNS {
                let at = |change: f64| {
                    let mut scene = scene;
                    scene[number] += change;
                    let tape = Tape::silent();
                    difference(&draw(&tape.inputs(scene), material, &ball), &target).value
                };
                let near = (at(1e-6) - at(-1e-6)) / 2e-6;
                let exact = slope[number];
                let size = 1e-4 * (1.0 + exact.abs());
                assert!(
                    (near - exact).abs() < size,
                    "{material:?} {number}: {near} {exact}"
                );
            }
        }
    }
}

fn found(material: Material, start: [f64; UNKNOWNS]) -> ([f64; UNKNOWNS], f64) {
    let ball = ball(32);
    let target = picture(&TRUTH, material, &ball);
    let mut fit = SceneFit::new(start, material, ball, target);
    let mut off = 0.0;
    for _ in 0..1000 {
        off = fit.step(0.06).sqrt();
        if off < 2e-4 {
            break;
        }
    }
    (fit.scene, off)
}

#[test]
fn a_highlight_tells_light_and_color_apart() {
    let (scene, off) = found(Material::Plastic, START);
    assert!(off < 2e-4, "{off}");
    for (number, (found, truth)) in scene.iter().zip(TRUTH).enumerate() {
        assert!(
            (found - truth).abs() < 0.02 * truth.max(1.0),
            "{number}: {found} {truth}"
        );
    }
}

#[test]
fn a_step_that_jumps_out_of_the_valley_is_taken_back() {
    // A bright light on smooth plastic: the valley is so narrow that these steps are too long.
    let ball = ball(24);
    let mut truth = TRUTH;
    truth[8] = 0.2;
    let target = picture(&truth, Material::Plastic, &ball);
    let mut fit = SceneFit::new(START, Material::Plastic, ball, target);
    let offs: Vec<f64> = (0..600).map(|_| fit.step(0.15)).collect();
    let best = offs.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(offs.iter().skip(300).any(|off| *off <= best));
    assert!(best.sqrt() < 0.01, "{}", best.sqrt());
}

#[test]
fn chalk_only_tells_the_product_of_light_and_color() {
    let (scene, off) = found(Material::Matte, START);
    assert!(off < 1e-3, "{off}");
    assert!((scene[0] - TRUTH[0]).abs() < 1e-2 && (scene[1] - TRUTH[1]).abs() < 1e-2);
    for c in 0..3 {
        let product = scene[2 + c] * scene[5 + c];
        assert!((product - TRUTH[2 + c] * TRUTH[5 + c]).abs() < 1e-2);
    }
    // The pictures are equal, and still the light is not the true one.
    assert!((scene[2] - TRUTH[2]).abs() > 0.5, "{scene:?}");
    // A light that is twice as strong on a surface that is half as bright: the same picture.
    let ball = ball(16);
    let mut other = TRUTH;
    for c in 0..3 {
        other[2 + c] *= 2.0;
        other[5 + c] *= 0.5;
    }
    let [a, b] = [TRUTH, other].map(|scene| picture(&scene, Material::Matte, &ball));
    for (a, b) in a.as_flattened().iter().zip(b.as_flattened()) {
        assert!((a - b).abs() < 1e-14);
    }
}

#[test]
fn the_picture_of_slopes_adds_up_to_the_slope() {
    let ball = ball(20);
    let target = picture(&TRUTH, Material::Plastic, &ball);
    let mut fit = SceneFit::new(START, Material::Plastic, ball.clone(), target.clone());
    let now = picture(&START, Material::Plastic, &ball);
    let (_, slope) = fit.slope();
    for (number, exact) in slope.iter().enumerate() {
        let influence = fit.influence(number);
        let pixels = influence.as_flattened().iter();
        let off = now.as_flattened().iter().zip(target.as_flattened());
        let sum: f64 = pixels.zip(off).map(|(s, (a, b))| 2.0 * (a - b) * s).sum();
        let mean = sum / (3 * ball.len()) as f64;
        assert!((mean - exact).abs() < 1e-7, "{number}");
    }
}
