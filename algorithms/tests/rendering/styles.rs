use algorithms::rendering::styles::{Notes, Style};
use algorithms::rendering::vector::vec3;
use std::collections::HashSet;

const SIZE: [usize; 2] = [240, 60];

/// The average brightness of each of eight parts of a strip, from the dark to the bright end.
fn tones(style: Style) -> Vec<f64> {
    let [width, height] = SIZE;
    let picture = Notes::ramp(width, height, [0.8; 3]).draw(style, false);
    let part = width / 8;
    let mean = |k: usize| {
        let sum: f64 = (0..height)
            .flat_map(|y| (part * k..part * (k + 1)).map(move |x| 3 * (x + width * y)))
            .map(|i| f64::from(picture[i]))
            .sum();
        sum / (part * height) as f64
    };
    (0..8).map(mean).collect()
}

#[test]
fn marks_get_denser_where_it_is_darker() {
    for style in [
        Style::Photo,
        Style::Cartoon(3.0),
        Style::Strokes(7.0),
        Style::Dots(6.0),
        Style::Oil(4.0),
        Style::Pixels(5.0),
    ] {
        let tones = tones(style);
        let falls = tones.windows(2).any(|pair| pair[1] < pair[0] - 6.0);
        assert!(!falls, "{style:?}: {tones:?}");
        assert!(tones[7] > tones[0] + 90.0, "{style:?}: {tones:?}");
    }
}

#[test]
fn a_drawing_has_two_colors_and_a_game_has_few() {
    let [width, height] = [160, 100];
    let notes = Notes::still_life(width, height, [0.4, 0.35], vec3(0.6, 0.8, 0.5));
    let colors = |style| {
        let picture = notes.draw(style, false);
        assert_eq!(picture.len(), 3 * width * height);
        let all: HashSet<_> = picture.chunks(3).map(<[u8]>::to_vec).collect();
        all.len()
    };
    let [photo, cartoon, pixels] =
        [Style::Photo, Style::Cartoon(3.0), Style::Pixels(4.0)].map(colors);
    assert!(cartoon < 40 && pixels <= 125, "{cartoon} {pixels}");
    assert!(photo > 10 * cartoon, "{photo} {cartoon}");
    // Ink only makes things darker, and only at a few places.
    let [plain, inked] = [false, true].map(|ink| notes.draw(Style::Photo, ink));
    let changed = plain.iter().zip(&inked).filter(|(a, b)| a != b).count();
    assert!((200..plain.len() / 5).contains(&changed), "{changed}");
}
