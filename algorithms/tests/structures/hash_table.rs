use algorithms::more_statistic::Pcg32;
use algorithms::structures::hash_table::{HashTable, Probing, Step};
use algorithms::structures::hashing::mix;
use std::collections::HashMap;

const BOTH: [Probing; 2] = [Probing::Linear, Probing::RobinHood];

/// Every key can be reached from its home without a gap, and with the Robin Hood rule, a key is at
/// most one slot farther away than the one before it.
fn check<V>(table: &HashTable<u64, V>, probing: Probing) {
    let slots = table.slots();
    let away = |slot| table.slot(slot % slots).map(|(_, away)| away);
    let mut keys = 0;
    for slot in 0..slots {
        let Some(here) = away(slot) else { continue };
        keys += 1;
        let before = away(slot + slots - 1);
        assert!(here == 0 || before.is_some());
        if probing == Probing::RobinHood {
            assert!(here <= before.map_or(0, |b| b + 1), "slot {slot}");
        }
    }
    assert_eq!(keys, table.len());
    assert!(8 * keys <= 7 * slots);
}

#[test]
fn it_behaves_like_the_map_of_the_standard_library() {
    // The second hash has only three different values. So nearly every key meets another one.
    let hashes: [fn(&u64) -> u64; 2] = [|key| mix(*key), |key| [0, 7, u64::MAX][*key as usize % 3]];
    for (probing, hash) in BOTH.into_iter().flat_map(|p| hashes.map(|h| (p, h))) {
        let mut random = Pcg32::new(1);
        let mut table = HashTable::with_slots(1, hash, probing);
        let mut map = HashMap::new();
        for step in 0..4000 {
            // Grows for a while, then shrinks, and so on.
            let grow = if step / 500 % 2 == 0 { 7 } else { 3 };
            let key = u64::from(random.below(100));
            if random.below(10) < grow {
                assert_eq!(table.insert(key, step), map.insert(key, step));
            } else {
                assert_eq!(table.remove(&key), map.remove(&key));
            }
            check(&table, probing);
            let probe = u64::from(random.below(100));
            assert_eq!(table.get(&probe), map.get(&probe));
            assert_eq!((table.len(), table.is_empty()), (map.len(), map.is_empty()));
        }
        assert!((0..100).all(|key| table.get(&key) == map.get(&key)));
    }
}

#[test]
fn the_steps_of_an_insertion_lead_to_the_same_table() {
    for probing in BOTH {
        let mut random = Pcg32::new(2);
        let mut table = HashTable::with_slots(64, |key| mix(*key), probing);
        let mut replay = vec![None; 64];
        for key in (0..56).map(|_| random.next_u64()) {
            let mut hand = key;
            table.insert_watched(key, (), &mut |slot: usize, key: &u64, step| {
                assert_eq!(*key, hand);
                match step {
                    Step::Next => assert!(replay[slot].is_some()),
                    Step::Swap => hand = replay[slot].replace(hand).unwrap(),
                    Step::Stay => assert_eq!(replay[slot].replace(hand), None),
                }
            });
        }
        assert!((0..64).all(|slot| table.slot(slot).map(|(key, _)| *key) == replay[slot]));
    }
}

/// Mean and largest distance from home, and the mean number of slots for a key that is not there.
fn measure(probing: Probing) -> (f64, usize, f64) {
    let mut random = Pcg32::new(3);
    let slots = 1 << 14;
    let count = slots * 7 / 8;
    let mut table = HashTable::with_slots(slots, |key| mix(*key), probing);
    while table.len() < count {
        table.insert(random.next_u64(), ());
    }
    assert_eq!(table.slots(), slots);
    let away: Vec<_> = (0..slots).filter_map(|s| Some(table.slot(s)?.1)).collect();
    let missing = (0..4000).map(|_| table.visited(&random.next_u64()).count());
    (
        away.iter().sum::<usize>() as f64 / count as f64,
        away.into_iter().max().unwrap(),
        missing.sum::<usize>() as f64 / 4000.0,
    )
}

#[test]
fn robin_hood_is_fair_but_not_shorter_on_average() {
    let [linear, robin] = BOTH.map(measure);
    // Knuth: a search in a table with load a looks at (1 + 1 / (1 - a)) / 2 slots, which is one
    // more than the distance. Without the key, it is (1 + 1 / (1 - a)²) / 2.
    assert!((linear.0 - 3.5).abs() < 0.3, "{linear:?}");
    assert!((linear.2 - 32.5).abs() < 6.0, "{linear:?}");
    assert_eq!(linear.0, robin.0);
    assert!(robin.1 * 5 < linear.1, "{robin:?} and {linear:?}");
    assert!(robin.2 * 5.0 < linear.2, "{robin:?} and {linear:?}");
}
