//! Networks: packets, routes and reliable transfer.

use algorithms::networks::distance_vector::DistanceVector;
use algorithms::networks::fields::{Field, fields};
use algorithms::networks::link_state::LinkState;
use algorithms::networks::p2p::{DhtNetwork, GossipNetwork};
use algorithms::networks::packets::{
    self, ETHERNET_IPV4, EchoHeader, EthernetHeader, Ipv4Header, PROTOCOL_ICMP, PROTOCOL_TCP,
    PROTOCOL_UDP, Packet, TcpHeader, Transport, UdpHeader,
};
use algorithms::networks::routing::{Prefix, RoutingTable, format_address, parse_address};
use algorithms::networks::tcp::{self, Cause, Fate, Flow, Link, Phase, SECOND, Simulation};
use algorithms::networks::torrent::{PiecePolicy, TorrentSwarm};
use algorithms::networks::udp::{self, NatKind, UdpLink};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Bytes of a frame with its frame check. `kind` is `udp`, `tcp`, `dns` or `ping`. The content is
/// the payload as text, and for `dns` it is the name to ask for.
#[wasm_bindgen(js_name = packetBuild)]
pub fn packet_build(
    kind: &str,
    source: &str,
    destination: &str,
    source_port: u16,
    destination_port: u16,
    time_to_live: u8,
    content: &str,
) -> Result<Vec<u8>, String> {
    let (transport, protocol) = match kind {
        "udp" | "dns" => {
            let udp = UdpHeader {
                source_port,
                destination_port,
            };
            (Transport::Udp(udp), PROTOCOL_UDP)
        }
        "tcp" => {
            let tcp = TcpHeader {
                source_port,
                destination_port,
                sequence: 1000,
                acknowledgment: 2000,
                flags: TcpHeader::ACK | TcpHeader::PSH,
                window: 64240,
            };
            (Transport::Tcp(tcp), PROTOCOL_TCP)
        }
        "ping" => {
            let echo = EchoHeader {
                reply: false,
                identifier: 1,
                sequence: 1,
            };
            (Transport::Echo(echo), PROTOCOL_ICMP)
        }
        _ => return Err(format!("unknown packet {kind}")),
    };
    let payload = match kind {
        "dns" => packets::dns_question(0x1234, content).map_err(text)?,
        _ => content.as_bytes().to_vec(),
    };
    let packet = Packet {
        // Hardware addresses that are reserved for examples (RFC 7042).
        ethernet: EthernetHeader {
            destination: [0, 0, 0x5e, 0, 0x53, 0x01],
            source: [0, 0, 0x5e, 0, 0x53, 0x2a],
            kind: ETHERNET_IPV4,
        },
        ipv4: Ipv4Header {
            service: 0,
            identification: 0x1c46,
            dont_fragment: true,
            more_fragments: false,
            fragment_offset: 0,
            time_to_live,
            protocol,
            source: parse_address(source).map_err(text)?.to_be_bytes(),
            destination: parse_address(destination).map_err(text)?.to_be_bytes(),
        },
        transport,
        payload: &payload,
    };
    let mut frame = packet.to_bytes().map_err(text)?;
    packets::add_frame_check(&mut frame);
    Ok(frame)
}

/// Splits off the frame check without a test.
fn without_check(frame: &[u8]) -> Result<&[u8], String> {
    let split = frame.split_last_chunk::<4>().map(|(frame, _)| frame);
    split.ok_or_else(|| "a frame has at least 4 bytes".into())
}

/// The fields of a frame: layer (0 to 3), first bit and number of bits. The frame check is the last.
#[wasm_bindgen(js_name = packetFields)]
pub fn packet_fields(frame: &[u8]) -> Result<Vec<u32>, String> {
    let frame = without_check(frame)?;
    let numbers = |f: &Field| [f.layer as u32, f.start as u32, f.bits as u32];
    let mut out: Vec<_> = fields(frame).iter().flat_map(numbers).collect();
    out.extend([0, 8 * frame.len() as u32, 32]);
    Ok(out)
}

