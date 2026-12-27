use std::f64::consts::{PI, SQRT_2};

use algorithms::mechanics::rough_contact::{
    Contact, Grid, Peak, RoughError, RoughSurface, Theory, Tip,
};
use algorithms::more_statistic::Pcg32;

/// Rubber with peaks as round as a ball of 10 µm. Lengths in µm, the modulus in MPa.
const TIP: Tip = Tip {
    radius: 10.0,
    modulus: 4.0,
};

fn close(a: f64, b: f64, relative: f64) {
    assert!(
        (a - b).abs() <= relative * b.abs().max(1e-12),
        "{a} is not {b}"
    );
}

fn surface(side: usize, spread: f64, seed: u64) -> RoughSurface {
    RoughSurface::random(TIP, [side, side], 10.0, spread, &mut Pcg32::new(seed)).unwrap()
}

#[test]
fn one_ball_follows_hertz() {
    // A steel ball with a radius of 10 mm on a steel plate under 100 N. By the formula for a load,
    // the contact has the radius (3 F R / 4 E)^(1/3).
    let steel = Tip {
        radius: 10.0,
        modulus: 0.5 * 210_000.0 / (1.0 - 0.3 * 0.3),
    };
    let depth = steel.depth(100.0);
    let edge = (0.75 * 100.0 * 10.0 / steel.modulus).cbrt();
    close(steel.area(depth), PI * edge * edge, 1e-12);
    close(edge, 0.1866, 1e-3);
    close(
        steel.highest_pressure(depth),
        1.5 * 100.0 / (PI * edge * edge),
        1e-12,
    );
    close(steel.load(depth), 100.0, 1e-12);
    // The slope of the load.
    let slope = (steel.load(depth + 1e-7) - steel.load(depth - 1e-7)) / 2e-7;
    close(slope, steel.stiffness(depth), 1e-6);
    // All of the pressure together is the load.
    let rings = 4000;
    let step = edge / f64::from(rings);
    let sum: f64 = (0..rings)
        .map(|i| (f64::from(i) + 0.5) * step)
        .map(|r| 2.0 * PI * r * step * steel.pressure(depth, r))
        .sum();
    close(sum, 100.0, 1e-4);
}

/// Every small piece of pressure pulls down the surface around it by `force / (π E distance)`
/// (Boussinesq). The sum over the contact has to be the shape that the formula gives.
#[test]
fn the_shape_around_a_spot_is_the_sum_of_all_forces() {
    let depth = 0.8;
    let edge = (TIP.radius * depth).sqrt();
    for distance in [1.3 * edge, 2.0 * edge, 5.0 * edge] {
        let (rings, slices) = (400, 400);
        let mut down = 0.0;
        for ring in 0..rings {
            let r = (f64::from(ring) + 0.5) * edge / f64::from(rings);
            let force = TIP.pressure(depth, r) * r * (edge / f64::from(rings)) * 2.0 * PI
                / f64::from(slices);
            for slice in 0..slices {
                let angle = 2.0 * PI * (f64::from(slice) + 0.5) / f64::from(slices);
                let apart = (distance - r * angle.cos()).hypot(r * angle.sin());
                down += force / (PI * TIP.modulus * apart);
            }
        }
        let round = -distance * distance / (2.0 * TIP.radius);
        close(TIP.height(depth, distance), round - down, 1e-4);
    }
    // Inside, the plate holds it flat, and there is no jump at the edge.
    assert_eq!(TIP.height(depth, 0.5 * edge), -depth);
    close(TIP.height(depth, edge * (1.0 + 1e-9)), -depth, 1e-6);
}

