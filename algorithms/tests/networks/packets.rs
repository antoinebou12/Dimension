use algorithms::more_statistic::Pcg32;
use algorithms::networks::fields::{Layer, fields};
use algorithms::networks::packets::*;

/// Random bytes, or a packet that may be cut or damaged.
fn random_bytes(random: &mut Pcg32, length: u32) -> Vec<u8> {
    let count = random.below(length);
    (0..count).map(|_| random.next_u32() as u8).collect()
}

fn some<const N: usize>(random: &mut Pcg32) -> [u8; N] {
    std::array::from_fn(|_| random.next_u32() as u8)
}

/// A valid packet with random fields.
fn random_packet<'a>(random: &mut Pcg32, payload: &'a [u8]) -> Packet<'a> {
    let mut half = || random.next_u32() as u16;
    let (transport, protocol) = match half() % 4 {
        0 => {
            let udp = UdpHeader {
                source_port: half(),
                destination_port: half(),
            };
            (Transport::Udp(udp), PROTOCOL_UDP)
        }
        1 => {
            let tcp = TcpHeader {
                source_port: half(),
                destination_port: half(),
                sequence: u32::from(half()) << 16 | 5,
                acknowledgment: u32::from(half()) << 9,
                flags: half() as u8,
                window: half(),
            };
            (Transport::Tcp(tcp), PROTOCOL_TCP)
        }
        2 => {
            let echo = EchoHeader {
                reply: half() % 2 == 0,
                identifier: half(),
                sequence: half(),
            };
            (Transport::Echo(echo), PROTOCOL_ICMP)
        }
        _ => (Transport::Other, 200),
    };
    Packet {
        ethernet: EthernetHeader {
            destination: some(random),
            source: some(random),
            kind: ETHERNET_IPV4,
        },
        ipv4: Ipv4Header {
            service: random.next_u32() as u8,
            identification: random.next_u32() as u16,
            dont_fragment: random.below(2) == 0,
            more_fragments: false,
            fragment_offset: 0,
            time_to_live: random.next_u32() as u8,
            protocol,
            source: some(random),
            destination: some(random),
        },
        transport,
        payload,
    }
}

#[test]
fn checksums_match_published_examples() {
    // RFC 1071, section 3. The sum without the last step is ddf2.
    let bytes = [0x00, 0x01, 0xf2, 0x03, 0xf4, 0xf5, 0xf6, 0xf7];
    assert_eq!(checksum(&bytes), !0xddf2);
    // The header that most explanations of the IPv4 checksum use, with the result b861.
    let header = [
        0x45, 0x00, 0x00, 0x73, 0x00, 0x00, 0x40, 0x00, 0x40, 0x11, 0xb8, 0x61, 0xc0, 0xa8, 0x00,
        0x01, 0xc0, 0xa8, 0x00, 0xc7,
    ];
    assert_eq!(checksum(&header), 0);
    let whole = [&header[..], &[7; 95]].concat();
    let (ip, inside) = Ipv4Header::parse(&whole).unwrap();
    assert_eq!((ip.time_to_live, ip.protocol, inside.len()), (64, 17, 95));
    assert_eq!(ip.to_bytes(95).unwrap(), header);
    // The check value of every list of CRC algorithms.
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
}

#[test]
fn the_fast_checksum_is_the_simple_one() {
    let mut random = Pcg32::new(1);
    for _ in 0..200 {
        let mut bytes = random_bytes(&mut random, 100);
        let sum = checksum(&bytes);
        if bytes.len() % 2 == 1 {
            bytes.push(0);
        }
        let words = bytes.chunks(2).map(|w| u16::from_be_bytes([w[0], w[1]]));
        assert_eq!(sum, !words.fold(0, add_around));
    }
    // All carries of a very long packet fit.
    assert_eq!(checksum(&vec![0xff; 1 << 20]), 0);
}

#[test]
fn packets_come_back_as_they_were() {
    let mut random = Pcg32::new(2);
    for _ in 0..500 {
        let payload = random_bytes(&mut random, 80);
        let packet = random_packet(&mut random, &payload);
        let mut bytes = packet.to_bytes().unwrap();
        assert!(bytes.len() >= 60);
        assert_eq!(Packet::parse(&bytes), Ok(packet));
        add_frame_check(&mut bytes);
        assert_eq!(strip_frame_check(&bytes).unwrap().len(), bytes.len() - 4);
    }
}