/// The names of the fields, in the same order.
#[wasm_bindgen(js_name = packetFieldNames)]
pub fn packet_field_names(frame: &[u8]) -> Result<Vec<String>, String> {
    let list = fields(without_check(frame)?);
    let names = list.iter().map(|field| field.name.to_owned());
    Ok(names.chain(["Frame check".to_owned()]).collect())
}

/// Whether the checks of Ethernet, of IPv4 and of the protocol inside still match, after some bits
/// of `original` were changed. Each check is computed on its own, at its place in the original.
#[wasm_bindgen(js_name = packetChecks)]
pub fn packet_checks(original: &[u8], changed: &[u8]) -> Result<Vec<u8>, String> {
    let (ipv4, inside) = EthernetHeader::parse(without_check(original)?)
        .and_then(|(_, rest)| Ipv4Header::parse(rest))
        .map_err(text)?;
    if original.len() != changed.len() {
        return Err("both frames must have the same length".into());
    }
    let segment = &changed[34..34 + inside.len()];
    let address = |at: usize| std::array::from_fn(|i| changed[at + i]);
    let sum = match ipv4.protocol {
        PROTOCOL_ICMP => packets::checksum(segment),
        _ => packets::transport_checksum(address(26), address(30), changed[23], segment),
    };
    Ok(vec![
        packets::strip_frame_check(changed).is_ok().into(),
        (packets::checksum(&changed[14..34]) == 0).into(),
        (sum == 0).into(),
    ])
}

/// What the parser says about a frame, if the network card did not test the frame check. The text
/// is empty if everything is right.
#[wasm_bindgen(js_name = packetProblem)]
pub fn packet_problem(frame: &[u8]) -> Result<String, String> {
    let result = Packet::parse(without_check(frame)?);
    Ok(result.err().map_or(String::new(), text))
}

/// The Internet checksum in steps. Three numbers for each 16-bit word: the word, the plain sum with
/// 17 bits, and the sum after the carry came around.
#[wasm_bindgen(js_name = checksumSteps)]
pub fn checksum_steps(bytes: &[u8]) -> Vec<u32> {
    let mut sum = 0;
    let mut out = Vec::with_capacity(3 * bytes.len().div_ceil(2));
    for pair in bytes.chunks(2) {
        let word = u16::from_be_bytes([pair[0], pair.get(1).copied().unwrap_or(0)]);
        let plain = u32::from(sum) + u32::from(word);
        sum = packets::add_around(sum, word);
        out.extend([word.into(), plain, sum.into()]);
    }
    out
}

/// The Internet checksum of some bytes.
#[wasm_bindgen(js_name = internetChecksum)]
pub fn internet_checksum(bytes: &[u8]) -> u16 {
    packets::checksum(bytes)
}

/// The table of a router as a trie.
#[wasm_bindgen]
#[derive(Default)]
pub struct RouteTrie {
    table: RoutingTable,
}

#[wasm_bindgen]
impl RouteTrie {
    /// An empty table.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or changes a route like `192.0.2.0/24`.
    pub fn add(&mut self, prefix: &str, next_hop: u8) -> Result<(), String> {
        let prefix: Prefix = prefix.parse().map_err(text)?;
        self.table.insert(prefix, next_hop.into());
        Ok(())
    }

    /// Takes a route out, and returns whether it was there.
    pub fn remove(&mut self, prefix: &str) -> Result<bool, String> {
        let prefix: Prefix = prefix.parse().map_err(text)?;
        Ok(self.table.remove(prefix).is_some())
    }

    /// Five numbers per node, from the top to the bottom: number, node above, depth, next hop, and
    /// the last bit on the way to it. Missing numbers are −1.
    pub fn nodes(&self) -> Vec<i32> {
        let number = |value: Option<u32>| value.map_or(-1, |v| v as i32);
        let mut out = Vec::new();
        for node in self.table.nodes() {
            let depth = u32::from(node.prefix.length());
            let last = depth.checked_sub(1);
            let bit = last.map(|b| node.prefix.address() >> (31 - b) & 1);
            out.extend([node.id as i32, number(node.parent), depth as i32]);
            out.extend([number(node.next_hop), number(bit)]);
        }
        out
    }

