use algorithms::fields::reaction_diffusion::{Dish, Settings, even_mixes, growth};
use algorithms::more_statistic::Pcg32;

/// Settings where drops divide like cells.
const CELLS: Settings = Settings {
    feed: 0.0367,
    kill: 0.0649,
    spread_u: 0.21,
    spread_v: 0.105,
};

fn run(dish: &mut Dish, time: usize) {
    (0..2 * time).for_each(|_| dish.step(0.5));
}

fn total(field: impl Iterator<Item = f32>) -> f64 {
    field.map(f64::from).sum()
}

fn close(a: f64, b: f64, limit: f64) {
    assert!((a - b).abs() <= limit, "{a} and {b}");
}

/// Connected places with more than 0.2 of V.
fn drops(dish: &Dish, width: usize) -> usize {
    let v: Vec<f32> = dish.v().collect();
    let height = v.len() / width;
    let mut seen = vec![false; v.len()];
    let mut count = 0;
    for start in 0..v.len() {
        if v[start] <= 0.2 || seen[start] {
            continue;
        }
        count += 1;
        let mut open = vec![start];
        while let Some(i) = open.pop() {
            if v[i] <= 0.2 || std::mem::replace(&mut seen[i], true) {
                continue;
            }
            let (x, y) = (i % width, i / width);
            open.extend([
                y * width + (x + 1) % width,
                y * width + (x + width - 1) % width,
                (y + 1) % height * width + x,
                (y + height - 1) % height * width + x,
            ]);
        }
    }
    count
}

#[test]
fn without_v_nothing_happens() {
    let mut dish = Dish::new(20, 10, CELLS);
    run(&mut dish, 200);
    assert!(dish.u().all(|u| u == 1.0) && dish.v().all(|v| v == 0.0));
}

#[test]
fn an_even_mix_follows_the_plain_equation() {
    let [feed, kill] = [CELLS.feed, CELLS.kill].map(f64::from);
    let speed = |[u, v]: [f64; 2]| {
        let reaction = u * v * v;
        [feed * (1.0 - u) - reaction, reaction - (feed + kill) * v]
    };
    // The classic method of Runge and Kutta with tiny steps is as good as exact here.
    let mut exact = [0.6, 0.3];
    let h = 0.01;
    for _ in 0..4000 {
        let after = |k: [f64; 2], h: f64| [exact[0] + h * k[0], exact[1] + h * k[1]];
        let a = speed(exact);
        let b = speed(after(a, h / 2.0));
        let c = speed(after(b, h / 2.0));
        let d = speed(after(c, h));
        exact = [0, 1].map(|i| exact[i] + h / 6.0 * (a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i]));
    }
    let error = |time: f32| {
        let mut dish = Dish::new(3, 2, CELLS);
        dish.fill([0.6, 0.3]);
        (0..(40.0 / time) as usize).for_each(|_| dish.step(time));
        let [u, v] = dish.at(1, 1).map(f64::from);
        assert_eq!(dish.at(1, 1), dish.at(0, 0));
        (u - exact[0]).hypot(v - exact[1])
    };
    // Half of the step gives half of the error.
    let [long, short] = [error(0.5), error(0.25)];
    assert!(long < 0.01, "{long}");
    close(long / short, 2.0, 0.1);
}

#[test]
fn spreading_alone_keeps_the_total() {
    let closed = Settings {
        feed: 0.0,
        kill: 0.0,
        ..CELLS
    };
    let mut dish = Dish::new(40, 25, closed);
    dish.fill([0.0, 0.0]);
    dish.put(0, 0, [0.0, 1.0]);
    dish.put(30, 24, [0.0, 0.5]);
    run(&mut dish, 500);
    close(total(dish.v()), 1.5, 1e-4);
    // The reaction only turns one into the other.
    dish.fill([1.0, 0.0]);
    dish.drop_v(3.0, 3.0, 6.0);
    let both = |dish: &Dish| total(dish.u()) + total(dish.v());
    let before = [both(&dish), total(dish.v())];
    run(&mut dish, 500);
    close(both(&dish), before[0], 1e-2);
    assert!(total(dish.v()) > 2.0 * before[1]);
}

