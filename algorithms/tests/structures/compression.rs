use algorithms::statistic::Pcg32;
use algorithms::structures::compression::huffman::{canonical_codes, code_lengths, joins};
use algorithms::structures::compression::lz77::{self, Token, tokens};
use algorithms::structures::compression::{DecodeError, deflate, entropy, huffman, run_length};

type Encode = fn(&[u8]) -> Vec<u8>;
type Decode = fn(&[u8]) -> Result<Vec<u8>, DecodeError>;
const CODERS: [(&str, Encode, Decode); 4] = [
    ("run-length", run_length::encode, run_length::decode),
    ("Huffman", huffman::encode, huffman::decode),
    ("LZ77", lz77::encode, lz77::decode),
    ("DEFLATE", deflate::encode_zlib, |data| {
        deflate::decode_zlib(data, 1 << 20)
    }),
];

/// Texts of many lengths, with few and many different bytes, and with copies near and far.
fn texts() -> Vec<Vec<u8>> {
    let all: Vec<u8> = (0..=255).collect();
    let mut random = Pcg32::new(1);
    let noise: Vec<u8> = (0..1000).map(|_| random.next_u32() as u8).collect();
    let mut texts = vec![
        Vec::new(),
        vec![7],
        vec![0; 100_000],
        b"ab".repeat(400),
        b"aab".to_vec(),
        all.clone(),
        all.repeat(3),
        // The same noise again after 32 768 bytes, which is just near enough for LZ77, and after
        // one byte more.
        [&noise[..], &vec![1; 31_768], &noise].concat(),
        [&noise[..], &vec![1; 31_769], &noise].concat(),
    ];
    for length in (1..30).chain([127, 128, 129, 130, 131, 259, 260, 5000]) {
        for letters in [2, 5, 256] {
            let mut text = Vec::new();
            while text.len() < length {
                let byte = random.below(letters) as u8;
                let times = 1 + random.below(4) as usize;
                text.extend(vec![byte; times]);
            }
            text.truncate(length);
            texts.push(text);
        }
    }
    texts
}

#[test]
fn every_text_comes_back() {
    for text in texts() {
        for (name, encode, decode) in CODERS {
            let small = encode(&text);
            let back = decode(&small);
            let start = &text[..text.len().min(20)];
            assert_eq!(back.as_ref(), Ok(&text), "{name}: {} {start:?}", text.len());
            // Random bytes get longer, but only a little.
            assert!(small.len() <= text.len() * 9 / 8 + 520, "{name}");
        }
        let twice = huffman::encode(&lz77::encode(&text));
        assert_eq!(lz77::decode(&huffman::decode(&twice).unwrap()), Ok(text));
    }
}

#[test]
fn damaged_data_gives_an_error_or_a_wrong_text() {
    let mut random = Pcg32::new(2);
    let text = b"She sells sea shells by the sea shore, and the shells are sea shells.".repeat(3);
    for (name, encode, decode) in CODERS {
        let good = encode(&text);
        let mut errors = 0;
        for i in 0..4000 {
            let mut data = match i % 3 {
                0 => good.clone(),
                1 => good[..random.below(good.len() as u32) as usize].to_vec(),
                _ => (0..random.below(60))
                    .map(|_| random.next_u32() as u8)
                    .collect(),
            };
            for _ in 0..1 + random.below(3) {
                if !data.is_empty() {
                    let place = random.below(data.len() as u32) as usize;
                    data[place] ^= 1 << random.below(8);
                }
            }
            match decode(&data) {
                Ok(wrong) if name == "DEFLATE" => assert_eq!(wrong, text),
                Ok(wrong) => assert!(wrong.len() <= 86 * data.len()),
                Err(_) => errors += 1,
            }
        }
        assert!(errors > 1000, "{name}: {errors}");
    }
    // Four billion bytes in a file of ten.
    let bomb = [255, 255, 255, 255, 1, 0, 1, 1, 1, 0];
    assert_eq!(huffman::decode(&bomb), Err(DecodeError::TooShort));
    // Codes with 1 and 2 bits leave a gap: nothing begins with 11.
    let gap = [1, 0, 0, 0, 1, 0, 1, 1, 2, 0];
    assert_eq!(huffman::decode(&gap), Err(DecodeError::BadCode));
    assert_eq!(lz77::decode(&[1, 0, 0, 0]), Err(DecodeError::BadCopy));
    assert_eq!(lz77::decode(&[2, 65, 0, 0]), Err(DecodeError::TooShort));
    assert_eq!(run_length::decode(&[129]), Err(DecodeError::TooShort));
}

#[test]
fn run_length_matches_the_published_example() {
    // From Apple's Technical Note TN1023, "Understanding PackBits".
    let text = [
        &[0xaa, 0xaa, 0xaa, 0x80, 0, 0x2a][..],
        &[0xaa; 4],
        &[0x80, 0, 0x2a, 0x22],
    ];
    let text = [&text.concat()[..], &[0xaa; 10]].concat();
    let packed = [
        0xfe, 0xaa, 2, 0x80, 0, 0x2a, 0xfd, 0xaa, 3, 0x80, 0, 0x2a, 0x22, 0xf7, 0xaa,
    ];
    assert_eq!(run_length::encode(&text), packed);
    assert_eq!(run_length::decode(&packed), Ok(text));
}