    /// The nodes on the way down for an address.
    pub fn walk(&self, address: &str) -> Result<Vec<u32>, String> {
        let address = parse_address(address).map_err(text)?;
        Ok(self.table.walk(address).collect())
    }

    /// The longest prefix that contains the address, if there is one.
    pub fn lookup(&self, address: &str) -> Result<Option<String>, String> {
        let found = self.table.lookup(parse_address(address).map_err(text)?);
        Ok(found.map(|(prefix, _)| prefix.to_string()))
    }
}

/// An address like `192.0.2.1` as a number.
#[wasm_bindgen(js_name = addressNumber)]
pub fn address_number(address: &str) -> Result<u32, String> {
    parse_address(address).map_err(text)
}

/// A number as an address.
#[wasm_bindgen(js_name = addressText)]
pub fn address_text(number: u32) -> String {
    format_address(number)
}

enum Protocol {
    Vector(DistanceVector),
    State(LinkState),
}

/// Routers that tell each other about the network, round by round.
#[wasm_bindgen]
pub struct RouterNetwork {
    routers: usize,
    protocol: Protocol,
}

#[wasm_bindgen]
impl RouterNetwork {
    /// Routers without links. The method is `vector`, `poisoned` or `state`.
    #[wasm_bindgen(constructor)]
    pub fn new(method: &str, routers: usize) -> Result<Self, String> {
        if !(1..=50).contains(&routers) {
            return Err(format!("there can be 1 to 50 routers, got {routers}"));
        }
        // RIP counts 16 as out of reach.
        let vector = |poisoned| Protocol::Vector(DistanceVector::new(routers, 16, poisoned));
        let protocol = match method {
            "vector" => vector(false),
            "poisoned" => vector(true),
            "state" => Protocol::State(LinkState::new(routers)),
            _ => return Err(format!("unknown method {method}")),
        };
        Ok(Self { routers, protocol })
    }

    /// Builds a link, or cuts it with a cost of 0.
    #[wasm_bindgen(js_name = setLink)]
    pub fn set_link(&mut self, a: usize, b: usize, cost: u16) -> Result<(), String> {
        if a >= self.routers || b >= self.routers || a == b {
            return Err(format!("no link from {a} to {b}"));
        }
        match &mut self.protocol {
            Protocol::Vector(network) => network.set_link(a, b, cost.into()),
            Protocol::State(network) => network.set_link(a, b, cost.into()),
        }
        Ok(())
    }

    /// One round. Returns the number of messages.
    pub fn round(&mut self) -> usize {
        match &mut self.protocol {
            Protocol::Vector(network) => network.round(),
            Protocol::State(network) => network.round(),
        }
    }

    /// Whether nothing changes any more.
    #[wasm_bindgen(getter)]
    pub fn settled(&self) -> bool {
        match &self.protocol {
            Protocol::Vector(network) => network.is_settled(),
            Protocol::State(network) => network.is_settled(),
        }
    }

    /// Distance and next hop from every router to one router. Both are −1 if there is no way.
    pub fn routes(&self, to: usize) -> Result<Vec<i32>, String> {
        if to >= self.routers {
            return Err(format!("no router {to}"));
        }
        let route = |from: usize| match &self.protocol {
            Protocol::Vector(network) => network.route(from, to),
            Protocol::State(network) => network.routes(from)[to],
        };
        let both = |from| route(from).map_or([-1, -1], |(d, hop)| [d as i32, hop as i32]);
        Ok((0..self.routers).flat_map(both).collect())
    }
}

/// Senders that share one link.
#[wasm_bindgen]
pub struct TcpSimulation {
    simulation: Simulation,
    flows: usize,
}

/// Seconds as whole microseconds.
fn micros(seconds: f64) -> u64 {
    (seconds * SECOND as f64).round() as u64
}

fn seconds(micros: u64) -> f64 {
    micros as f64 / SECOND as f64
}

