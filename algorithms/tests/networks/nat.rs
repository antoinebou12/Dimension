use algorithms::networks::nat::NatKind::{AddressRestricted, FullCone, PortRestricted, Symmetric};
use algorithms::networks::nat::{Endpoint, HOMES, Nat, NatKind, Note, Refusal, connect};

const PUBLIC: [u8; 4] = [203, 0, 113, 5];
const LAPTOP: Endpoint = Endpoint::new([192, 168, 1, 10], 5000);
const PHONE: Endpoint = Endpoint::new([192, 168, 1, 11], 5000);
const SERVER: Endpoint = Endpoint::new([198, 51, 100, 1], 80);
const SAME_ADDRESS: Endpoint = Endpoint::new([198, 51, 100, 1], 81);
const OTHER: Endpoint = Endpoint::new([198, 51, 100, 2], 80);

#[test]
fn two_programs_with_the_same_port_get_different_public_ports() {
    for kind in NatKind::ALL {
        let mut nat = Nat::new(PUBLIC, kind, 7);
        let (laptop, phone) = (nat.outgoing(LAPTOP, SERVER), nat.outgoing(PHONE, SERVER));
        assert_eq!(laptop.address, u32::from_be_bytes(PUBLIC));
        assert_ne!(laptop.port, phone.port);
        assert_eq!(nat.incoming(SERVER, laptop.port), Ok(LAPTOP));
        assert_eq!(nat.incoming(SERVER, phone.port), Ok(PHONE));
        let unused = (40_000..).find(|&p| p != laptop.port && p != phone.port);
        let refused = nat.incoming(SERVER, unused.unwrap());
        assert_eq!(refused, Err(Refusal::NoLine));
    }
}

/// The definitions of section 5 in RFC 3489.
#[test]
fn each_kind_lets_in_who_it_should() {
    let expected = [
        (FullCone, Ok(LAPTOP), Ok(LAPTOP)),
        (AddressRestricted, Ok(LAPTOP), Err(Refusal::UnknownAddress)),
        (
            PortRestricted,
            Err(Refusal::UnknownPort),
            Err(Refusal::UnknownAddress),
        ),
        (
            Symmetric,
            Err(Refusal::UnknownPort),
            Err(Refusal::UnknownAddress),
        ),
    ];
    for (kind, other_port, stranger) in expected {
        let mut nat = Nat::new(PUBLIC, kind, 7);
        let port = nat.outgoing(LAPTOP, SERVER).port;
        assert_eq!(nat.incoming(SERVER, port), Ok(LAPTOP), "{kind:?}");
        assert_eq!(nat.incoming(SAME_ADDRESS, port), other_port, "{kind:?}");
        assert_eq!(nat.incoming(OTHER, port), stranger, "{kind:?}");
    }
}

#[test]
fn only_a_symmetric_router_takes_a_new_port_for_each_destination() {
    for kind in NatKind::ALL {
        let mut nat = Nat::new(PUBLIC, kind, 7);
        let first = nat.outgoing(LAPTOP, SERVER);
        assert_eq!(nat.outgoing(LAPTOP, SERVER), first);
        assert_eq!(nat.table().len(), 1);
        let second = nat.outgoing(LAPTOP, OTHER);
        assert_eq!(second != first, kind == Symmetric, "{kind:?}");
        assert_eq!(nat.incoming(OTHER, second.port), Ok(LAPTOP));
    }
}

/// Which pairs find a direct way. Known from Ford, Srisuresh and Kegel (2005): it only fails if one
/// router is symmetric and the other one looks at the port.
#[test]
fn punching_fails_exactly_for_a_symmetric_router_and_one_that_looks_at_ports() {
    for a in NatKind::ALL {
        for b in NatKind::ALL {
            let looks_at_port = |kind| matches!(kind, PortRestricted | Symmetric);
            let fails =
                (a == Symmetric && looks_at_port(b)) || (b == Symmetric && looks_at_port(a));
            let connection = connect(a, b);
            assert_eq!(connection.direct, !fails, "{a:?} and {b:?}");
            let last = connection.steps.last().unwrap();
            let end = if fails { Note::Data } else { Note::Hello };
            assert_eq!((last.note, last.refused), (end, None));
            // No private address is ever seen on the internet.
            let mut steps = connection.steps.iter();
            assert!(steps.all(|step| !HOMES.contains(&step.source)));
        }
    }
}
