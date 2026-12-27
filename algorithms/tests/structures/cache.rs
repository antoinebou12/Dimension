use algorithms::more_statistic::Pcg32;
use algorithms::structures::cache::*;

/// Each set as a list of lines, with the last used one at the end.
struct Simple {
    sets: Vec<Vec<usize>>,
    ways: usize,
    line: usize,
}

impl Simple {
    fn read(&mut self, address: usize) -> bool {
        let line = address / self.line;
        let count = self.sets.len();
        let set = &mut self.sets[line % count];
        let found = set.iter().position(|&l| l == line);
        if let Some(i) = found {
            set.remove(i);
        } else if set.len() == self.ways {
            set.remove(0);
        }
        set.push(line);
        found.is_some()
    }
}

#[test]
fn it_hits_and_misses_like_a_simple_version() {
    let mut random = Pcg32::new(1);
    for (sets, ways, line) in [(1, 1, 64), (1, 8, 64), (8, 1, 64), (4, 2, 32), (3, 5, 10)] {
        let mut cache = Cache::new(sets, ways, line);
        let mut simple = Simple {
            sets: vec![Vec::new(); sets],
            ways,
            line,
        };
        let mut misses = 0;
        for i in 0..5000 {
            if i == 100 {
                cache.reset_counts();
                misses = 0;
            }
            let address = random.below(3000) as usize;
            let access = cache.read(address);
            assert_eq!(access.hit, simple.read(address));
            assert_eq!(cache.lines()[access.place], Some(address / line));
            assert_eq!(access.place / ways, address / line % sets);
            misses += u64::from(!access.hit);
        }
        assert_eq!(cache.misses(), misses);
        assert!((cache.miss_rate() - misses as f64 / 4900.0).abs() < 1e-12);
    }
}

/// Runs a loop twice in a cache with 8 ways, and returns the share of misses in the second round.
fn misses(kilobytes: usize, run: impl Fn(&mut dyn FnMut(usize))) -> f64 {
    let mut cache = Cache::new(2 * kilobytes, 8, 64);
    for _ in 0..2 {
        cache.reset_counts();
        run(&mut |number| {
            cache.read(8 * number);
        });
    }
    cache.miss_rate()
}

#[test]
fn the_order_of_a_loop_decides_about_the_misses() {
    // 32 × 32 numbers need 8 KB and stay in the cache.
    assert_eq!(misses(32, |mut touch| rows(32, &mut touch)), 0.0);
    assert_eq!(misses(32, |mut touch| columns(32, &mut touch)), 0.0);
    // 128 × 128 numbers do not.
    assert_eq!(misses(32, |mut touch| rows(128, &mut touch)), 1.0 / 8.0);
    assert_eq!(misses(32, |mut touch| columns(128, &mut touch)), 1.0);
    // One number per line, or eight.
    let n = 1 << 13;
    assert_eq!(misses(32, |mut touch| every(1, n, &mut touch)), 1.0 / 8.0);
    assert_eq!(misses(32, |mut touch| every(8, n, &mut touch)), 1.0);

    let n = 150;
    let columns = misses(4, |mut touch| multiply_by_columns(n, 8, &mut touch));
    let rows = misses(4, |mut touch| multiply_by_rows(n, 8, &mut touch));
    let blocks = misses(4, |mut touch| multiply_in_blocks(n, 8, 16, &mut touch));
    assert!(columns > 0.5 && rows < 0.07 && blocks < rows / 2.0);
}

#[test]
fn all_products_touch_the_same_numbers() {
    let (n, count) = (12, 5);
    let sorted = |run: fn(usize, usize, &mut Vec<usize>)| {
        let mut touched = Vec::new();
        run(n, count, &mut touched);
        touched.sort_unstable();
        touched
    };
    // Which numbers of A, B and C are used, without counting how often.
    let mut columns = sorted(|n, count, out| multiply_by_columns(n, count, &mut |i| out.push(i)));
    let mut rows = sorted(|n, count, out| multiply_by_rows(n, count, &mut |i| out.push(i)));
    let blocks = sorted(|n, count, out| multiply_in_blocks(n, count, 12, &mut |i| out.push(i)));
    assert_eq!(rows, blocks);
    columns.dedup();
    rows.dedup();
    assert_eq!(columns, rows);
    assert_eq!(columns.len(), count * n + n * n + count * n);
}

#[test]
fn a_random_list_is_one_circle() {
    for n in [1, 2, 3, 100] {
        let next = random_list(n, &mut Pcg32::new(n.into()));
        let mut seen = Vec::new();
        follow(&next, n as usize, &mut |number| seen.push(number / 2));
        assert_eq!(next[seen[seen.len() - 1]], 0);
        seen.sort_unstable();
        assert!(seen.into_iter().eq(0..n as usize));
    }
}