#[wasm_bindgen]
impl TcpSimulation {
    /// One sender for each pair of numbers in `flows`: its start and its delay in one direction, in
    /// seconds. `segments` is how many each of them sends, and 0 means that they never stop. The
    /// numbers in `link` are the seconds for one segment, the length of the queue, the chance of a
    /// loss, and the window of the receivers.
    #[wasm_bindgen(constructor)]
    pub fn new(
        flows: &[f64],
        segments: u32,
        link: &[f64],
        seed: u32,
    ) -> Result<TcpSimulation, String> {
        let is_time = |v: &f64| (0.0..1e6).contains(v);
        let &[service, queue, loss, window] = link else {
            return Err("a link has four numbers".into());
        };
        if !flows.iter().chain(link).all(is_time) || micros(service) == 0 {
            return Err("a number is negative or too large".into());
        }
        let segments = match segments {
            0 => u64::MAX,
            count => count.into(),
        };
        let (pairs, _) = flows.as_chunks::<2>();
        let flows: Vec<_> = pairs
            .iter()
            .map(|&[start, delay]| Flow {
                start: micros(start),
                delay: micros(delay),
                segments,
            })
            .collect();
        let link = Link {
            service: micros(service),
            queue: queue as usize,
            loss,
            receiver_window: window as u32,
        };
        Ok(Self {
            simulation: Simulation::new(link, &flows, seed.into()),
            flows: flows.len(),
        })
    }

    /// Goes on until a time in seconds.
    #[wasm_bindgen(js_name = runUntil)]
    pub fn run_until(&mut self, time: f64) {
        self.simulation.run_until(micros(time));
    }

    /// Whether all segments of all senders have arrived.
    #[wasm_bindgen(getter)]
    pub fn finished(&self) -> bool {
        self.simulation.is_finished()
    }

    /// Segments that each receiver passed on.
    pub fn delivered(&self) -> Vec<f64> {
        let count = |flow| self.simulation.delivered(flow) as f64;
        (0..self.flows).map(count).collect()
    }

    /// Segments in the queue now.
    #[wasm_bindgen(js_name = queueLength)]
    pub fn queue_length(&self) -> usize {
        self.simulation.queue_length()
    }

    /// Seven numbers for each segment and answer: sender, 1 for an answer, number, 1 if it was sent
    /// before, start, end, and 0 if it arrived, 1 if it got lost, 2 if the queue was full.
    pub fn flights(&self) -> Vec<f64> {
        let flights = self.simulation.record.flights.iter();
        let numbers = |f: &tcp::Flight| {
            [
                f.flow as f64,
                f.is_answer.into(),
                f.number as f64,
                f.again.into(),
                seconds(f.start),
                seconds(f.end),
                match f.fate {
                    Fate::Arrived => 0.0,
                    Fate::Lost => 1.0,
                    Fate::Dropped => 2.0,
                },
            ]
        };
        flights.flat_map(numbers).collect()
    }

    /// Seven numbers for each change of a sender: time, sender, cause (0 progress, 1 same answer
    /// again, 2 fast retransmit, 3 timeout), oldest segment without an answer, next new segment,
    /// window, and phase (0 slow start, 1 congestion avoidance, 2 fast recovery).
    pub fn states(&self) -> Vec<f64> {
        let states = self.simulation.record.states.iter();
        let numbers = |s: &tcp::State| {
            [
                seconds(s.time),
                s.flow as f64,
                match s.cause {
                    Cause::Progress => 0.0,
                    Cause::Duplicate => 1.0,
                    Cause::FastRetransmit => 2.0,
                    Cause::Timeout => 3.0,
                },
                s.oldest as f64,
                s.next as f64,
                s.window,
                match s.phase {
                    Phase::SlowStart => 0.0,
                    Phase::CongestionAvoidance => 1.0,
                    Phase::FastRecovery => 2.0,
                },
            ]
        };
        states.flat_map(numbers).collect()
    }
}

/// How equal some shares are, from 1/n to 1.
#[wasm_bindgen(js_name = tcpFairness)]
pub fn tcp_fairness(shares: &[f64]) -> f64 {
    tcp::fairness(shares)
}

