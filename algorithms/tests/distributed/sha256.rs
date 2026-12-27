use algorithms::distributed::sha256::*;
use algorithms::more_statistic::Pcg32;

#[test]
fn fingerprints_match_the_examples_of_the_standard() {
    let examples: [(&[u8], &str); 4] = [
        (
            b"",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        // 448 bits, so the padding needs a second block.
        (
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
        (
            &[b'a'; 1_000_000],
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
        ),
    ];
    for (data, wanted) in examples {
        assert_eq!(hex(&digest(data)), wanted, "{} bytes", data.len());
    }
}

#[test]
fn pieces_of_any_size_give_the_same_fingerprint() {
    let mut random = Pcg32::new(1);
    let data: Vec<u8> = (0..1000).map(|_| random.next_u32() as u8).collect();
    for length in (0..200).chain([1000]) {
        let mut rest = &data[..length];
        let mut hash = Sha256::new();
        while !rest.is_empty() {
            let count = random.below(rest.len().min(150) as u32 + 1) as usize;
            hash.update(&rest[..count]);
            rest = &rest[count..];
        }
        assert_eq!(hash.finalize(), digest(&data[..length]), "{length} bytes");
    }
}

#[test]
fn padding_fills_whole_blocks_and_ends_with_the_length() {
    for length in 0..200_u64 {
        let (bytes, count) = padding(length);
        assert_eq!((length + count as u64) % 64, 0);
        assert!((9..=72).contains(&count));
        assert_eq!(bytes[0], 0x80);
        assert!(bytes[1..count - 8].iter().all(|&byte| byte == 0));
        assert_eq!(bytes[count - 8..count], (8 * length).to_be_bytes());
    }
}

/// The largest whole number whose power is not more than `value`.
fn root(value: u128, power: u32) -> u128 {
    let mut found = 0_u128;
    for bit in (0..64).rev() {
        let next = found | 1 << bit;
        if next.checked_pow(power).is_some_and(|p| p <= value) {
            found = next;
        }
    }
    found
}

#[test]
fn the_constants_come_from_prime_numbers() {
    let is_prime = |n: &u128| (2..*n).all(|d| !n.is_multiple_of(d));
    let primes: Vec<_> = (2..).filter(is_prime).take(64).collect();
    // The root of p · 2^(32·power) is the root of p with 32 more bits.
    for (prime, word) in primes.iter().zip(START) {
        assert_eq!(root(prime << 64, 2) as u32, word);
    }
    for (prime, constant) in primes.iter().zip(ROUND_CONSTANTS) {
        assert_eq!(root(prime << 96, 3) as u32, constant);
    }
}

#[test]
fn one_changed_bit_turns_half_of_the_fingerprint() {
    let data = *b"The quick brown fox jumps over the lazy dog";
    let before = digest(&data);
    let mut turned = 0;
    for bit in 0..8 * data.len() {
        let mut changed = data;
        changed[bit / 8] ^= 1 << (bit % 8);
        let pairs = before.iter().zip(digest(&changed));
        let count: u32 = pairs.map(|(a, b)| (a ^ b).count_ones()).sum();
        assert!((90..=166).contains(&count), "{count} bits");
        turned += count;
    }
    let average = f64::from(turned) / (8 * data.len()) as f64;
    assert!((average - 128.0).abs() < 2.0, "{average}");
}