#[test]
fn random_peaks_agree_with_the_integral() {
    let (side, spread) = (400, 0.5);
    let surface = surface(side, spread, 7);
    let theory = Theory {
        tip: TIP,
        density: 0.01,
        spread,
    };
    let visible = (side * side) as f64 * 100.0;
    for (height, tolerance) in [(-1.0, 0.01), (0.0, 0.01), (1.0, 0.02), (2.0, 0.05)] {
        let found = surface.contact(height * spread);
        let mean = theory.contact(height * spread);
        println!("{height}: {found:?} {mean:?}");
        close(found.peaks / visible, mean.peaks, tolerance);
        close(found.area / visible, mean.area, tolerance);
        close(found.load / visible, mean.load, 1.5 * tolerance);
        // The other way round: the same load gives the same height and the same area.
        let back = surface.press(found.load);
        assert!((back - height * spread).abs() < 1e-9, "{back}");
        let plate = theory.press(mean.load);
        assert!((plate - height * spread).abs() < 1e-9, "{plate}");
        let area = theory.contact(theory.press(found.load / visible)).area;
        close(found.area / visible, area, 0.01);
    }
}

#[test]
fn the_integral_has_known_values() {
    let theory = Theory {
        tip: TIP,
        density: 1.0,
        spread: 1.0,
    };
    let Contact { peaks, area, load } = theory.contact(0.0);
    close(peaks, 0.5, 1e-9);
    // The mean of the positive half of the bell curve is 1 / √(2π), and that of its power 3/2 is
    // 2^(3/4) Γ(5/4) / (2 √π).
    close(area, TIP.area(1.0) / (2.0 * PI).sqrt(), 1e-7);
    let gamma = 0.906_402_477_055_477;
    let mean = 2f64.powf(0.75) * gamma / (2.0 * PI.sqrt());
    close(load, TIP.load(1.0) * mean, 1e-7);
    // Far below the peaks, the plate touches all of them.
    close(theory.contact(-10.0).peaks, 1.0, 1e-9);
    close(theory.contact(-10.0).area, TIP.area(10.0), 1e-9);
}

/// How much larger the area gets with twice the load.
#[test]
fn only_different_heights_make_the_area_follow_the_load() {
    let growth = |surface: &RoughSurface, load: f64| {
        let area = |load| surface.contact(surface.press(load)).area;
        area(2.0 * load) / area(load)
    };
    let ball = 2f64.powf(2.0 / 3.0);
    let rough = surface(100, 0.5, 3);
    let even = surface(100, 0.0, 3);
    for (load, least) in [(100.0, 1.9), (1000.0, 1.9), (10_000.0, 1.84)] {
        let factor = growth(&rough, load);
        println!("{load} {factor}");
        assert!(factor > least && factor < 2.0, "{factor}");
        close(growth(&even, load), ball, 1e-9);
    }
    let one = RoughSurface::new(
        TIP,
        vec![Peak {
            at: [0.0; 2],
            height: 0.3,
        }],
    )
    .unwrap();
    close(growth(&one, 1.0), ball, 1e-9);
}

#[test]
fn the_visible_size_does_not_matter() {
    let whole = surface(200, 0.5, 11);
    let half = whole.under(1000.0).unwrap();
    assert!(half.peaks().len() * 2 == whole.peaks().len());
    for load in [500.0, 5000.0] {
        let [a, b] = [&whole, &half].map(|s| s.contact(s.press(load)).area);
        println!("{a} {b}");
        close(a, b, 0.08);
    }
}

#[test]
fn spots_merge() {
    let at = |x: f64, height: f64| Peak {
        at: [x, 0.0],
        height,
    };
    let surface = RoughSurface::new(TIP, vec![at(0.0, 0.0), at(4.0, -0.2), at(50.0, -0.1)]);
    let surface = surface.unwrap();
    // Circles with the radius √(10 · depth): 1 and nothing, then 1.73, 1 and 1.41, then 2.45, 2, 2.24.
    let count = |plate: f64| (surface.contact(plate).peaks, surface.spots(plate));
    assert_eq!(count(0.0), (0.0, 0));
    assert_eq!(count(-0.1), (1.0, 1));
    assert_eq!(count(-0.3), (3.0, 3));
    assert_eq!(count(-0.6), (3.0, 2));
}

