use algorithms::rendering::lettering::{Atlas, CAPITAL, PEN, draw, ink, letter, width};
use std::collections::HashSet;
use std::f64::consts::PI;

#[test]
fn every_sign_of_the_keyboard_has_its_own_drawing() {
    let mut drawings = HashSet::new();
    for sign in '!'..='~' {
        let letter = letter(sign);
        assert!(
            drawings.insert(format!("{letter:?}")),
            "{sign} looks like another one"
        );
        for &[x, y] in letter.strokes.iter().flatten() {
            assert!((-0.5..=letter.width + 0.5).contains(&x), "{sign} at {x}");
            assert!((-2.0..=8.0).contains(&y), "{sign} at {y}");
        }
    }
    // Numbers that change must not move the text behind them.
    assert_eq!(width("1111"), width("8094"));
}

#[test]
fn the_gray_pixels_add_up_to_the_area_of_the_pen() {
    // A line with two round ends, at sizes that do not fit the pixels.
    let exact = CAPITAL * 2.0 * PEN + PI * PEN * PEN;
    for scale in [2.3, 3.7, 9.1] {
        let area = draw("I", scale, PEN).1.iter().sum::<f64>() / (scale * scale);
        assert!(
            (area / exact - 1.0).abs() < 0.02,
            "{area} and {exact} at {scale}"
        );
    }
}

#[test]
fn a_letter_from_the_atlas_is_the_same_as_a_drawn_one() {
    let atlas = Atlas::new(5.0);
    let scale = 16.0;
    for sign in ['g', 'S', '&', '%'] {
        let letter = letter(sign);
        let placed = atlas.place(&sign.to_string()).next().unwrap();
        let ([left, bottom, right, top], from) = (placed.area, placed.picture);
        let (mut wrong, mut all) = (0.0, 0.0);
        for i in 0..200 * 200 {
            let [u, v] = [i % 200, i / 200].map(|place| (f64::from(place) + 0.5) / 200.0);
            let point = [left + (right - left) * u, top + (bottom - top) * v];
            let place = [
                from[0] + (from[2] - from[0]) * u,
                from[3] + (from[1] - from[3]) * v,
            ];
            let wanted = ink(letter.distance(point), PEN, scale);
            wrong += (ink(atlas.distance(place), PEN, scale) - wanted).abs();
            all += wanted;
        }
        assert!(wrong < 0.03 * all, "{sign}: {:.1} %", 100.0 * wrong / all);
    }
}
