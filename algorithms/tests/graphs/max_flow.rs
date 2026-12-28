use algorithms::graphs::max_flow::{Hint, Net, cut_out};
use algorithms::more_statistic::random::Pcg32;

struct Pipe {
    from: usize,
    to: usize,
    width: f64,
}

fn random_net(random: &mut Pcg32, places: usize, count: usize) -> (Net, Vec<Pipe>) {
    let mut net = Net::new(places);
    let pipes: Vec<_> = (0..count)
        .map(|_| Pipe {
            from: random.below(places as u32) as usize,
            to: random.below(places as u32) as usize,
            width: f64::from(random.below(10)),
        })
        .collect();
    for (i, pipe) in pipes.iter().enumerate() {
        assert_eq!(net.pipe(pipe.from, pipe.to, pipe.width), i);
    }
    (net, pipes)
}

/// The smallest cut, by trying every way to split the places.
fn slow_cut(places: usize, pipes: &[Pipe]) -> f64 {
    let sides = (0..1u32 << places).filter(|side| side & 1 == 1 && side >> (places - 1) & 1 == 0);
    sides
        .map(|side| {
            let cut = pipes
                .iter()
                .filter(|p| side >> p.from & 1 == 1 && side >> p.to & 1 == 0);
            cut.map(|p| p.width).sum()
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn as_much_flows_as_fits_through_the_smallest_cut() {
    let mut random = Pcg32::new(6);
    let mut most = 0.0f64;
    for _ in 0..300 {
        let (net, pipes) = random_net(&mut random, 8, 20);
        let flow = net.flow(0, 7);
        assert_eq!(flow.total, slow_cut(8, &pipes));
        most = most.max(flow.total);
        // Nothing gets lost on the way, and no pipe has more than fits.
        let mut left = [0.0; 8];
        for (pipe, &amount) in pipes.iter().zip(&flow.amounts) {
            assert!((0.0..=pipe.width).contains(&amount));
            left[pipe.from] -= amount;
            left[pipe.to] += amount;
        }
        assert_eq!((left[0], left[7]), (-flow.total, flow.total));
        assert!(left[1..7].iter().all(|&sum| sum == 0.0));
        // The cut that it returns is a smallest one.
        let side = &flow.near_source;
        assert!(side[0] && !side[7]);
        let cut = pipes.iter().filter(|p| side[p.from] && !side[p.to]);
        assert_eq!(cut.map(|p| p.width).sum::<f64>(), flow.total);
        let pushed: f64 = flow.pushes.iter().map(|push| push.amount).sum();
        assert_eq!(pushed, flow.total);
    }
    assert!(most > 10.0);
}

#[test]
fn a_bright_disc_comes_out_of_a_noisy_picture() {
    let mut random = Pcg32::new(12);
    let inside = |i: usize| {
        let (x, y) = ((i % 40) as f64 - 22.0, (i / 40) as f64 - 14.0);
        x.hypot(y) < 9.0
    };
    let picture: Vec<f64> = (0..1200)
        .map(|i| if inside(i) { 0.65 } else { 0.35 } + 0.6 * (random.unit() - 0.5))
        .collect();
    let mut hints = vec![Hint::Unknown; 1200];
    for x in 0..5 {
        hints[14 * 40 + 20 + x] = Hint::Object;
        hints[2 * 40 + 2 + x] = Hint::Background;
    }
    let wrong = |smooth: f64| {
        let object = cut_out(&picture, 40, &hints, smooth);
        (0..1200).filter(|&i| object[i] != inside(i)).count()
    };
    println!(
        "{} pixels are wrong alone, and {} together",
        wrong(0.0),
        wrong(2.0)
    );
    assert!(wrong(0.0) > 100);
    assert!(wrong(2.0) < 25);
}

#[test]
fn without_hints_nothing_is_cut_out() {
    let object = cut_out(&[0.1, 0.9], 2, &[Hint::Unknown; 2], 1.0);
    assert_eq!(object, [false, false]);
}

#[test]
fn a_striped_tower_comes_out_of_a_sky_with_the_same_mean_brightness() {
    let (width, height) = (30, 30);
    let inside = |i: usize| (10..18).contains(&(i % width)) && i / width >= 5;
    let picture: Vec<f64> = (0..width * height)
        .map(|i| match (inside(i), i / width / 4 % 2) {
            (false, _) => 0.5,
            (true, 0) => 0.1,
            (true, _) => 0.9,
        })
        .collect();
    let hints: Vec<_> = (0..width * height)
        .map(|i| match (i % width, i / width) {
            (14, 7..28) => Hint::Object,
            (3 | 25, _) => Hint::Background,
            _ => Hint::Unknown,
        })
        .collect();
    let object = cut_out(&picture, width, &hints, 1.0);
    assert!((0..width * height).all(|i| object[i] == inside(i)));
}