#[test]
fn a_picture_shows_the_pressed_surface() {
    let surface = surface(12, 0.5, 5);
    let highest = surface.peaks()[0];
    let plate = highest.height - 0.9;
    let grid = Grid {
        start: [0.0, 0.0],
        step: [0.5, 0.5],
        size: [241, 241],
    };
    let floor = -3.0;
    let heights = surface.heights(plate, floor, &grid);
    for (i, &height) in heights.iter().enumerate() {
        let at = [(i % 241) as f64 * 0.5, (i / 241) as f64 * 0.5];
        // The slow way: ask every peak.
        let slow = surface.peaks().iter().fold(floor, |high, peak| {
            let away = (at[0] - peak.at[0]).hypot(at[1] - peak.at[1]);
            high.max(peak.height + TIP.height(peak.height - plate, away))
        });
        assert!((height - slow).abs() < 1e-12, "{at:?}: {height} {slow}");
        assert!(height <= plate + 1e-12);
    }
    assert!(heights.iter().any(|h| (h - plate).abs() < 1e-12));
    // Exactly the flat part has pressure, and the middle of the highest peak has the most.
    for (i, &height) in heights.iter().enumerate() {
        let at = [(i % 241) as f64 * 0.5, (i / 241) as f64 * 0.5];
        let pressure = surface.pressure(plate, at);
        assert_eq!(pressure > 0.0, height > plate - 1e-12, "{at:?}");
        assert!(pressure <= TIP.highest_pressure(0.9));
    }
    close(
        surface.pressure(plate, highest.at),
        TIP.highest_pressure(0.9),
        1e-12,
    );
    // A cut is one row of the same picture.
    let cut = Grid {
        start: [0.0, 17.0],
        size: [241, 1],
        ..grid
    };
    assert_eq!(
        surface.heights(plate, floor, &cut),
        heights[34 * 241..35 * 241]
    );
}

#[test]
fn every_load_finds_its_height() {
    for spread in [0.0, 1e-3, 0.8, 50.0] {
        let surface = surface(20, spread, 2);
        let theory = Theory {
            tip: TIP,
            density: 0.01,
            spread,
        };
        for load in [1e-9, 0.02, 3.0, 5000.0, 1e9] {
            // The smallest load presses a tip down by 1e-7, at a height of up to 150. So the last
            // digit of the height already changes the load by 2e-7 of its size.
            close(surface.contact(surface.press(load)).load, load, 1e-6);
            close(theory.contact(theory.press(load)).load, load, 1e-6);
        }
        assert_eq!(surface.press(0.0), surface.peaks()[0].height);
        assert_eq!(surface.contact(surface.press(0.0)), Contact::default());
    }
}

#[test]
fn wrong_input_is_an_error() {
    let peak = Peak {
        at: [0.0; 2],
        height: 0.0,
    };
    assert_eq!(RoughSurface::new(TIP, vec![]), Err(RoughError::Empty));
    let bad = |tip, peak| RoughSurface::new(tip, vec![peak]).is_err();
    assert!(bad(Tip { radius: 0.0, ..TIP }, peak));
    assert!(bad(
        Tip {
            modulus: f64::NAN,
            ..TIP
        },
        peak
    ));
    assert!(bad(
        TIP,
        Peak {
            height: f64::INFINITY,
            ..peak
        }
    ));
    let mut random = Pcg32::new(1);
    assert!(RoughSurface::random(TIP, [0, 5], 1.0, 1.0, &mut random).is_err());
    assert!(RoughSurface::random(TIP, [5, 5], 0.0, 1.0, &mut random).is_err());
    assert!(RoughSurface::random(TIP, [5, 5], 1.0, -1.0, &mut random).is_err());
    let one = RoughSurface::new(TIP, vec![peak]).unwrap();
    assert_eq!(one.under(0.0).unwrap_err(), RoughError::Empty);
    // A negative load is no load.
    assert_eq!(one.press(-SQRT_2), 0.0);
}
