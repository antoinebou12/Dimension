//! A home router that shares one public address, and how two computers behind such routers still
//! find a direct way to each other.
//!
//! [`Nat`] is the router. It writes a line into its table when something goes out, and lets
//! something in only if a line of the table fits. [`connect`] puts two computers behind two routers
//! and lets them try: they ask a server for their public addresses (STUN), send to each other
//! at the same time (hole punching), and use a relay if that fails (TURN). Nothing here decides
//! which kinds of routers work together. It follows from what the two tables let in.
//!
//! The names of the four kinds are from RFC 3489. RFC 4787 describes the same with two questions:
//! when does a new line start, and who may answer? Real routers also forget lines after some time.
//!
//! Ford, Srisuresh and Kegel, *Peer-to-Peer Communication Across Network Address Translators*,
//! 2005.

use super::routing::{format_address, parse_address};
use crate::statistic::Pcg32;
use std::error::Error;
use std::fmt;
use std::str::FromStr;

/// An address and a port: one program on one computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Endpoint {
    /// The IPv4 address.
    pub address: u32,
    /// The port, which says which program on this computer.
    pub port: u16,
}

impl Endpoint {
    /// The port of a computer with an address of four numbers.
    #[must_use]
    pub const fn new(address: [u8; 4], port: u16) -> Self {
        Self {
            address: u32::from_be_bytes(address),
            port,
        }
    }
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", format_address(self.address), self.port)
    }
}

/// A text that is not an address with a port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadEndpoint;

impl fmt::Display for BadEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("write an address and a port, like 192.0.2.1:80")
    }
}

impl Error for BadEndpoint {}

impl FromStr for Endpoint {
    type Err = BadEndpoint;

    fn from_str(text: &str) -> Result<Self, BadEndpoint> {
        let (address, port) = text.rsplit_once(':').ok_or(BadEndpoint)?;
        Ok(Self {
            address: parse_address(address).map_err(|_| BadEndpoint)?,
            port: port.parse().map_err(|_| BadEndpoint)?,
        })
    }
}

/// What a router does with its table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NatKind {
    /// One line for each program inside. Everybody may answer it.
    FullCone,
    /// One line for each program inside. Only addresses that it wrote to may answer.
    AddressRestricted,
    /// One line for each program inside. Only addresses and ports that it wrote to may answer.
    PortRestricted,
    /// A new line with a new port for each destination. Only this destination may answer.
    Symmetric,
}

impl NatKind {
    /// All kinds, from the most open to the strictest.
    pub const ALL: [Self; 4] = [
        Self::FullCone,
        Self::AddressRestricted,
        Self::PortRestricted,
        Self::Symmetric,
    ];
}

/// One line in the table of a router.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The program at home.
    pub inside: Endpoint,
    /// The port of the router that stands for it outside.
    pub port: u16,
    /// Where the program has sent something with this line, in this order.
    pub contacted: Vec<Endpoint>,
}

/// Why a router throws something away that comes from outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// No line has this port.
    NoLine,
    /// The program behind this port never wrote to this address.
    UnknownAddress,
    /// The program wrote to this address, but to another port.
    UnknownPort,
}

/// A router with one public address and a table (network address translation).
///
/// # Examples
///
/// ```
/// use algorithms::networks::nat::{Endpoint, Nat, NatKind, Refusal};
///
/// let mut router = Nat::new([203, 0, 113, 5], NatKind::PortRestricted, 1);
/// let laptop = Endpoint::new([192, 168, 1, 10], 5000);
/// let server = Endpoint::new([198, 51, 100, 1], 80);
/// let public = router.outgoing(laptop, server);
/// assert_eq!(public.address, u32::from_be_bytes([203, 0, 113, 5]));
/// assert_eq!(router.incoming(server, public.port), Ok(laptop));
/// let stranger = Endpoint::new([198, 51, 100, 99], 80);
/// assert_eq!(router.incoming(stranger, public.port), Err(Refusal::UnknownAddress));
/// ```
#[derive(Debug, Clone)]
pub struct Nat {
    address: u32,
    kind: NatKind,
    random: Pcg32,
    table: Vec<Line>,
}

impl Nat {
    /// A router with an empty table. The seed decides which ports it picks.
    #[must_use]
    pub fn new(address: [u8; 4], kind: NatKind, seed: u64) -> Self {
        Self {
            address: u32::from_be_bytes(address),
            kind,
            random: Pcg32::new(seed),
            table: Vec::new(),
        }
    }

