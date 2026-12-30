use algorithms::clustering::samples::{AREA, Sample};
use algorithms::statistic::Pcg32;

#[test]
fn all_samples_stay_in_their_rectangle() {
    use Sample::*;
    let counts = [
        (Groups, 180),
        (Uneven, 200),
        (Moons, 180),
        (None, 200),
        (Many, 480),
        (Tilted, 200),
        (Nested, 180),
        (Crossed, 220),
    ];
    for (sample, count) in counts {
        let points = sample.draw(&mut Pcg32::new(11));
        assert_eq!(points.len(), count, "{sample:?}");
        let inside = |p: &[f64; 2]| (0..2).all(|k| (0.0..AREA[k]).contains(&p[k]));
        assert!(points.iter().all(inside), "{sample:?}");
        assert_eq!(points, sample.draw(&mut Pcg32::new(11)));
        assert_ne!(points, sample.draw(&mut Pcg32::new(12)));
    }
}