#[test]
fn the_numbers_stay_finite_for_every_setting() {
    // Wider than the sliders of the page, with the worst start: random amounts from 0 to 1.
    for feed in [0.0, 0.04, 0.1] {
        for kill in [0.0, 0.045, 0.1] {
            for ratio in [1.0, 4.0] {
                let mut dish = Dish::new(
                    24,
                    17,
                    Settings {
                        feed,
                        kill,
                        spread_u: 0.21,
                        spread_v: 0.21 / ratio,
                    },
                );
                let mut random = Pcg32::new(8);
                for i in 0..24 * 17 {
                    dish.put(i % 24, i / 24, [random.unit_f32(), random.unit_f32()]);
                }
                for _ in 0..2000 {
                    dish.step(0.5);
                    let mut all = dish.u().zip(dish.v());
                    assert!(
                        all.all(|(u, v)| (0.0..=1.0).contains(&u) && (0.0..=2.0).contains(&v)),
                        "feed {feed}, kill {kill}, ratio {ratio}"
                    );
                }
                // Without a pattern, the dish must come to rest and not flicker from step to step.
                let before: Vec<f32> = dish.v().collect();
                dish.step(0.5);
                let most = dish
                    .v()
                    .zip(before)
                    .fold(0.0, |m: f32, (a, b)| m.max((a - b).abs()));
                assert!(most < 0.02, "feed {feed}, kill {kill}: {most}");
            }
        }
    }
}

#[test]
#[should_panic(expected = "too long")]
fn a_step_that_spreads_more_than_there_is_is_refused() {
    Dish::new(3, 3, CELLS).step(1.3);
}

#[test]
fn v_stays_positive_up_to_the_highest_kill_rate() {
    // By spreading, feed and kill, a cell loses 0.21 + 0.02 + 0.75 of its V in one step.
    let strong = Settings {
        feed: 0.04,
        kill: 1.5,
        ..CELLS
    };
    let mut dish = Dish::new(9, 9, strong);
    dish.fill([0.0, 0.0]);
    dish.put(4, 4, [0.0, 1.0]);
    dish.step(0.5);
    close(f64::from(dish.at(4, 4)[1]), 0.02, 1e-6);
    assert!(dish.v().all(|v| v >= 0.0));
}

#[test]
#[should_panic(expected = "too long")]
fn a_step_that_removes_more_than_there_is_is_refused() {
    // Only the last column is too strong: 0.21 + 0.02 + 0.8 is more than all.
    let mut map = Dish::new(9, 9, CELLS);
    map.set_map([0.04, 0.04], [0.05, 1.6]);
    map.step(0.5);
}

#[test]
fn a_symmetric_start_stays_symmetric_and_edges_do_not_matter() {
    let size = 48;
    // Here, a drop grows into a labyrinth.
    let maze = Settings {
        feed: 0.029,
        kill: 0.057,
        ..CELLS
    };
    let mut dish = Dish::new(size, size, maze);
    dish.drop_v(23.5, 23.5, 7.0);
    let mut moved = Dish::new(size, size, maze);
    moved.drop_v(0.5, 40.5, 7.0);
    for d in [&mut dish, &mut moved] {
        run(d, 1500);
    }
    assert!(total(dish.v()) > 200.0, "the drop has grown");
    let last = size - 1;
    for y in 0..size {
        for x in 0..size {
            let here = dish.at(x, y);
            assert_eq!(here, dish.at(last - x, y));
            assert_eq!(here, dish.at(x, last - y));
            assert_eq!(here, dish.at(y, x));
            // The other dish has the same start, moved over the edge.
            assert_eq!(here, moved.at((x + 25) % size, (y + 17) % size));
        }
    }
}