/// Compares UDP datagrams against TCP-style ordered delivery over a lossy link.
///
/// Header (7 floats): `[delivery_rate, out_of_order, duplicates, udp_p50, udp_p95, tcp_p50, tcp_p95]`.
/// Then 6 floats per packet: `[seq, sent_ms, udp_arrived_ms (-1 if lost), out_of_order, tcp_delivered_ms, hol_wait_ms]`.
#[wasm_bindgen(js_name = udpSimulate)]
pub fn udp_simulate(
    count: u32,
    interval_ms: f64,
    loss_pct: f64,
    jitter_ms: f64,
    seed: u32,
) -> Vec<f64> {
    let link = UdpLink {
        loss_rate: (loss_pct / 100.0).clamp(0.0, 0.9),
        jitter_ms: jitter_ms.max(0.0),
        latency_ms: 30.0,
        duplicate_rate: 0.04,
    };
    let result = udp::simulate_udp_vs_tcp(count.clamp(4, 80), interval_ms, &link, seed as u64);
    let mut out = Vec::with_capacity(7 + result.events.len() * 6);
    out.extend([
        result.delivery_rate,
        result.out_of_order_count as f64,
        result.duplicate_count as f64,
        result.udp_median_ms,
        result.udp_p95_ms,
        result.tcp_median_ms,
        result.tcp_p95_ms,
    ]);
    for ev in result.events {
        out.extend([
            ev.seq as f64,
            ev.sent_ms,
            ev.udp_arrived_ms.unwrap_or(-1.0),
            if ev.out_of_order { 1.0 } else { 0.0 },
            ev.tcp_delivered_ms,
            ev.hol_wait_ms,
        ]);
    }
    out
}

/// Evaluates STUN + simultaneous UDP hole punching between two NAT types and returns JSON.
#[wasm_bindgen(js_name = natHolePunch)]
pub fn nat_hole_punch(nat_a: &str, nat_b: &str) -> String {
    let a = NatKind::from_name(nat_a).unwrap_or(NatKind::Restricted);
    let b = NatKind::from_name(nat_b).unwrap_or(NatKind::Restricted);
    let outcome = udp::hole_punch(a, b);
    let steps: Vec<String> = outcome
        .steps
        .iter()
        .map(|s| {
            format!(
                r#"{{"actor":"{}","target":"{}","label":"{}","ok":{}}}"#,
                s.actor, s.target, s.label, s.ok
            )
        })
        .collect();
    format!(
        r#"{{"direct":{},"relayed":{},"steps":[{}]}}"#,
        outcome.direct,
        outcome.relayed,
        steps.join(",")
    )
}

/// Runs a Kademlia XOR DHT lookup over a deterministic peer ring.
///
/// Header (3 floats): `[peer_count, hop_count, found_exact]`.
/// Then `peer_count` sorted 16-bit peer IDs, followed by `hop_count * 3` floats:
/// `[peer_index, peer_id, xor_distance]`.
#[wasm_bindgen(js_name = p2pDhtLookup)]
pub fn p2p_dht_lookup(
    peer_count: u32,
    bucket_k: u32,
    start_idx: u32,
    target_id: u32,
    seed: u32,
) -> Vec<f64> {
    let net = DhtNetwork::new(peer_count as usize, bucket_k as usize, seed as u64);
    let lookup = net.lookup(start_idx as usize, target_id as u16);
    let mut out = Vec::with_capacity(3 + net.peer_ids.len() + lookup.hops.len() * 3);
    out.extend([
        net.peer_ids.len() as f64,
        lookup.hops.len() as f64,
        if lookup.found_exact { 1.0 } else { 0.0 },
    ]);
    for id in &net.peer_ids {
        out.push(*id as f64);
    }
    for hop in lookup.hops {
        out.extend([
            hop.peer_index as f64,
            hop.peer_id as f64,
            hop.distance as f64,
        ]);
    }
    out
}