#[test]
fn deflate_takes_the_shortest_kind_of_block() {
    let mut random = Pcg32::new(4);
    let noise: Vec<u8> = (0..40_000).map(|_| random.next_u32() as u8).collect();
    // Plain bytes cost 5 more for each block, a short text takes the fixed codes, and a long one with
    // few different letters is worth its own codes.
    assert!(deflate::encode(&noise).len() <= noise.len() + 3 * 5);
    assert_eq!(deflate::encode(b"sea"), [0x2b, 0x4e, 0x4d, 0x04, 0x00]);
    let genes: Vec<u8> = noise.iter().map(|&i| b"ACGT"[usize::from(i % 4)]).collect();
    assert!(deflate::encode(&genes).len() < genes.len() * 31 / 100);

    let bomb = deflate::encode(&vec![0; 1 << 20]);
    assert!(bomb.len() < 1200);
    assert_eq!(deflate::decode(&bomb, 1000), Err(DecodeError::TooLong));
}

#[test]
fn huffman_matches_the_textbook() {
    // Cormen, Leiserson, Rivest and Stein, Introduction to Algorithms: 224 000 bits for 100 000
    // letters.
    let mut counts = [0; 256];
    for (letter, count) in (b'a'..=b'f').zip([45, 13, 12, 16, 9, 5]) {
        counts[usize::from(letter)] = count;
    }
    let lengths = code_lengths(&counts);
    let letters = usize::from(b'a')..=usize::from(b'f');
    assert_eq!(lengths[letters], [1, 3, 3, 3, 4, 4]);
    let sums: Vec<_> = joins(&counts).iter().map(|join| join.count).collect();
    assert_eq!(sums, [14, 25, 30, 55, 100]);
    assert_eq!(sums.iter().sum::<u64>(), 224);

    // RFC 1951, section 3.2.2: the canonical code for the lengths 3, 3, 3, 3, 3, 2, 4, 4.
    let mut lengths = [0; 256];
    lengths[..8].copy_from_slice(&[3, 3, 3, 3, 3, 2, 4, 4]);
    let codes = canonical_codes(&lengths);
    assert_eq!(
        codes[..8],
        [0b010, 0b011, 0b100, 0b101, 0b110, 0b00, 0b1110, 0b1111]
    );
}

/// Bits for all bytes together: joins the two rarest parts, and looks through all of them each time.
fn best_size(counts: &[u64; 256]) -> u64 {
    let mut parts: Vec<u64> = counts.iter().copied().filter(|&count| count > 0).collect();
    let mut bits = 0;
    while parts.len() > 1 {
        parts.sort_unstable();
        let join = parts[0] + parts[1];
        parts.splice(..2, [join]);
        bits += join;
    }
    bits
}

#[test]
fn huffman_is_the_best_code_and_close_to_the_entropy() {
    let mut random = Pcg32::new(3);
    for _ in 0..200 {
        let mut counts = [0; 256];
        let largest = 1 << random.below(20);
        for _ in 0..2 + random.below(255) {
            counts[random.below(256) as usize] = u64::from(random.below(largest));
        }
        let lengths = code_lengths(&counts);
        let different = counts.iter().filter(|&&count| count > 0).count();
        if different < 2 {
            continue;
        }
        let bits: u64 = (0..256).map(|i| counts[i] * u64::from(lengths[i])).sum();
        assert_eq!(bits, best_size(&counts));
        let average = bits as f64 / counts.iter().sum::<u64>() as f64;
        let limit = entropy(&counts);
        assert!(limit <= average + 1e-9 && average < limit + 1.0);
    }
}

#[test]
fn the_longest_codes_come_from_fibonacci_numbers() {
    // The worst case for texts of up to 2³² bytes.
    let mut counts = [0; 256];
    (counts[0], counts[1]) = (1, 1);
    for i in 2..45 {
        counts[i] = counts[i - 1] + counts[i - 2];
    }
    let total: u64 = counts.iter().sum();
    assert!(total < 1 << 32);
    assert_eq!(code_lengths(&counts).into_iter().max(), Some(44));
}

#[test]
fn copies_point_to_the_same_bytes() {
    let copy = |distance, length| Token::Copy { distance, length };
    assert_eq!(tokens(b"aaaaaaa"), [Token::Literal(b'a'), copy(1, 6)]);
    let text = b"sea shells, sea shells";
    assert_eq!(tokens(text).last(), Some(&copy(12, 10)));

    for text in texts() {
        let mut at = 0;
        for token in tokens(&text) {
            at += match token {
                Token::Literal(byte) => {
                    assert_eq!(byte, text[at]);
                    1
                }
                Token::Copy { distance, length } => {
                    assert!((1..=lz77::WINDOW).contains(&distance) && (4..=259).contains(&length));
                    assert_eq!(
                        text[at..at + length],
                        text[at - distance..at - distance + length]
                    );
                    length
                }
            };
        }
        assert_eq!(at, text.len());
    }
}
