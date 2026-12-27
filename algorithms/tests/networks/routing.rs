use algorithms::more_statistic::Pcg32;
use algorithms::networks::routing::*;
use std::collections::HashMap;

#[test]
fn addresses_and_prefixes_are_read_strictly() {
    assert_eq!(parse_address("0.0.0.0"), Ok(0));
    assert_eq!(parse_address("255.255.255.255"), Ok(u32::MAX));
    let mut random = Pcg32::new(1);
    for _ in 0..500 {
        let address = random.next_u32();
        assert_eq!(parse_address(&format_address(address)), Ok(address));
    }
    for wrong in ["", "1.2.3", "1.2.3.4.5", "1.2.3.", "1..2.3"] {
        assert!(parse_address(wrong).is_err(), "{wrong}");
    }
    for wrong in ["256.0.0.1", "01.2.3.4", "1.2.3.+4", "1.2.3.4 ", "1.2.3.٤"] {
        assert_eq!(parse_address(wrong), Err(AddressError::WrongNumber));
    }

    let prefix: Prefix = "198.51.100.128/25".parse().unwrap();
    assert_eq!(prefix.to_string(), "198.51.100.128/25");
    assert!(prefix.contains(parse_address("198.51.100.200").unwrap()));
    assert!(!prefix.contains(parse_address("198.51.100.100").unwrap()));
    for wrong in ["192.0.2.0", "192.0.2.0/", "192.0.2.0/33", "192.0.2.0/024"] {
        assert_eq!(wrong.parse::<Prefix>(), Err(AddressError::WrongLength));
    }
    let error = "192.0.2.1/24".parse::<Prefix>().unwrap_err();
    assert_eq!(error.to_string(), "did you mean 192.0.2.0/24?");
}

/// The slow way: look at all routes and keep the longest one that fits.
fn search(routes: &HashMap<Prefix, u32>, address: u32) -> Option<(Prefix, u32)> {
    let fitting = routes.iter().filter(|(prefix, _)| prefix.contains(address));
    let longest = fitting.max_by_key(|(prefix, _)| prefix.length());
    longest.map(|(&prefix, &next_hop)| (prefix, next_hop))
}

#[test]
fn the_trie_finds_the_same_routes_as_a_search_through_all() {
    let mut random = Pcg32::new(2);
    let mut table = RoutingTable::new();
    let mut routes = HashMap::new();
    for round in 0..3000 {
        // Few different bits, so that prefixes overlap often.
        let address = random.next_u32() & 0xc0c0_00c1;
        let prefix = Prefix::containing(address, random.below(33) as u8);
        if random.below(5) < 3 {
            assert_eq!(table.insert(prefix, round), routes.insert(prefix, round));
        } else {
            assert_eq!(table.remove(prefix), routes.remove(&prefix));
        }
        assert_eq!(table.len(), routes.len());
        let wanted = random.next_u32() & 0xc0c0_00c1;
        assert_eq!(table.lookup(wanted), search(&routes, wanted));
    }

    // The list of nodes has every route once, and nothing useless is left after removing them.
    let mut listed: Vec<_> = table
        .nodes()
        .iter()
        .filter_map(|node| Some((node.prefix, node.next_hop?)))
        .collect();
    listed.sort_unstable();
    let mut wanted: Vec<_> = routes.iter().map(|(&prefix, &hop)| (prefix, hop)).collect();
    wanted.sort_unstable();
    assert_eq!(listed, wanted);
    for prefix in routes.keys() {
        table.remove(*prefix);
    }
    assert!(table.is_empty());
    assert_eq!(table.nodes().len(), 1);
}

#[test]
fn the_walk_goes_down_to_the_last_bit() {
    let mut table = RoutingTable::new();
    assert_eq!(table.lookup(7), None);
    let address = parse_address("203.0.113.5").unwrap();
    table.insert(Prefix::containing(address, 32), 9);
    assert_eq!(table.walk(address).count(), 33);
    assert_eq!(
        table.lookup(address),
        Some((Prefix::containing(address, 32), 9))
    );
    assert_eq!(table.walk(address ^ 1).count(), 32);
    assert_eq!(table.lookup(address ^ 1), None);
    table.insert(Prefix::containing(0, 0), 1);
    assert_eq!(
        table.lookup(address ^ 1),
        Some((Prefix::containing(0, 0), 1))
    );
}
