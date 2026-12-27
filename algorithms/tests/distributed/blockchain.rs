use algorithms::distributed::blockchain::*;
use algorithms::distributed::forks::MiningRace;
use algorithms::distributed::merkle::*;
use algorithms::distributed::sha256::hex;
use algorithms::more_statistic::Pcg32;

/// The first Bitcoin block, from January 2009. Every node has these 80 bytes.
const FIRST: &str = "01000000\
    0000000000000000000000000000000000000000000000000000000000000000\
    3ba3edfd7a7b12b27ac72c3e67768f617fc81bc3888a51323a9fb8aa4b1e5e4a\
    29ab5f49ffff001d1dac2b7c";

fn bytes(text: &str) -> Vec<u8> {
    let digit = |c: u8| char::from(c).to_digit(16).unwrap() as u8;
    let pairs = text.as_bytes().chunks(2);
    pairs.map(|p| digit(p[0]) << 4 | digit(p[1])).collect()
}

fn back_to_front(hash: &Hash) -> String {
    let mut turned = *hash;
    turned.reverse();
    hex(&turned)
}

#[test]
fn the_first_bitcoin_block_has_its_famous_hash() {
    let raw: [u8; 80] = bytes(FIRST).try_into().unwrap();
    let header = BlockHeader::from_bytes(&raw);
    assert_eq!(header.to_bytes(), raw);
    let hash = back_to_front(&header.hash());
    assert_eq!(
        hash,
        "000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f"
    );
    assert_eq!((header.version, header.time), (1, 1_231_006_505));
    let target = Target::from_compact(header.target_bits).unwrap();
    assert!(target.is_met_by(&header.hash()));
    assert_eq!(target.difficulty(), 1.0);
    assert_eq!(target.work(), 0x1_0001_0001);

    // Searching from a little before the known number finds it again.
    let close = BlockHeader {
        nonce: header.nonce - 500,
        ..header
    };
    assert_eq!(mine(&close, 500), None);
    assert_eq!(mine(&close, 501), Some(header.nonce));
    // An easier target also finds the near misses.
    let near = search(&close, &Target::with_zero_bits(4), 500).unwrap();
    assert!(near < header.nonce);
    assert_eq!(Chain::new(header).unwrap().blocks()[0].hash, header.hash());
}

#[test]
fn targets_have_the_known_short_forms() {
    // The example of the Bitcoin documentation.
    let target = Target::from_compact(0x1b04_04cb).unwrap();
    let wanted = format!("{:0>16}{:0<48}", "404cb", "");
    assert_eq!(hex(&target.to_bytes()), wanted);
    assert!((target.difficulty() - 16_307.420_938_523_983).abs() < 1e-9);

    for wrong in [
        0,
        0x1d00_0000,
        0x1d80_ffff,
        0x2301_0000,
        0xff12_3456,
        0x0100_ffff,
    ] {
        assert_eq!(Target::from_compact(wrong), None, "{wrong:x}");
    }
    let mut random = Pcg32::new(1);
    let mut valid = 0;
    while valid < 1000 {
        let bits = random.below(40) << 24 | random.below(1 << 24);
        let Some(target) = Target::from_compact(bits) else {
            continue;
        };
        valid += 1;
        // The same number again, although it may have another short form.
        assert_eq!(Target::from_compact(target.to_compact()), Some(target));
        // The definition of the work, as far as a float can tell.
        let chance = (target.to_bytes().iter())
            .rev()
            .fold(0.0, |sum, &byte| (sum + f64::from(byte)) / 256.0);
        let work = target.work() as f64;
        if work < 1e38 {
            let error = (work + 0.5) * chance - 1.0;
            assert!(error.abs() <= 1e-9 + 0.51 * chance, "{bits:x}: {work}");
        }
    }
    for zeros in 0..=255 {
        let target = Target::with_zero_bits(zeros);
        let work = 1_u128.checked_shl(zeros).unwrap_or(u128::MAX);
        assert_eq!(target.work(), work, "{zeros}");
    }
}

#[test]
fn a_merkle_proof_works_for_its_entry_only() {
    assert_eq!(root(&[]), None);
    let entries: Vec<_> = (0..13_u8).map(|i| double_sha256(&[i])).collect();
    assert_eq!(root(&entries[..1]), Some(entries[0]));
    for count in 1..=entries.len() {
        let list = &entries[..count];
        let top = root(list).unwrap();
        for (i, entry) in list.iter().enumerate() {
            let proof = prove(list, i).unwrap();
            assert_eq!(1 << proof.len(), count.next_power_of_two());
            assert!(verify(&top, entry, i, &proof));
            for (j, other) in list.iter().enumerate() {
                assert_eq!(verify(&top, other, i, &proof), i == j);
            }
            for step in 0..proof.len() {
                let mut wrong = proof.clone();
                wrong[step][7] ^= 1;
                assert!(!verify(&top, entry, i, &wrong));
            }
            assert!(!verify(&top, entry, i + (1 << proof.len()), &proof));
        }
        assert_eq!(prove(list, count), None);
    }
}