#[test]
fn the_parts_of_a_change_add_up_to_the_step() {
    let mut dish = Dish::new(30, 20, CELLS);
    dish.drop_v(1.0, 18.0, 6.0);
    run(&mut dish, 100);
    let mut after = dish.clone();
    after.step(0.5);
    for (x, y) in [(0, 0), (29, 19), (4, 3), (15, 10), (1, 18)] {
        let parts = dish.changes(x, y);
        let speed = [
            parts.spread[0] - parts.reaction + parts.feed - parts.removal[0],
            parts.spread[1] + parts.reaction - parts.removal[1],
        ];
        for (i, speed) in speed.into_iter().enumerate() {
            let change = after.at(x, y)[i] - dish.at(x, y)[i];
            close(f64::from(change), f64::from(0.5 * speed), 1e-6);
        }
    }
}

#[test]
fn even_mixes_stay_and_waves_on_them_grow_as_turing_says() {
    let settings = Settings {
        feed: 0.05,
        kill: 0.0605,
        spread_u: 0.21,
        spread_v: 0.21 / 4.0,
    };
    let mixes = even_mixes(0.05, 0.0605);
    for &[u, v] in &mixes {
        close(0.05 * (1.0 - u), u * v * v, 1e-12);
        close(u * v * v, (0.05 + 0.0605) * v, 1e-12);
    }
    // The mix in the middle tips over by itself, and the other two do not.
    let whole = |mix| growth(settings, mix, f64::INFINITY);
    assert!(whole(mixes[0]) < 0.0 && whole(mixes[1]) > 0.0 && whole(mixes[2]) < 0.0);
    let [u, v] = mixes[2];
    for (wavelength, time) in [(16, 40), (12, 40), (8, 40), (4, 20)] {
        let mut dish = Dish::new(48, 3, settings);
        let wave = |x: usize| (std::f64::consts::TAU * x as f64 / wavelength as f64).cos();
        for i in 0..48 * 3 {
            let bump = 1e-3 * wave(i % 48);
            dish.put(i % 48, i / 48, [(u - bump) as f32, (v + bump) as f32]);
        }
        let height = |dish: &Dish| {
            let row = (0..48).map(|x| f64::from(dish.at(x, 1)[1]) * wave(x));
            row.sum::<f64>() / 24.0
        };
        // The first time units sort out the shape of the wave, and then it only grows or shrinks.
        run(&mut dish, time);
        let before = height(&dish);
        run(&mut dish, 20);
        let measured = (height(&dish) / before).ln() / 20.0;
        close(
            measured,
            growth(settings, mixes[2], wavelength as f64),
            2e-3,
        );
    }
}

#[test]
fn drops_divide_only_if_u_spreads_faster() {
    let size = 64;
    let mut dish = Dish::new(size, size, CELLS);
    dish.drop_v(32.0, 32.0, 5.0);
    // A perfectly round drop could not decide in which direction to divide.
    dish.shake(0.01, &mut Pcg32::new(1));
    let mut counts = vec![drops(&dish, size)];
    for _ in 0..6 {
        run(&mut dish, 1000);
        counts.push(drops(&dish, size));
    }
    assert_eq!(counts[0], 1);
    assert!(counts.is_sorted() && counts[6] >= 8, "{counts:?}");
    // The same drop dies out if both spread at the same speed.
    let mut equal = Dish::new(
        size,
        size,
        Settings {
            spread_v: 0.21,
            ..CELLS
        },
    );
    equal.drop_v(32.0, 32.0, 5.0);
    run(&mut equal, 1000);
    assert_eq!(drops(&equal, size), 0);
    assert!(equal.v().all(|v| v < 1e-3));
}

#[test]
fn a_map_has_its_own_numbers_in_each_row_and_column() {
    let mut map = Dish::new(3, 5, CELLS);
    map.set_map([0.08, 0.04], [0.05, 0.07]);
    map.fill([0.0, 1.0]);
    let loss = |x, y| map.changes(x, y).removal[1];
    close(f64::from(map.changes(0, 0).feed), 0.08, 1e-7);
    close(f64::from(map.changes(2, 4).feed), 0.04, 1e-7);
    close(f64::from(loss(0, 0)), 0.13, 1e-7);
    close(f64::from(loss(1, 2)), 0.12, 1e-7);
    close(f64::from(loss(2, 4)), 0.11, 1e-7);
}
