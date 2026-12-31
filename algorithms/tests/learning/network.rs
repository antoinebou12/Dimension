use algorithms::learning::network::{Network, Trace};
use algorithms::statistic::Pcg32;

#[test]
fn the_gradient_agrees_with_small_differences() {
    let mut random = Pcg32::new(2);
    for sizes in [&[3, 1][..], &[4, 6, 2], &[2, 5, 4, 3]] {
        let network = Network::new(sizes, 1.0, &mut random);
        let input: Vec<f32> = (0..sizes[0]).map(|_| random.unit_f32() - 0.5).collect();
        let slope: Vec<f32> = (0..sizes[sizes.len() - 1])
            .map(|k| k as f32 - 0.7)
            .collect();
        let mut trace = Trace::default();
        let mut result = |network: &Network| -> f32 {
            let outputs = network.run(&input, &mut trace);
            outputs.iter().zip(&slope).map(|(o, s)| o * s).sum()
        };
        let mut gradient = vec![0.0; network.weights.len()];
        let mut own = Trace::default();
        network.run(&input, &mut own);
        network.back(&mut own, &slope, &mut gradient);
        for (i, slope) in gradient.iter().enumerate() {
            let mut other = network.clone();
            other.weights[i] += 0.01;
            let more = result(&other);
            other.weights[i] -= 0.02;
            let less = result(&other);
            let measured = (more - less) / 0.02;
            assert!((slope - measured).abs() < 1e-3, "{slope} {measured}");
        }
    }
}

#[test]
fn a_small_network_learns_exclusive_or() {
    // The smallest task that one layer alone cannot do.
    let mut network = Network::new(&[2, 4, 1], 1.0, &mut Pcg32::new(4));
    let mut trace = Trace::default();
    let table = [
        ([-1.0, -1.0], -1.0),
        ([-1.0, 1.0], 1.0),
        ([1.0, -1.0], 1.0),
        ([1.0, 1.0], -1.0),
    ];
    for _ in 0..2000 {
        let mut gradient = vec![0.0; network.weights.len()];
        for (input, wanted) in table {
            let error = network.run(&input, &mut trace)[0] - wanted;
            network.back(&mut trace, &[error], &mut gradient);
        }
        for (weight, slope) in network.weights.iter_mut().zip(&gradient) {
            *weight -= 0.1 * slope;
        }
    }
    for (input, wanted) in table {
        assert!((network.run(&input, &mut trace)[0] - wanted).abs() < 0.05);
    }
}

#[test]
fn many_inputs_at_once_give_the_same_as_one_by_one() {
    let mut random = Pcg32::new(6);
    let network = Network::new(&[3, 20, 20, 2], 1.0, &mut random);
    let input: [[f32; 8]; 3] = [[0; 8]; 3].map(|row| row.map(|_| 12.0 * random.unit_f32() - 6.0));
    let mut values = Vec::new();
    let many = network.run_many(&input, &mut values);
    let mut trace = Trace::default();
    for k in 0..8 {
        let one = network.run(&input.map(|row| row[k]), &mut trace);
        for (a, b) in one.iter().zip(many) {
            assert!((a - b[k]).abs() < 1e-3, "{a} {}", b[k]);
        }
    }
}
