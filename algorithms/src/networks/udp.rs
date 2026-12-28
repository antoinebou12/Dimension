//! UDP datagrams, head-of-line blocking compared to TCP, and NAT hole punching.
//!
//! UDP sends each message as an independent datagram without ordering, retries, or handshakes.
//! That makes it fast for games, voice, video, and peer-to-peer overlays, where a fresh packet is
//! better than waiting for a lost old one.

use crate::more_statistic::Pcg32;

/// Characteristics of a simulated network link.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UdpLink {
    /// Probability in `[0, 1]` that a single datagram is dropped.
    pub loss_rate: f64,
    /// Maximum random extra delay added per datagram, in milliseconds.
    pub jitter_ms: f64,
    /// Base one-way propagation delay, in milliseconds.
    pub latency_ms: f64,
    /// Probability in `[0, 1]` that a surviving datagram arrives twice.
    pub duplicate_rate: f64,
}

impl Default for UdpLink {
    fn default() -> Self {
        Self {
            loss_rate: 0.12,
            jitter_ms: 28.0,
            latency_ms: 35.0,
            duplicate_rate: 0.04,
        }
    }
}

/// Delivery outcome for a single datagram in a stream comparison.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatagramEvent {
    /// Zero-based sequence number.
    pub seq: u32,
    /// Time the sender emitted the datagram, in milliseconds.
    pub sent_ms: f64,
    /// Arrival time under UDP, or `None` if dropped.
    pub udp_arrived_ms: Option<f64>,
    /// True if this datagram arrived earlier than an older one under UDP.
    pub out_of_order: bool,
    /// True if a duplicate copy arrived.
    pub duplicated: bool,
    /// Time the application received the data under TCP-style in-order delivery.
    pub tcp_delivered_ms: f64,
    /// Extra delay caused by waiting for earlier lost or slower segments.
    pub hol_wait_ms: f64,
}

/// Summary comparing UDP and TCP-style ordered delivery over the same lossy link.
#[derive(Clone, Debug, PartialEq)]
pub struct UdpComparison {
    /// Per-datagram timeline events.
    pub events: Vec<DatagramEvent>,
    /// Fraction of datagrams that arrived under UDP.
    pub delivery_rate: f64,
    /// Number of datagrams that arrived out of order under UDP.
    pub out_of_order_count: u32,
    /// Number of datagrams that received a duplicate copy.
    pub duplicate_count: u32,
    /// Median one-way latency for surviving UDP datagrams, in milliseconds.
    pub udp_median_ms: f64,
    /// 95th percentile one-way latency for surviving UDP datagrams, in milliseconds.
    pub udp_p95_ms: f64,
    /// Median application delivery latency under TCP-style ordered delivery, in milliseconds.
    pub tcp_median_ms: f64,
    /// 95th percentile application delivery latency under TCP-style ordered delivery.
    pub tcp_p95_ms: f64,
}

fn percentile(sorted: &[f64], frac: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * frac.clamp(0.0, 1.0)).round() as usize;
    sorted[idx]
}

/// Simulates `count` datagrams spaced by `interval_ms` and compares UDP against TCP-style
/// ordered delivery with head-of-line blocking.
#[must_use]
pub fn simulate_udp_vs_tcp(
    count: u32,
    interval_ms: f64,
    link: &UdpLink,
    seed: u64,
) -> UdpComparison {
    let mut rng = Pcg32::new(seed);
    let loss = link.loss_rate.clamp(0.0, 0.95);
    let jitter = link.jitter_ms.max(0.0);
    let base = link.latency_ms.max(1.0);
    let dup = link.duplicate_rate.clamp(0.0, 0.5);
    let step = interval_ms.max(1.0);
    let retransmit_ms = (base * 2.4 + jitter * 1.5).max(40.0);

    let mut events = Vec::with_capacity(count as usize);
    let mut max_arrived_udp = f64::NEG_INFINITY;
    let mut last_tcp_delivered = 0.0_f64;
    let mut delivered_udp = 0u32;
    let mut out_of_order_count = 0u32;
    let mut duplicate_count = 0u32;
    let mut udp_latencies = Vec::with_capacity(count as usize);
    let mut tcp_latencies = Vec::with_capacity(count as usize);

    for seq in 0..count {
        let sent_ms = seq as f64 * step;
        let delay = base + rng.unit() * jitter;
        let dropped = rng.unit() < loss;
        let duplicated = !dropped && rng.unit() < dup;

        let (udp_arrived_ms, out_of_order) = if dropped {
            (None, false)
        } else {
            let arrived = sent_ms + delay;
            delivered_udp += 1;
            let ooo = arrived < max_arrived_udp;
            if ooo {
                out_of_order_count += 1;
            }
            if arrived > max_arrived_udp {
                max_arrived_udp = arrived;
            }
            udp_latencies.push(delay);
            (Some(arrived), ooo)
        };
        if duplicated {
            duplicate_count += 1;
        }

        // TCP must deliver seq in order. A lost packet stalls seq and every packet behind it
        // until retransmission succeeds (head-of-line blocking).
        let raw_tcp = if dropped {
            let extra = rng.unit() * jitter;
            sent_ms + retransmit_ms + delay + extra
        } else {
            sent_ms + delay
        };
        let tcp_delivered_ms = raw_tcp.max(last_tcp_delivered);
        let hol_wait_ms = (tcp_delivered_ms - (sent_ms + delay)).max(0.0);
        last_tcp_delivered = tcp_delivered_ms;
        tcp_latencies.push(tcp_delivered_ms - sent_ms);

        events.push(DatagramEvent {
            seq,
            sent_ms,
            udp_arrived_ms,
            out_of_order,
            duplicated,
            tcp_delivered_ms,
            hol_wait_ms,
        });
    }

    udp_latencies.sort_by(f64::total_cmp);
    tcp_latencies.sort_by(f64::total_cmp);
    let delivery_rate = if count == 0 {
        0.0
    } else {
        delivered_udp as f64 / count as f64
    };

    UdpComparison {
        events,
        delivery_rate,
        out_of_order_count,
        duplicate_count,
        udp_median_ms: percentile(&udp_latencies, 0.5),
        udp_p95_ms: percentile(&udp_latencies, 0.95),
        tcp_median_ms: percentile(&tcp_latencies, 0.5),
        tcp_p95_ms: percentile(&tcp_latencies, 0.95),
    }
}

