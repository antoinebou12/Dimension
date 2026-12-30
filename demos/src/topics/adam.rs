//! Bindings of `algorithms::optimization::adam` for the page about Adam.

use super::newton::landscape;
use algorithms::optimization::adam::Adam;
use algorithms::statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// A walk that is farther away than this has flown off and stops.
const AWAY: f64 = 1e6;

/// Reads a rule: the rate, how much of the average slope and of the average square stays, and whether
/// the size is measured and the start corrected (0 or 1).
fn rule(numbers: &[f64]) -> Result<(f64, Adam), String> {
    let &[rate, keep_slope, keep_square, measure, correct] = numbers else {
        return Err("a rule has five numbers".into());
    };
    let keeps = 0.0..1.0;
    if !(0.0..=1e3).contains(&rate) || !keeps.contains(&keep_slope) || !keeps.contains(&keep_square)
    {
        return Err("the rate must not be negative, and the kept parts must be below 1".into());
    }
    let mut adam = Adam::new(2);
    (adam.keep_slope, adam.keep_square) = (keep_slope, keep_square);
    (adam.measure, adam.correct) = (measure != 0.0, correct != 0.0);
    Ok((rate, adam))
}

/// A walk with a rule of five numbers: rate, kept part of the average slope and of the average square,
/// and 1 if the size is measured and if the start is corrected.
///
/// With `noise`, each slope is the one at a random place in a square around the present one, with sides
/// of twice this length. That is the same as if the whole ground was moved a bit, as with a part of the
/// data. For each stop, it gives the place, the height, and then for both axes: the slope that was
/// seen, the average slope and the average square as they are stored, the average slope and the size
/// that are used, and the step from here.
#[wasm_bindgen(js_name = adamWalk)]
pub fn walk(
    name: &str,
    narrow: f64,
    start: &[f64],
    numbers: &[f64],
    noise: f64,
    seed: u32,
    steps: usize,
) -> Result<Vec<f64>, String> {
    let landscape = landscape(name, narrow)?;
    let (rate, mut adam) = rule(numbers)?;
    let mut place = match *start {
        [x, y] if x.is_finite() && y.is_finite() && noise.is_finite() => [x, y],
        _ => return Err("the start and the noise must be numbers".into()),
    };
    let mut random = Pcg32::new(u64::from(seed));
    let mut stops = Vec::new();
    for _ in 0..=steps.min(5000) {
        let seen = place.map(|v| v + noise * (2.0 * random.unit() - 1.0));
        let slope = landscape.at(seen).slope;
        let mut next = place;
        adam.step(&mut next, &slope, rate);
        let [(m0, v0), (m1, v1)] = [0, 1].map(|i| adam.stored(i));
        let [(a0, s0), (a1, s1)] = [0, 1].map(|i| adam.averages(i));
        stops.extend([place[0], place[1], landscape.at(place).value]);
        stops.extend([slope[0], slope[1], m0, m1, v0, v1, a0, a1, s0, s1]);
        stops.extend([next[0] - place[0], next[1] - place[1]]);
        let far = next[0].hypot(next[1]);
        if far.is_nan() || far > AWAY {
            break;
        }
        place = next;
    }
    Ok(stops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_stay_numbers_with_every_rule_of_the_page() {
        for rate in [0.0, 1e-3, 0.1, 1.0, 1000.0] {
            for keep_slope in [0.0, 0.9] {
                for parts in [[0.0, 0.0], [0.0, 1.0], [1.0, 0.0], [1.0, 1.0]] {
                    let numbers = [rate, keep_slope, 0.999, parts[0], parts[1]];
                    let stops =
                        walk("valley", 100.0, &[-4.0, 1.8], &numbers, 0.3, 1, 2000).unwrap();
                    assert!(stops.len().is_multiple_of(15) && stops.iter().all(|v| v.is_finite()));
                }
            }
        }
        // On the lowest point, there is no slope and no step.
        let rest = walk(
            "valley",
            9.0,
            &[0.0; 2],
            &[0.1, 0.9, 0.9, 1.0, 1.0],
            0.0,
            1,
            3,
        )
        .unwrap();
        assert!(rest.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn wrong_input_is_an_error() {
        let good = [0.1, 0.9, 0.999, 1.0, 1.0];
        assert!(walk("moon", 1.0, &[0.0; 2], &good, 0.0, 1, 5).is_err());
        assert!(walk("valley", 1.0, &[f64::NAN, 0.0], &good, 0.0, 1, 5).is_err());
        assert!(walk("valley", 1.0, &[0.0; 2], &good[..4], 0.0, 1, 5).is_err());
        assert!(
            walk(
                "valley",
                1.0,
                &[0.0; 2],
                &[0.1, 1.0, 0.9, 1.0, 1.0],
                0.0,
                1,
                5
            )
            .is_err()
        );
    }
}
