//! Work shared between threads gives the same as a plain loop, whatever happens in between.

use mathlib::cpu::threads::{for_each, join, map, sum};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::thread;

/// Costs more for later items, so that every size from "alone" to "all cores" occurs.
fn slow_square(i: usize) -> f64 {
    (0..i % 700).fold(i as f64 * i as f64, |x, _| std::hint::black_box(x))
}

fn sort(numbers: &mut [u32]) {
    if numbers.len() < 2 {
        return;
    }
    let (pivot, rest) = numbers.split_first_mut().unwrap();
    let mut small = 0;
    for i in 0..rest.len() {
        if rest[i] < *pivot {
            rest.swap(i, small);
            small += 1;
        }
    }
    numbers.swap(0, small);
    let (left, right) = numbers.split_at_mut(small);
    join(|| sort(left), || sort(&mut right[1..]));
}

#[test]
fn many_callers_at_once_get_all_results_in_order() {
    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                for count in [0, 1, 2, 33, 1000, 60_000] {
                    let found = map(0..count, slow_square);
                    assert!(found.into_iter().eq((0..count).map(slow_square)), "{count}");

                    let mut row = vec![1_u64; count];
                    for_each(row.chunks_mut(7).enumerate(), |(i, part)| {
                        part.iter_mut().for_each(|x| *x += i as u64);
                    });
                    assert!(row.iter().enumerate().all(|(i, &x)| x == 1 + i as u64 / 7));
                    assert_eq!(sum(count, |r| row[r].iter().sum::<u64>()), row.iter().sum());
                }
            });
        }
    });
}

/// Every call waits for the calls inside of it, thousands of them and far more than there are
/// threads. Any thread that waits for the wrong one stops this test forever.
#[test]
fn joins_inside_of_joins_never_get_stuck() {
    let mut seed = 1_u32;
    let mut numbers: Vec<u32> = (0..20_000)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 8
        })
        .collect();
    let mut expected = numbers.clone();
    expected.sort_unstable();
    sort(&mut numbers);
    assert_eq!(numbers, expected);

    let nested = map(0..64, |i| map(0..500, |j| slow_square(i * j)).len());
    assert_eq!(nested, [500; 64]);
}

#[test]
fn a_panic_reaches_the_caller_and_the_threads_go_on() {
    let message = |work: &dyn Fn()| {
        let panic = catch_unwind(AssertUnwindSafe(work)).unwrap_err();
        *panic.downcast::<String>().unwrap()
    };
    for round in 0..50 {
        let first = message(&|| {
            map(0..5000, |i| {
                assert!(i != 4000, "item {i} {}", slow_square(i))
            });
        });
        assert!(first.starts_with("item 4000"), "{first}");
        let second = message(&|| {
            join(|| slow_square(round), || panic!("round {round}"));
        });
        assert_eq!(second, format!("round {round}"));
        assert_eq!(map(0..3000, |i| i).len(), 3000);
    }
}