/// Type of Network Address Translation router sitting in front of a peer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NatKind {
    /// Any external host can reply to the mapped public port once opened.
    FullCone,
    /// Only the IP (or IP+port) that the peer already contacted can reply.
    Restricted,
    /// Every destination IP/port receives a brand-new random public port.
    Symmetric,
}

impl NatKind {
    /// Short lowercase identifier for UI and tests.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::FullCone => "full-cone",
            Self::Restricted => "restricted",
            Self::Symmetric => "symmetric",
        }
    }

    /// Parses a lowercase NAT name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "full-cone" => Some(Self::FullCone),
            "restricted" => Some(Self::Restricted),
            "symmetric" => Some(Self::Symmetric),
            _ => None,
        }
    }
}

/// One message exchanged during UDP hole punching.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PunchStep {
    /// Sender label (`"Peer A"`, `"Peer B"`, `"STUN"`, `"TURN"`).
    pub actor: &'static str,
    /// Receiver label.
    pub target: &'static str,
    /// Short description of the packet.
    pub label: &'static str,
    /// Whether the packet reaches its destination / succeeds.
    pub ok: bool,
}

/// Result of attempting direct peer-to-peer UDP hole punching between two NATs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PunchOutcome {
    /// True if peers established a direct peer-to-peer UDP tunnel.
    pub direct: bool,
    /// True if traffic must fall back to a TURN relay server.
    pub relayed: bool,
    /// Ordered trace of STUN discovery, signaling, punches, and result.
    pub steps: Vec<PunchStep>,
}

/// Models STUN discovery, signaling, simultaneous UDP hole punching, and TURN fallback.
#[must_use]
pub fn hole_punch(peer_a: NatKind, peer_b: NatKind) -> PunchOutcome {
    let mut steps = vec![
        PunchStep {
            actor: "Peer A",
            target: "STUN",
            label: "Discover public endpoint A",
            ok: true,
        },
        PunchStep {
            actor: "Peer B",
            target: "STUN",
            label: "Discover public endpoint B",
            ok: true,
        },
        PunchStep {
            actor: "STUN",
            target: "Peer A",
            label: "Exchange peer addresses via rendezvous",
            ok: true,
        },
    ];

    let direct = !matches!(
        (peer_a, peer_b),
        (NatKind::Symmetric, NatKind::Symmetric)
            | (NatKind::Symmetric, NatKind::Restricted)
            | (NatKind::Restricted, NatKind::Symmetric)
    );

    if direct {
        let b_note = if matches!(peer_a, NatKind::Symmetric) {
            "Punch hits random port (accepted by Full Cone)"
        } else {
            "Simultaneous UDP punch opens pinhole B"
        };
        let a_note = if matches!(peer_b, NatKind::Symmetric) {
            "Punch hits random port (accepted by Full Cone)"
        } else {
            "Simultaneous UDP punch opens pinhole A"
        };
        steps.push(PunchStep {
            actor: "Peer A",
            target: "Peer B",
            label: b_note,
            ok: true,
        });
        steps.push(PunchStep {
            actor: "Peer B",
            target: "Peer A",
            label: a_note,
            ok: true,
        });
        steps.push(PunchStep {
            actor: "Peer A",
            target: "Peer B",
            label: "Direct P2P UDP established!",
            ok: true,
        });
        PunchOutcome {
            direct: true,
            relayed: false,
            steps,
        }
    } else {
        steps.push(PunchStep {
            actor: "Peer A",
            target: "Peer B",
            label: "UDP punch dropped (port changed)",
            ok: false,
        });
        steps.push(PunchStep {
            actor: "Peer B",
            target: "Peer A",
            label: "UDP punch dropped (unknown port)",
            ok: false,
        });
        steps.push(PunchStep {
            actor: "Peer A",
            target: "TURN",
            label: "Fallback: relay datagrams via TURN",
            ok: true,
        });
        PunchOutcome {
            direct: false,
            relayed: true,
            steps,
        }
    }
}