    /// The lines of the table, the oldest first.
    #[must_use]
    pub fn table(&self) -> &[Line] {
        &self.table
    }

    /// The public address.
    #[must_use]
    pub const fn address(&self) -> u32 {
        self.address
    }

    /// A program at home sends something out. Returns the sender that the world sees instead.
    pub fn outgoing(&mut self, inside: Endpoint, to: Endpoint) -> Endpoint {
        let symmetric = self.kind == NatKind::Symmetric;
        let fits =
            |line: &Line| line.inside == inside && (!symmetric || line.contacted.contains(&to));
        let index = self.table.iter().position(fits).unwrap_or_else(|| {
            let port = self.free_port();
            self.table.push(Line {
                inside,
                port,
                contacted: Vec::new(),
            });
            self.table.len() - 1
        });
        let line = &mut self.table[index];
        if !line.contacted.contains(&to) {
            line.contacted.push(to);
        }
        Endpoint {
            address: self.address,
            port: line.port,
        }
    }

    /// Something from outside arrives at a port. Returns the program at home that gets it.
    ///
    /// # Errors
    ///
    /// Tells why the router throws it away. The sender never hears about that.
    pub fn incoming(&self, from: Endpoint, port: u16) -> Result<Endpoint, Refusal> {
        let line = self.table.iter().find(|line| line.port == port);
        let line = line.ok_or(Refusal::NoLine)?;
        let address = line.contacted.iter().any(|to| to.address == from.address);
        let same = line.contacted.contains(&from);
        match self.kind {
            NatKind::FullCone => Ok(line.inside),
            NatKind::AddressRestricted if address => Ok(line.inside),
            NatKind::PortRestricted | NatKind::Symmetric if same => Ok(line.inside),
            _ if address => Err(Refusal::UnknownPort),
            _ => Err(Refusal::UnknownAddress),
        }
    }

    /// A random port that no line uses, so that nobody can guess the next one.
    fn free_port(&mut self) -> u16 {
        loop {
            let port = 40_000 + self.random.below(20_000) as u16;
            if self.table.iter().all(|line| line.port != port) {
                return port;
            }
        }
    }
}

/// Who sends or gets something while two computers try to [`connect`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The first computer, behind its router.
    A,
    /// The second computer, behind its router.
    B,
    /// The server that both know. It says which address it sees, and passes on notes.
    Server,
    /// The relay, which passes everything on.
    Relay,
}

/// What is inside of a datagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// "Which address do you see?"
    WhoAmI,
    /// "I see you at this address."
    YouAre(Endpoint),
    /// "The other one is at this address."
    OtherIs(Endpoint),
    /// "Hello, are you there?", sent to the other computer.
    Hello,
    /// "Please lend me an address."
    LendAddress,
    /// "Everything that arrives here goes to you."
    Lent(Endpoint),
    /// "Tell the other one to use this address."
    TellOther(Endpoint),
    /// Something for the other computer, over the relay.
    Data,
}

/// One datagram on its way, and what the two routers know after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Who sends.
    pub from: Place,
    /// Whom it is meant for.
    pub to: Place,
    /// The sender as the world sees it.
    pub source: Endpoint,
    /// Where it goes.
    pub target: Endpoint,
    /// What it says.
    pub note: Note,
    /// Why the router of the receiver threw it away, if it did.
    pub refused: Option<Refusal>,
    /// The tables of the routers of A and B.
    pub tables: [Vec<Line>; 2],
    /// Where A thinks that B is, and where B thinks that A is.
    pub knows: [Option<Endpoint>; 2],
}

/// How two computers reach each other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    /// Whether they talk without the relay.
    pub direct: bool,
    /// All datagrams, in order.
    pub steps: Vec<Step>,
}

/// Where the server listens in [`connect`].
pub const SERVER: Endpoint = Endpoint::new([198, 51, 100, 1], 3478);
/// Where the relay listens in [`connect`].
pub const RELAY: Endpoint = Endpoint::new([198, 51, 100, 7], 3478);
/// The address that the relay lends in [`connect`].
const LENT: Endpoint = Endpoint::new([198, 51, 100, 7], 50_000);
/// The two computers at home. Both homes may use the same addresses.
pub const HOMES: [Endpoint; 2] = [
    Endpoint::new([192, 168, 1, 10], 5000),
    Endpoint::new([192, 168, 1, 20], 5000),
];
/// How often each computer says hello before it gives up.
const TRIES: usize = 2;

