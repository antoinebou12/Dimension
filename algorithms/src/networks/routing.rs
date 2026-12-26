//! Longest prefix match: how a router picks the next cable for a packet.
//!
//! A router does not know every address. Its table has prefixes, which are the first bits of many
//! addresses at once. If several prefixes fit, the longest one wins, because it knows more about
//! the place. A binary trie finds it in one walk: every bit of the address turns left or right, and
//! the last route on the way is the answer. That takes at most 32 steps for IPv4, no matter how
//! many routes there are.
//!
//! Fuller and Li, *Classless Inter-domain Routing (CIDR)*, RFC 4632, 2006.

use std::fmt;
use std::str::FromStr;

/// Why a text is not an address or a prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressError {
    /// An address has four numbers with dots between them.
    NotFourNumbers,
    /// Each number goes from 0 to 255 and has no zero in front, because some programs would read
    /// it with base 8.
    WrongNumber,
    /// A prefix ends with a slash and a number of bits from 0 to 32.
    WrongLength,
    /// A bit after the prefix is not zero. The prefix that contains the address is given.
    BitsAfterPrefix(Prefix),
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFourNumbers => write!(f, "an address looks like 192.0.2.1"),
            Self::WrongNumber => write!(f, "each number goes from 0 to 255"),
            Self::WrongLength => write!(f, "a prefix ends with a length from /0 to /32"),
            Self::BitsAfterPrefix(prefix) => write!(f, "did you mean {prefix}?"),
        }
    }
}

impl std::error::Error for AddressError {}

/// Reads an address like `192.0.2.1` as one number with 32 bits.
///
/// # Errors
///
/// [`AddressError::NotFourNumbers`] or [`AddressError::WrongNumber`]
///
/// # Examples
///
/// ```
/// use algorithms::networks::routing::{format_address, parse_address};
///
/// let address = parse_address("192.0.2.1")?;
/// assert_eq!(address, 0xc000_0201);
/// assert_eq!(format_address(address), "192.0.2.1");
/// # Ok::<(), algorithms::networks::routing::AddressError>(())
/// ```
pub fn parse_address(text: &str) -> Result<u32, AddressError> {
    let mut address = 0;
    let mut count = 0;
    for part in text.split('.') {
        address = address << 8 | number(part, 255).ok_or(AddressError::WrongNumber)?;
        count += 1;
        if count > 4 {
            return Err(AddressError::NotFourNumbers);
        }
    }
    if count == 4 {
        Ok(address)
    } else {
        Err(AddressError::NotFourNumbers)
    }
}

/// Reads one to three digits without a zero in front.
fn number(text: &str, largest: u32) -> Option<u32> {
    let digits = text.as_bytes();
    let has_zero_in_front = digits.len() > 1 && digits[0] == b'0';
    if digits.is_empty() || digits.len() > 3 || has_zero_in_front {
        return None;
    }
    let mut value = 0;
    for &digit in digits {
        if !digit.is_ascii_digit() {
            return None;
        }
        value = 10 * value + u32::from(digit - b'0');
    }
    (value <= largest).then_some(value)
}

/// Writes an address with four numbers and dots.
#[must_use]
pub fn format_address(address: u32) -> String {
    let [a, b, c, d] = address.to_be_bytes();
    format!("{a}.{b}.{c}.{d}")
}

/// The first bits of a group of addresses, like `192.0.2.0/24`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Prefix {
    address: u32,
    length: u8,
}

impl Prefix {
    /// The prefix of this length that contains an address. Bits after the prefix become zero.
    ///
    /// # Panics
    ///
    /// If `length` is more than 32.
    #[must_use]
    pub const fn containing(address: u32, length: u8) -> Self {
        assert!(length <= 32, "an address has 32 bits");
        Self {
            address: address & mask(length),
            length,
        }
    }

    /// The first address of the group.
    #[must_use]
    pub const fn address(&self) -> u32 {
        self.address
    }

    /// How many bits are fixed, from 0 to 32.
    #[must_use]
    pub const fn length(&self) -> u8 {
        self.length
    }

    /// Whether the first bits of an address are these.
    #[must_use]
    pub const fn contains(&self, address: u32) -> bool {
        address & mask(self.length) == self.address
    }
}

/// A number with this many ones at the top.
const fn mask(length: u8) -> u32 {
    if length == 0 {
        0
    } else {
        u32::MAX << (32 - length)
    }
}

impl fmt::Display for Prefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", format_address(self.address), self.length)
    }
}

impl FromStr for Prefix {
    type Err = AddressError;

    fn from_str(text: &str) -> Result<Self, AddressError> {
        let (address, length) = text.split_once('/').ok_or(AddressError::WrongLength)?;
        let address = parse_address(address)?;
        let length = number(length, 32).ok_or(AddressError::WrongLength)?;
        let prefix = Self::containing(address, length as u8);
        if prefix.address == address {
            Ok(prefix)
        } else {
            Err(AddressError::BitsAfterPrefix(prefix))
        }
    }
}

/// No child or no route.
const NONE: u32 = u32::MAX;

/// A place in the trie. The way from the root to it spells a prefix.
#[derive(Debug, Clone, Copy)]
struct Node {
    /// The nodes behind the bits 0 and 1, or [`NONE`].
    children: [u32; 2],
    /// The next hop, or [`NONE`] if no route ends here.
    next_hop: u32,
}

const EMPTY: Node = Node {
    children: [NONE; 2],
    next_hop: NONE,
};

