//! The wear really comes from the micro contacts. Millimeters and N/mm².

use algorithms::mechanics::micro_wear::MicroWear;
use algorithms::mechanics::rough_contact::{Grid, RoughSurface, Tip};
use algorithms::mechanics::wear::{Material, WearError, archard};
use algorithms::statistic::Pcg32;

const STEEL: Material = Material {
    hardness: 2000.0,
    coefficient: 1e-3,
    sticks: 0.0,
};
const PAINT: Material = Material {
    hardness: 500.0,
    coefficient: 4e-3,
    sticks: 0.0,
};
/// Edge of a cell: 2 µm.
const CELL: f64 = 0.002;

/// A piece of steel with `peaks` × `peaks` peaks, 20 µm apart, whose heights spread by 0.5 µm.
fn steel(peaks: usize, seed: u64) -> MicroWear {
    let tip = Tip {
        radius: 0.03,
        modulus: 1.0,
    };
    let surface = RoughSurface::random(tip, [peaks; 2], 0.02, 5e-4, &mut Pcg32::new(seed));
    let grid = Grid {
        start: [0.5 * CELL; 2],
        step: [CELL; 2],
        size: [10 * peaks; 2],
    };
    MicroWear::from_peaks(&surface.unwrap(), -4e-3, &grid, STEEL).unwrap()
}

fn close(a: f64, b: f64, relative: f64) {
    assert!(
        (a - b).abs() <= relative * b.abs().max(1e-300),
        "{a} is not {b}"
    );
}

#[test]
fn all_micro_contacts_together_lose_what_archard_says_for_the_whole() {
    for load in [0.5, 2.0, 8.0, 32.0] {
        let mut body = steel(20, 1);
        body.set_load(load).unwrap();
        for way in [0.01, 0.2, 1.0, 0.3] {
            body.rub(way);
        }
        let [paint, lost] = body.volumes();
        close(lost, archard(1e-3, load, 1.51, 2000.0), 1e-9);
        assert_eq!(paint, 0.0);
        close(body.contact().load, load, 1e-9);
    }
}

#[test]
fn only_what_the_plate_reached_has_lost_something() {
    let mut body = steel(20, 2);
    body.set_load(4.0).unwrap();
    for _ in 0..50 {
        body.rub(0.05);
    }
    // The plate knows nothing of single cells, so this compares two independent things.
    let reached = |fresh: f64| fresh > body.lowest();
    let cells = || body.fresh().iter().zip(body.worn());
    assert!(cells().all(|(fresh, worn)| (*worn > 0.0) == reached(*fresh)));
    let valleys: Vec<f64> = cells().filter(|c| !reached(*c.0)).map(|c| *c.1).collect();
    assert!(valleys.iter().all(|worn| *worn == 0.0));
    let share = valleys.len() as f64 / body.worn().len() as f64;
    assert!((0.5..0.99).contains(&share), "{share}");
    // The peaks are flat now, and as high as the plate.
    let give = STEEL.hardness / body.skin().stiffness;
    for ((height, worn), pressure) in body.heights().zip(body.worn()).zip(body.pressure()) {
        assert!(*worn == 0.0 || *pressure > 0.0);
        assert!(height <= body.plate() + give);
    }
}

#[test]
fn the_real_area_is_load_over_hardness_for_any_visible_size() {
    let [small, large] = [steel(20, 3), steel(40, 4)];
    close(large.visible_area() / small.visible_area(), 4.0, 1e-9);
    for load in [2.0, 8.0, 32.0] {
        let real = [&small, &large].map(|body| {
            let mut body = body.clone();
            body.set_load(load).unwrap();
            body.contact().area
        });
        for area in real {
            // The rim of each spot has not yielded yet, so the area is a little larger.
            let ratio = area / (load / STEEL.hardness);
            assert!((1.0..1.25).contains(&ratio), "{load} N: {ratio}");
        }
        close(real[0], real[1], 0.1);
    }
}

#[test]
fn the_area_grows_while_the_body_runs_in() {
    let mut body = steel(20, 5);
    body.set_load(4.0).unwrap();
    let (mut area, mut volume) = (body.contact().area, 0.0);
    let first = area;
    for _ in 0..10 {
        body.rub(1.0);
        let [_, lost] = body.volumes();
        // Always the same volume for the same way, on more and more area.
        close(lost - volume, archard(1e-3, 4.0, 1.0, 2000.0), 1e-9);
        assert!(body.contact().area > area);
        (area, volume) = (body.contact().area, lost);
    }
    assert!(area > 20.0 * first, "{area} {first}");
    // One long way ends at the same place as many short ones.
    let mut again = steel(20, 5);
    again.set_load(4.0).unwrap();
    again.rub(10.0);
    close(again.contact().area, area, 0.02);
}

#[test]
fn paint_goes_on_the_peaks_and_stays_in_the_valleys() {
    let mut body = steel(20, 6);
    body.set_load(4.0).unwrap();
    body.paint(5e-4, PAINT).unwrap();
    for _ in 0..40 {
        body.rub(0.05);
    }
    let [paint, metal] = body.volumes();
    assert!(paint > 0.0 && metal > 0.0);
    // Both materials together need exactly the work that was done.
    close(body.work_for([paint, metal]), 4.0 * 40.0 * 0.05, 1e-9);
    let mean = |bare: bool| {
        let cells = body.fresh().iter().zip(body.paint_left());
        let own: Vec<f64> = cells
            .filter(|(_, left)| (*left == 0.0) == bare)
            .map(|(height, _)| *height)
            .collect();
        own.iter().sum::<f64>() / own.len() as f64
    };
    assert!(mean(true) > mean(false) + 5e-4);
    let untouched = body.paint_left().filter(|left| *left == 5e-4).count();
    assert!(untouched > body.worn().len() / 4);
}

#[test]
fn impossible_input_is_an_error() {
    let new = |heights: &[f64], width, cell| MicroWear::new(heights, width, cell, STEEL);
    assert_eq!(new(&[], 1, 1.0).unwrap_err(), WearError::Size);
    assert_eq!(new(&[0.0; 5], 2, 1.0).unwrap_err(), WearError::Size);
    assert!(new(&[0.0, f64::NAN], 2, 1.0).is_err());
    assert!(new(&[0.0; 4], 2, 0.0).is_err());
    let mut body = new(&[0.0; 4], 2, 0.1).unwrap();
    // 4 cells of 0.01 mm² carry at most 80 N.
    for load in [0.0, -1.0, f64::NAN, 81.0] {
        assert!(body.set_load(load).is_err(), "{load}");
    }
    body.set_load(60.0).unwrap();
    assert!(body.paint(0.1, PAINT).is_err());
    assert_eq!(body.skin().thickness, 0.0);
}