/// Two computers behind routers of these kinds try to talk to each other.
#[must_use]
pub fn connect(a: NatKind, b: NatKind) -> Connection {
    let mut world = World {
        routers: [
            Nat::new([203, 0, 113, 5], a, 1),
            Nat::new([203, 0, 113, 80], b, 2),
        ],
        knows: [None; 2],
        steps: Vec::new(),
    };
    world.ask_for_addresses();
    let direct = world.punch_holes();
    if !direct {
        world.use_relay();
    }
    Connection {
        direct,
        steps: world.steps,
    }
}

const PEERS: [Place; 2] = [Place::A, Place::B];

struct World {
    routers: [Nat; 2],
    knows: [Option<Endpoint>; 2],
    steps: Vec<Step>,
}

impl World {
    /// STUN, and the server passes on what it saw.
    fn ask_for_addresses(&mut self) {
        let seen = [0, 1].map(|peer| {
            let seen = self.send_out(peer, Place::Server, SERVER, Note::WhoAmI);
            self.send_in(Place::Server, SERVER, peer, seen, Note::YouAre(seen));
            seen
        });
        for peer in [0, 1] {
            let other = seen[1 - peer];
            self.knows[peer] = Some(other);
            self.send_in(
                Place::Server,
                SERVER,
                peer,
                seen[peer],
                Note::OtherIs(other),
            );
        }
    }

    /// Both say hello in turns, until each has heard the other. Whoever hears something answers to
    /// where it came from. Returns whether it worked.
    fn punch_holes(&mut self) -> bool {
        let mut heard = [false; 2];
        for turn in 0..2 * TRIES {
            let (from, to) = (turn % 2, 1 - turn % 2);
            let Some(target) = self.knows[from] else {
                return false;
            };
            let source = self.routers[from].outgoing(HOMES[from], target);
            let refused = self.routers[to].incoming(source, target.port).err();
            if refused.is_none() {
                heard[to] = true;
                self.knows[to] = Some(source);
            }
            self.note(PEERS[from], PEERS[to], source, target, Note::Hello, refused);
            if heard == [true; 2] {
                return true;
            }
        }
        false
    }

    /// TURN: A borrows an address of the relay, and B sends to it. Both only ever send out, and get
    /// answers from where they sent to, which every router allows.
    fn use_relay(&mut self) {
        let a = self.send_out(0, Place::Relay, RELAY, Note::LendAddress);
        self.send_in(Place::Relay, RELAY, 0, a, Note::Lent(LENT));
        self.send_out(0, Place::Server, SERVER, Note::TellOther(LENT));
        self.knows[1] = Some(LENT);
        let port = self.routers[1].table()[0].port;
        let address = self.routers[1].address();
        let line_to_server = Endpoint { address, port };
        self.send_in(
            Place::Server,
            SERVER,
            1,
            line_to_server,
            Note::OtherIs(LENT),
        );
        let b = self.send_out(1, Place::Relay, LENT, Note::Data);
        self.knows[0] = Some(b);
        self.send_in(Place::Relay, RELAY, 0, a, Note::Data);
        self.send_out(0, Place::Relay, RELAY, Note::Data);
        self.send_in(Place::Relay, LENT, 1, b, Note::Data);
    }

    /// A computer at home sends to a server on the open internet, which sees the public address.
    fn send_out(&mut self, peer: usize, to: Place, target: Endpoint, note: Note) -> Endpoint {
        let source = self.routers[peer].outgoing(HOMES[peer], target);
        self.note(PEERS[peer], to, source, target, note, None);
        source
    }

    /// A server sends to a computer at home.
    fn send_in(&mut self, from: Place, source: Endpoint, peer: usize, to: Endpoint, note: Note) {
        let refused = self.routers[peer].incoming(source, to.port).err();
        self.note(from, PEERS[peer], source, to, note, refused);
    }

    fn note(
        &mut self,
        from: Place,
        to: Place,
        source: Endpoint,
        target: Endpoint,
        note: Note,
        refused: Option<Refusal>,
    ) {
        self.steps.push(Step {
            from,
            to,
            source,
            target,
            note,
            refused,
            tables: [0, 1].map(|peer| self.routers[peer].table().to_vec()),
            knows: self.knows,
        });
    }
}