/// Simulates push-gossip broadcast across a small-world peer overlay.
///
/// Header (4 floats): `[peer_count, rounds, messages_sent, edge_count]`.
/// Then `peer_count` reached-round values (`-1` if unreached), `rounds` cumulative counts,
/// and `edge_count * 2` undirected edge endpoint indices.
#[wasm_bindgen(js_name = p2pGossip)]
pub fn p2p_gossip(peer_count: u32, fanout: u32, loss_pct: f64, seed: u32) -> Vec<f64> {
    let mesh = GossipNetwork::new(peer_count as usize, seed as u64);
    let run = mesh.run(
        0,
        fanout as usize,
        (loss_pct / 100.0).clamp(0.0, 0.9),
        seed as u64 + 7,
    );
    let mut edges = Vec::new();
    for (u, adj) in mesh.neighbors.iter().enumerate() {
        for &v in adj {
            if u < v {
                edges.push((u, v));
            }
        }
    }
    let mut out = Vec::with_capacity(4 + mesh.peer_count + run.cumulative.len() + edges.len() * 2);
    out.extend([
        mesh.peer_count as f64,
        run.cumulative.len() as f64,
        run.messages_sent as f64,
        edges.len() as f64,
    ]);
    for r in run.round_reached {
        out.push(if r == u32::MAX { -1.0 } else { r as f64 });
    }
    for count in run.cumulative {
        out.push(count as f64);
    }
    for (u, v) in edges {
        out.push(u as f64);
        out.push(v as f64);
    }
    out
}

/// Interactive BitTorrent swarm simulator wrapper.
#[wasm_bindgen]
pub struct TorrentLab {
    swarm: TorrentSwarm,
}

#[wasm_bindgen]
impl TorrentLab {
    /// Creates a new BitTorrent swarm (`policy`: `"rarest"` or `"sequential"`).
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(peers: usize, pieces: usize, policy: &str) -> Self {
        let pol = if policy == "sequential" {
            PiecePolicy::Sequential
        } else {
            PiecePolicy::RarestFirst
        };
        Self {
            swarm: TorrentSwarm::new(peers, pieces, pol),
        }
    }

    /// Resets the swarm with a chosen piece-selection policy.
    pub fn reset(&mut self, policy: &str) {
        let pol = if policy == "sequential" {
            PiecePolicy::Sequential
        } else {
            PiecePolicy::RarestFirst
        };
        self.swarm = TorrentSwarm::new(self.swarm.peers.len(), self.swarm.piece_count, pol);
    }

    /// Injects a corrupt chunk on the next round so hash checking drops it.
    #[wasm_bindgen(js_name = injectCorrupt)]
    pub fn inject_corrupt(&mut self) {
        self.swarm.inject_corrupt();
    }

    /// Advances one BitTorrent unchoke + piece exchange round.
    pub fn step(&mut self) {
        self.swarm.step();
    }

    /// Returns peer bitfields, availability histogram, transfers, and stats as JSON.
    #[wasm_bindgen(js_name = stateJson)]
    #[must_use]
    pub fn state_json(&self) -> String {
        let avail = self.swarm.availability();
        let mut out = String::with_capacity(4096);
        let _ = write!(
            out,
            "{{\"round\":{},\"progress\":{:.1},\"valid\":{},\"dropped\":{},\"pieces\":{},\"avail\":[",
            self.swarm.round,
            self.swarm.progress() * 100.0,
            self.swarm.valid_transfers,
            self.swarm.dropped_corrupt,
            self.swarm.piece_count,
        );
        for (i, &c) in avail.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{c}");
        }
        out.push_str("],\"peers\":[");
        for (i, p) in self.swarm.peers.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"id\":{},\"rej\":{},\"bits\":[",
                p.id, p.rejected_count
            );
            for (k, &has) in p.pieces.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                let code = if p.hash_rejected[k] { 2 } else { u8::from(has) };
                let _ = write!(out, "{code}");
            }
            out.push_str("]}");
        }
        out.push_str("],\"transfers\":[");
        for (i, tr) in self.swarm.last_transfers.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "[{},{},{},{}]",
                tr.from,
                tr.to,
                tr.piece,
                u8::from(tr.valid)
            );
        }
        out.push_str("]}");
        out
    }
}
