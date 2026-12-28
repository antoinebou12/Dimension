use algorithms::more_statistic::Pcg32;
use algorithms::structures::bloom_filter::BloomFilter;
use algorithms::structures::hashing::{avalanche, fnv1a, mix};

#[test]
fn hashes_match_published_values() {
    // From the C code of the authors of FNV.
    assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    // The first numbers of the generator SplitMix64 with the seed 0.
    let step = 0x9e37_79b9_7f4a_7c15_u64;
    let numbers = [0, 1, 2].map(|i| mix(step.wrapping_mul(i)));
    let expected = [
        0xe220_a839_7b1d_cdaf,
        0x6e78_9e6a_a1b9_65f4,
        0x06c4_5d18_8009_454f,
    ];
    assert_eq!(numbers, expected);
}

#[test]
fn a_good_hash_changes_half_of_the_bits() {
    let mut random = Pcg32::new(1);
    let good = avalanche(mix, 4000, &mut random);
    assert_eq!(good.len(), 64 * 64);
    assert!(good.iter().all(|share| (share - 0.5).abs() < 0.05));
    // A multiplication never brings a change to lower bits.
    let bad = avalanche(|x| x.wrapping_mul(0x9e37_79b9_7f4a_7c15), 100, &mut random);
    for (i, &share) in bad.iter().enumerate() {
        let (input, output) = (i / 64, i % 64);
        assert!(output >= input || share == 0.0);
    }
}

#[test]
fn a_bloom_filter_never_forgets_and_has_the_expected_false_alarms() {
    for (items, rate) in [(100, 0.2), (2000, 0.05), (2000, 0.01)] {
        let mut filter = BloomFilter::for_items(items, rate);
        let word = |i: usize| format!("word {i}").into_bytes();
        for i in 0..items {
            filter.insert(&word(i));
        }
        assert!((0..items).all(|i| filter.contains(&word(i))));
        let formula = filter.false_alarms(items);
        assert!((formula / rate - 1.0).abs() < 0.1, "{formula}");
        let others = 20_000;
        let alarms = (items..items + others).filter(|&i| filter.contains(&word(i)));
        let measured = alarms.count() as f64 / others as f64;
        assert!((measured / rate - 1.0).abs() < 0.3, "{measured} for {rate}");
    }
}