#[test]
fn an_odd_row_uses_its_last_hash_twice() {
    let [a, b, c] = [1, 2, 3].map(|i| double_sha256(&[i]));
    let by_hand = parent(&parent(&a, &b), &parent(&c, &c));
    assert_eq!(root(&[a, b, c]), Some(by_hand));
    // This is the trap of CVE-2012-2459: two lists with one root.
    assert_eq!(root(&[a, b, c, c]), Some(by_hand));
    assert!(has_equal_pair(&[a, b, c, c]));
    assert!(!has_equal_pair(&[a, b, c]));

    // Block 100 000 of Bitcoin has four transactions.
    let block = [
        "8c14f0db3df150123e6f3dbbf30f8b955a8249b62ac1d1ff16284aefa3d06d87",
        "fff2525b8931402dd09222c50775608f75787bd2b87e56995a7bdd30f79702c4",
        "6359f0868171b1d194cbee1af2f16ea598ae8fad666d9b012c8ed2b79a236ec4",
        "e9a66845e05d5abc0ad04ec80f774a7e585c6e8db975962d069a522137b80c1d",
    ]
    .map(|text| {
        let mut hash: Hash = bytes(text).try_into().unwrap();
        hash.reverse();
        hash
    });
    assert_eq!(
        back_to_front(&root(&block).unwrap()),
        "f3e94742aca4b5ef85488dc37c06c3282295ffec960994b2c0d5ac2a25a95766"
    );
}

fn block_after(previous: Hash, content: u8, zeros: u32) -> BlockHeader {
    let mut header = BlockHeader {
        version: 1,
        previous,
        merkle_root: [content; 32],
        time: 0,
        target_bits: Target::with_zero_bits(zeros).to_compact(),
        nonce: 0,
    };
    header.nonce = mine(&header, u32::MAX).unwrap();
    header
}

#[test]
fn the_chain_with_the_most_work_wins_and_not_the_longest() {
    let first = block_after([0; 32], 0, 4);
    let mut chain = Chain::new(first).unwrap();
    let mut before = first.hash();
    for content in 1..=3 {
        let header = block_after(before, content, 4);
        before = header.hash();
        chain.add(header).unwrap();
    }
    assert_eq!(chain.valid().collect::<Vec<_>>(), [3, 2, 1, 0]);

    // One hard block is worth 16 times as much as three easy ones together with the first.
    let hard = block_after(first.hash(), 9, 10);
    assert_eq!(chain.add(hard), Ok(4));
    assert_eq!(chain.valid().collect::<Vec<_>>(), [4, 0]);
    assert_eq!(chain.blocks()[4].height, 1);

    // With equal work, the first one stays.
    let twin = block_after(first.hash(), 8, 10);
    chain.add(twin).unwrap();
    assert_eq!(chain.tip(), 4);

    assert_eq!(chain.add(hard), Err(BlockError::Known));
    let lonely = block_after([5; 32], 1, 4);
    assert_eq!(chain.add(lonely), Err(BlockError::UnknownParent));
    let mut changed = block_after(twin.hash(), 1, 10);
    changed.merkle_root[0] ^= 1;
    assert_eq!(chain.add(changed), Err(BlockError::NotEnoughWork));
    changed.target_bits = 0;
    assert_eq!(chain.add(changed), Err(BlockError::WrongTarget));
}

#[test]
fn late_news_causes_forks_that_end() {
    let lost = |delay: f64| {
        let mut race = MiningRace::new(&[0.5, 0.5], 600.0, delay, 5);
        race.run_until(600.0 * 1500.0);
        // Both miners have the same chain, except perhaps for the last few blocks.
        let [mut a, mut b] = [0, 1].map(|miner| race.valid(miner));
        a.reverse();
        b.reverse();
        let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        assert!(same + 5 > a.len().max(b.len()), "{same} of {}", a.len());
        1.0 - a.len() as f64 / race.blocks().len() as f64
    };
    assert_eq!(lost(0.0), 0.0);
    // While a block is on its way, the other half of the miners still works on the old one.
    let small = lost(60.0);
    assert!((small - 0.05).abs() < 0.02, "{small}");
    assert!(lost(600.0) > 0.2);
}