#[test]
fn every_changed_bit_is_noticed_by_the_right_checksum() {
    let mut random = Pcg32::new(3);
    let payload = b"No bit of this text can change without a trace.";
    let mut packet = random_packet(&mut random, payload);
    packet.ipv4.protocol = PROTOCOL_UDP;
    packet.transport = Transport::Udp(UdpHeader {
        source_port: 49152,
        destination_port: 7,
    });
    let mut bytes = packet.to_bytes().unwrap();
    add_frame_check(&mut bytes);
    for bit in 0..8 * bytes.len() {
        let mut changed = bytes.clone();
        changed[bit / 8] ^= 0x80 >> (bit % 8);
        assert!(strip_frame_check(&changed).is_err());
        let byte = bit / 8;
        let ip_sum = checksum(&changed[14..34]) != 0;
        assert_eq!(ip_sum, (14..34).contains(&byte), "bit {bit}");
        let (source, destination) = (&changed[26..30], &changed[30..34]);
        let udp_sum = transport_checksum(
            source.try_into().unwrap(),
            destination.try_into().unwrap(),
            changed[23],
            &changed[34..bytes.len() - 4],
        );
        // The addresses and the protocol are part of the pseudo header.
        let covered = byte == 23 || (26..bytes.len() - 4).contains(&byte);
        assert_eq!(udp_sum != 0, covered, "bit {bit}");
    }
}

#[test]
fn a_sum_misses_words_that_change_places() {
    let bytes = *b"one two three four";
    let mut swapped = bytes;
    swapped.swap(0, 4);
    swapped.swap(1, 5);
    assert_ne!(bytes, swapped);
    assert_eq!(checksum(&bytes), checksum(&swapped));
    assert_ne!(crc32(&bytes), crc32(&swapped));
}

#[test]
fn nothing_panics_on_wrong_bytes() {
    let mut random = Pcg32::new(4);
    for _ in 0..3000 {
        let payload = random_bytes(&mut random, 60);
        let mut packet = random_packet(&mut random, &payload);
        packet.ipv4.more_fragments = random.below(8) == 0;
        let mut bytes = packet.to_bytes().unwrap();
        // Change a few bytes, repair the checksum so that the parser goes on, and cut the end off.
        for _ in 0..random.below(4) {
            let at = random.below(bytes.len() as u32) as usize;
            bytes[at] = random.next_u32() as u8;
        }
        bytes[24..26].fill(0);
        let header = 4 * usize::from(bytes[14] & 15);
        let sum = checksum(&bytes[14..(14 + header).min(bytes.len())]);
        bytes[24..26].copy_from_slice(&sum.to_be_bytes());
        let end = random.below(2 * bytes.len() as u32) as usize;
        bytes.truncate(end);
        for input in [bytes, random_bytes(&mut random, 100)] {
            let _ = Packet::parse(&input);
            let _ = strip_frame_check(&input);
            let mut at = 0;
            for field in fields(&input) {
                assert_eq!(field.start, at);
                assert!(field.bits > 0);
                at += field.bits;
            }
            assert_eq!(at, 8 * input.len());
        }
    }
}

#[test]
fn errors_say_what_is_wrong() {
    let mut random = Pcg32::new(5);
    let packet = random_packet(&mut random, b"text");
    let bytes = packet.to_bytes().unwrap();
    let short = |needed, got| Err(PacketError::TooShort { needed, got });
    assert_eq!(Packet::parse(&[]), short(14, 0));
    assert_eq!(Packet::parse(&bytes[..20]), short(20, 6));
    let mut six = bytes.clone();
    six[14] = 0x65;
    assert_eq!(Packet::parse(&six), Err(PacketError::NotVersion4(6)));
    let text = PacketError::TooShort { needed: 20, got: 6 }.to_string();
    assert_eq!(text, "needs 20 bytes, but got 6");
    let too_long = Packet {
        payload: &[0; 65516],
        ..packet
    };
    assert!(matches!(too_long.to_bytes(), Err(PacketError::TooLong(_))));
}

#[test]
fn a_dns_question_has_the_known_bytes() {
    let question = dns_question(0x1234, "example.com").unwrap();
    let known =
        b"\x12\x34\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x07example\x03com\x00\x00\x01\x00\x01";
    assert_eq!(question, known);
    for wrong in ["", "a..b", "ü.example", &"x".repeat(64), &"x.".repeat(127)] {
        assert_eq!(dns_question(1, wrong), Err(PacketError::WrongName));
    }

    let mut random = Pcg32::new(6);
    let mut packet = random_packet(&mut random, &question);
    packet.ipv4.protocol = PROTOCOL_UDP;
    packet.transport = Transport::Udp(UdpHeader {
        source_port: 49152,
        destination_port: 53,
    });
    let list = fields(&packet.to_bytes().unwrap());
    let name = list.iter().find(|field| field.name == "Name").unwrap();
    assert_eq!((name.layer, name.bits), (Layer::Payload, 8 * 13));
    assert_eq!(list.last().unwrap().name, "Class");
}
