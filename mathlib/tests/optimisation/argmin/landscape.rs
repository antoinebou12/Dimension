//! Landscapes for tests and demos.

use mathlib::argmin::Landscape;

#[test]
fn slopes_agree_with_small_steps() {
    let bowl = Landscape::Bowl {
        stretch: 6.0,
        tilt: 0.5,
        bottom: [0.4, -0.2],
    };
    let h = 1e-6;
    for land in [
        bowl,
        Landscape::Banana,
        Landscape::Hills,
        Landscape::FourValleys,
        Landscape::EggBox,
    ] {
        for [x, y] in [[0.3, -0.7], [-1.1, 0.6], [2.0, 1.4]] {
            let (_, slope) = land.at([x, y]);
            let by_steps = [
                (land.height([x + h, y]) - land.height([x - h, y])) / (2.0 * h),
                (land.height([x, y + h]) - land.height([x, y - h])) / (2.0 * h),
            ];
            for i in 0..2 {
                let allowed = 1e-6 * (1.0 + slope[i].abs());
                assert!((slope[i] - by_steps[i]).abs() < allowed, "{land:?}");
            }
        }
    }
}

#[test]
fn known_lowest_places() {
    for (land, place) in [
        (Landscape::Banana, [1.0, 1.0]),
        (Landscape::FourValleys, [3.0, 2.0]),
        (Landscape::EggBox, [1.8, -1.2]),
    ] {
        assert!(land.height(place).abs() < 1e-12, "{land:?}");
    }
}
