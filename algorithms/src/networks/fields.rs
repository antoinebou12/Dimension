//! The name and the place of every field in a packet, as a program like Wireshark shows them.
//!
//! The headers are tables of names and widths. The function goes through the frame from the
//! outside to the inside and lists the fields, down to single bits. It does not test any checksum,
//! so it also works for a packet that was damaged.

use super::packets::{ETHERNET_IPV4, PROTOCOL_ICMP, PROTOCOL_TCP, PROTOCOL_UDP};

/// Which part of the frame a field belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// The outer header and the padding at the end.
    Ethernet,
    /// The header with the addresses of both computers.
    Ipv4,
    /// The header of UDP, TCP or ICMP.
    Transport,
    /// The bytes of the program.
    Payload,
}

/// A group of bits with one meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// The part of the frame.
    pub layer: Layer,
    /// What it is called.
    pub name: &'static str,
    /// Number of bits in front of it, from the start of the frame.
    pub start: usize,
    /// How many bits it has.
    pub bits: usize,
}

type Table = &'static [(&'static str, usize)];

const ETHERNET: Table = &[("Destination card", 48), ("Source card", 48), ("Type", 16)];
const IPV4: Table = &[
    ("Version", 4),
    ("Header length", 4),
    ("Service", 8),
    ("Total length", 16),
    ("Identification", 16),
    ("Flags", 3),
    ("Fragment offset", 13),
    ("Time to live", 8),
    ("Protocol", 8),
    ("Header checksum", 16),
    ("Source address", 32),
    ("Destination address", 32),
];
const UDP: Table = &[
    ("Source port", 16),
    ("Destination port", 16),
    ("Length", 16),
    ("Checksum", 16),
];
const TCP: Table = &[
    ("Source port", 16),
    ("Destination port", 16),
    ("Sequence number", 32),
    ("Acknowledgment number", 32),
    ("Header length", 4),
    ("Reserved", 4),
    ("Flags", 8),
    ("Window", 16),
    ("Checksum", 16),
    ("Urgent pointer", 16),
];
const ICMP: Table = &[
    ("Type", 8),
    ("Code", 8),
    ("Checksum", 16),
    ("Identifier", 16),
    ("Sequence number", 16),
];
const DNS: Table = &[
    ("Question number", 16),
    ("Flags", 16),
    ("Questions", 16),
    ("Answers", 16),
    ("Authorities", 16),
    ("Additional", 16),
];

/// Lists the fields of a frame in order. Together they cover every bit of it exactly once.
///
/// # Examples
///
/// ```
/// use algorithms::networks::fields::fields;
///
/// let list = fields(&[0xff; 14]);
/// let names: Vec<_> = list.iter().map(|field| field.name).collect();
/// assert_eq!(names, ["Destination card", "Source card", "Type"]);
/// assert_eq!((list[1].start, list[1].bits), (48, 48));
/// ```
#[must_use]
pub fn fields(frame: &[u8]) -> Vec<Field> {
    let mut list = List {
        fields: Vec::with_capacity(32),
        at: 0,
        end: 8 * frame.len(),
    };
    list.inside(frame);
    list.rest(Layer::Payload, "Data", usize::MAX);
    list.fields
}

/// The fields so far, and the place behind the last one, in bits.
struct List {
    fields: Vec<Field>,
    at: usize,
    end: usize,
}

impl List {
    /// Goes through the headers. Returns early at the first one that is not there or not known.
    fn inside(&mut self, frame: &[u8]) -> Option<()> {
        let byte = |at: usize| frame.get(at).copied();
        let word = |at: usize| Some(u16::from_be_bytes([byte(at)?, byte(at + 1)?]));

        self.table(Layer::Ethernet, ETHERNET)?;
        if word(12)? != ETHERNET_IPV4 {
            return None;
        }
        let first = byte(14)?;
        let size = 4 * usize::from(first & 15);
        let packet_end = 14 + usize::from(word(16)?);
        if first >> 4 != 4 || size < 20 || packet_end < 14 + size || packet_end > frame.len() {
            return None;
        }
        self.table(Layer::Ipv4, IPV4)?;
        self.rest(Layer::Ipv4, "Options", 8 * (14 + size));

        // Until here the end of the frame was the limit, and now it is the end of the packet.
        let frame_end = std::mem::replace(&mut self.end, 8 * packet_end);
        let is_piece = word(20)? & 0x3fff != 0;
        if !is_piece {
            self.transport(frame, byte(23)?, 14 + size);
        }
        self.rest(Layer::Payload, "Data", usize::MAX);
        self.end = frame_end;
        self.rest(Layer::Ethernet, "Padding", usize::MAX);
        None
    }

    fn transport(&mut self, frame: &[u8], protocol: u8, start: usize) -> Option<()> {
        match protocol {
            PROTOCOL_ICMP => self.table(Layer::Transport, ICMP),
            PROTOCOL_TCP => {
                self.table(Layer::Transport, TCP)?;
                let size = 4 * usize::from(frame[start + 12] >> 4);
                self.rest(Layer::Transport, "Options", 8 * (start + size));
                Some(())
            }
            PROTOCOL_UDP => {
                self.table(Layer::Transport, UDP)?;
                let is_dns = frame[start..start + 4]
                    .chunks(2)
                    .any(|port| port == [0, 53]);
                if is_dns {
                    self.table(Layer::Payload, DNS)?;
                    let name = 8 * (start + 20);
                    let length = frame[start + 20..].iter().position(|&b| b == 0)?;
                    self.rest(Layer::Payload, "Name", name + 8 * (length + 1));
                    self.table(Layer::Payload, &[("Record type", 16), ("Class", 16)])?;
                }
                Some(())
            }
            _ => None,
        }
    }

    /// Adds a header, if all of it is there.
    fn table(&mut self, layer: Layer, table: Table) -> Option<()> {
        let size: usize = table.iter().map(|(_, bits)| bits).sum();
        if self.at + size > self.end {
            return None;
        }
        for &(name, bits) in table {
            self.push(layer, name, bits);
        }
        Some(())
    }

    /// Adds one field with everything up to a bit, or up to the end if that comes first.
    fn rest(&mut self, layer: Layer, name: &'static str, until: usize) {
        let until = until.min(self.end);
        if until > self.at {
            self.push(layer, name, until - self.at);
        }
    }

    fn push(&mut self, layer: Layer, name: &'static str, bits: usize) {
        self.fields.push(Field {
            layer,
            name,
            start: self.at,
            bits,
        });
        self.at += bits;
    }
}