/// The table of a router: for each prefix, the number of the next hop.
///
/// The nodes of the trie live in one vector and point at each other with indices. A real router
/// skips chains of nodes that have only one child, or looks at several bits at once.
///
/// # Examples
///
/// ```
/// use algorithms::networks::routing::{RoutingTable, parse_address};
///
/// let mut table = RoutingTable::new();
/// table.insert("0.0.0.0/0".parse()?, 1);
/// table.insert("198.51.100.0/24".parse()?, 2);
/// table.insert("198.51.100.128/25".parse()?, 3);
///
/// // All three prefixes contain the address, and the longest one wins.
/// let (prefix, next_hop) = table.lookup(parse_address("198.51.100.200")?).unwrap();
/// assert_eq!((prefix.to_string().as_str(), next_hop), ("198.51.100.128/25", 3));
/// # Ok::<(), algorithms::networks::routing::AddressError>(())
/// ```
#[derive(Debug, Clone)]
pub struct RoutingTable {
    /// The root is the first one and never goes away.
    nodes: Vec<Node>,
    /// Places in `nodes` that can be used again.
    free: Vec<u32>,
    routes: usize,
}

impl Default for RoutingTable {
    fn default() -> Self {
        Self::new()
    }
}

/// The child that belongs to one bit of an address, counted from the top.
#[inline]
const fn bit(address: u32, depth: u32) -> usize {
    (address >> (31 - depth) & 1) as usize
}

impl RoutingTable {
    /// A table without routes.
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: vec![EMPTY],
            free: Vec::new(),
            routes: 0,
        }
    }

    /// The number of routes.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.routes
    }

    /// Whether there are no routes.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.routes == 0
    }

    /// Adds a route, and returns the next hop that the prefix had before.
    ///
    /// # Panics
    ///
    /// If `next_hop` is `u32::MAX`, which marks a node without a route.
    pub fn insert(&mut self, prefix: Prefix, next_hop: u32) -> Option<u32> {
        assert!(next_hop != NONE, "this number is not available");
        let mut node = 0;
        for depth in 0..u32::from(prefix.length) {
            let side = bit(prefix.address, depth);
            let mut child = self.nodes[node].children[side];
            if child == NONE {
                child = self.add_node();
                self.nodes[node].children[side] = child;
            }
            node = child as usize;
        }
        let before = std::mem::replace(&mut self.nodes[node].next_hop, next_hop);
        self.routes += usize::from(before == NONE);
        (before != NONE).then_some(before)
    }

    fn add_node(&mut self) -> u32 {
        if let Some(old) = self.free.pop() {
            self.nodes[old as usize] = EMPTY;
            return old;
        }
        self.nodes.push(EMPTY);
        (self.nodes.len() - 1) as u32
    }

    /// Takes a route out, and returns its next hop. Nodes that lead nowhere are used again later.
    pub fn remove(&mut self, prefix: Prefix) -> Option<u32> {
        let mut path = [0_u32; 33];
        let length = usize::from(prefix.length);
        for depth in 0..length {
            let side = bit(prefix.address, depth as u32);
            path[depth + 1] = self.nodes[path[depth] as usize].children[side];
            if path[depth + 1] == NONE {
                return None;
            }
        }
        let last = &mut self.nodes[path[length] as usize];
        let before = std::mem::replace(&mut last.next_hop, NONE);
        if before == NONE {
            return None;
        }
        self.routes -= 1;
        for depth in (0..length).rev() {
            let child = path[depth + 1];
            let Node { children, next_hop } = self.nodes[child as usize];
            if children != [NONE; 2] || next_hop != NONE {
                break;
            }
            let side = bit(prefix.address, depth as u32);
            self.nodes[path[depth] as usize].children[side] = NONE;
            self.free.push(child);
        }
        Some(before)
    }

    /// The longest prefix that contains the address, and its next hop.
    #[must_use]
    pub fn lookup(&self, address: u32) -> Option<(Prefix, u32)> {
        let mut best = None;
        for (depth, node) in self.walk(address).enumerate() {
            let next_hop = self.nodes[node as usize].next_hop;
            if next_hop != NONE {
                best = Some((depth as u8, next_hop));
            }
        }
        best.map(|(length, next_hop)| (Prefix::containing(address, length), next_hop))
    }

    /// The nodes on the way down, starting with the root. The walk ends where the trie ends.
    pub fn walk(&self, address: u32) -> impl Iterator<Item = u32> + '_ {
        let mut depth = 0;
        std::iter::successors(Some(0), move |&node: &u32| {
            if depth == 32 {
                return None;
            }
            let child = self.nodes[node as usize].children[bit(address, depth)];
            depth += 1;
            (child != NONE).then_some(child)
        })
    }

    /// All nodes from the top to the bottom, with the node above each. A child behind the bit 0
    /// comes before the one behind the bit 1. Useful to draw the trie or to list the routes.
    #[must_use]
    pub fn nodes(&self) -> Vec<TrieNode> {
        let mut found = Vec::with_capacity(self.nodes.len() - self.free.len());
        let mut waiting = vec![(0, None, Prefix::containing(0, 0))];
        while let Some((id, parent, prefix)) = waiting.pop() {
            let node = &self.nodes[id as usize];
            found.push(TrieNode {
                id,
                parent,
                prefix,
                next_hop: (node.next_hop != NONE).then_some(node.next_hop),
            });
            for side in [1, 0] {
                if node.children[side] != NONE {
                    let address = prefix.address | (side as u32) << (31 - prefix.length);
                    let below = Prefix::containing(address, prefix.length + 1);
                    waiting.push((node.children[side], Some(id), below));
                }
            }
        }
        found
    }
}

/// A node of a [`RoutingTable`] as others see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrieNode {
    /// Its number, as in [`RoutingTable::walk`].
    pub id: u32,
    /// The node above, or `None` for the root.
    pub parent: Option<u32>,
    /// The bits on the way from the root.
    pub prefix: Prefix,
    /// The next hop, if a route ends here.
    pub next_hop: Option<u32>,
}
