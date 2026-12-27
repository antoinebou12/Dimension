use algorithms::more_statistic::random::Pcg32;
use algorithms::networks::qr::{
    EcLevel, Gf256, QrError, decode_qr, encode_qr, format_bits, rs_decode, rs_encode, rs_syndromes,
};

#[test]
fn every_byte_has_an_inverse() {
    let gf = Gf256::new();
    for a in 1..=255 {
        assert_eq!(gf.mul(a, gf.inv(a)), 1, "{a}");
        assert_eq!(gf.div(a, a), 1);
    }
}

#[test]
fn repair_bytes_match_the_published_example() {
    // HELLO WORLD in size 1-M, from the QR code tutorial of Thonky.
    let data = [
        32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17,
    ];
    let repair = [196, 35, 39, 119, 235, 215, 231, 226, 93, 23];
    assert_eq!(rs_encode(&data, 10), repair);
    let all = [&data[..], &repair].concat();
    assert_eq!(rs_syndromes(&all, 10), [0; 10]);
}

#[test]
fn format_bits_match_the_standard() {
    assert_eq!(format_bits(EcLevel::M, 5), 0b100_0000_1100_1110);
    assert_eq!(format_bits(EcLevel::L, 4), 0b110_0110_0010_1111);
}

#[test]
fn any_damage_up_to_half_of_the_repair_bytes_is_undone() {
    let mut random = Pcg32::new(3);
    for ec_len in [2, 7, 10, 16] {
        for trial in 0..200 {
            let mut good: Vec<u8> = (0..20).map(|_| random.below(256) as u8).collect();
            good.extend(rs_encode(&good, ec_len));
            let mut places: Vec<usize> = (0..good.len()).collect();
            random.shuffle(&mut places);
            let wrong = trial % (ec_len / 2 + 1);
            let mut bad = good.clone();
            for &i in &places[..wrong] {
                bad[i] ^= 1 + random.below(255) as u8;
            }
            let fixed = rs_decode(&bad, ec_len, ec_len / 2).expect("few enough errors");
            assert_eq!(fixed.codeword, good);
            assert_eq!(fixed.corrections.len(), wrong);
        }
    }
}

/// Pictures from another program: QRCode for JavaScript by Kazuhiko Arase, 2009.
const REFERENCE: &str = include_str!("qr_reference.txt");

#[test]
fn the_picture_is_the_same_as_from_another_program() {
    let lines: Vec<&str> = REFERENCE.lines().collect();
    for block in lines.split(|line| line.is_empty()) {
        let (title, picture) = block.split_first().expect("a title");
        let mut head = title.splitn(3, ' ');
        let level = if head.next() == Some("L") {
            EcLevel::L
        } else {
            EcLevel::M
        };
        let mask = head.next().and_then(|m| m.parse().ok());
        let text = head.next().expect("a text");
        let code = encode_qr(text.as_bytes(), level, mask).expect("it fits");
        let rows: Vec<String> = code
            .modules
            .chunks(code.size)
            .map(|row| {
                row.iter()
                    .map(|&dark| if dark { '#' } else { '.' })
                    .collect()
            })
            .collect();
        assert_eq!(rows, picture, "{text}, mask {mask:?}");
    }
}

#[test]
fn every_length_can_be_read_back() {
    for (level, most) in [(EcLevel::L, 32), (EcLevel::M, 26)] {
        for bytes in 0..=most {
            let text: Vec<u8> = (0..bytes).map(|i| (37 * i + 200) as u8).collect();
            for mask in (0..8).map(Some).chain([None]) {
                let code = encode_qr(&text, level, mask).expect("it fits");
                let read = decode_qr(&code.modules, code.size).expect("no damage");
                assert_eq!(
                    (read.text, read.level, read.mask),
                    (text.clone(), level, code.mask)
                );
                assert!(read.repaired.is_empty());
            }
        }
        let long = vec![b'a'; most + 1];
        assert_eq!(
            encode_qr(&long, level, None),
            Err(QrError::TooLong {
                bytes: most + 1,
                most
            })
        );
    }
}

#[test]
fn a_reader_repairs_the_text_and_the_format_bits() {
    let mut random = Pcg32::new(11);
    for (text, level) in [
        ("HELLO", EcLevel::L),
        ("HELLO", EcLevel::M),
        ("A longer text than that", EcLevel::L),
        ("A longer text than that", EcLevel::M),
    ] {
        let code = encode_qr(text.as_bytes(), level, None).expect("it fits");
        let owner = code.byte_of_module();
        for _ in 0..100 {
            let mut bytes: Vec<usize> = (0..code.codewords.len()).collect();
            random.shuffle(&mut bytes);
            let mut hit = bytes[..code.repairable].to_vec();
            hit.sort_unstable();
            let mut damaged = code.modules.clone();
            for (square, owner) in damaged.iter_mut().zip(&owner) {
                if owner.is_some_and(|byte| hit.contains(&byte)) {
                    *square ^= true;
                }
            }
            // Three wrong format bits next to the corner mark.
            for x in 0..3 {
                damaged[8 * code.size + x] ^= true;
            }
            let read = decode_qr(&damaged, code.size).expect("still readable");
            assert_eq!(read.text, text.as_bytes());
            let mut repaired = read.repaired;
            repaired.sort_unstable();
            assert_eq!(repaired, hit);
        }
    }
}

#[test]
fn too_much_damage_gives_an_error_and_almost_never_a_wrong_text() {
    let mut random = Pcg32::new(5);
    let code = encode_qr(b"HELLO WORLD", EcLevel::M, None).expect("it fits");
    let mut wrong = 0;
    for _ in 0..2000 {
        let mut damaged = code.modules.clone();
        for (square, byte) in damaged.iter_mut().zip(code.byte_of_module()) {
            if byte.is_some() {
                *square ^= random.below(2) == 1;
            }
        }
        match decode_qr(&damaged, code.size) {
            Err(error) => assert!(matches!(error, QrError::TooDamaged | QrError::Unsupported)),
            Ok(read) => wrong += usize::from(read.text != b"HELLO WORLD"),
        }
    }
    assert!(wrong <= 2, "{wrong} wrong texts");
}

#[test]
fn other_pictures_are_refused() {
    assert_eq!(decode_qr(&[false; 100], 10), Err(QrError::Size(10)));
    assert_eq!(decode_qr(&[false; 5], 21), Err(QrError::Size(21)));
    let chess: Vec<bool> = (0..441).map(|i| i % 2 == 0).collect();
    assert!(decode_qr(&chess, 21).is_err());
}
