//! Network packets byte by byte: Ethernet II, IPv4, UDP, TCP, ping, and a DNS question.
//!
//! A packet is a stack of headers, and each header says what comes after it. Every `parse`
//! function takes a slice and returns the header and the rest of the same slice, so that nothing
//! is copied. All numbers on the wire start with their highest byte. Checksums find bytes that
//! changed on the way. Input from a network can be anything, so nothing here panics on it.

use std::fmt;

/// Number of IPv4 in the type field of an Ethernet frame.
pub const ETHERNET_IPV4: u16 = 0x0800;
/// Number of ICMP, the protocol of `ping`, in an IPv4 header.
pub const PROTOCOL_ICMP: u8 = 1;
/// Number of TCP in an IPv4 header.
pub const PROTOCOL_TCP: u8 = 6;
/// Number of UDP in an IPv4 header.
pub const PROTOCOL_UDP: u8 = 17;

/// An Ethernet frame has at least 60 bytes, and four more for the frame check.
const SHORTEST_FRAME: usize = 60;

/// Why some bytes are not a packet, or why a packet cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketError {
    /// The bytes end before the header does, or before the length that it promises.
    TooShort {
        /// How many bytes there should be.
        needed: usize,
        /// How many bytes there are.
        got: usize,
    },
    /// The frame carries something else than IPv4. This is its type.
    NotIpv4(u16),
    /// An IPv4 packet starts with the number 4, and this one starts with another.
    NotVersion4(u8),
    /// A length field is shorter than the header that contains it.
    WrongLength(usize),
    /// The bytes do not match this checksum, so at least one bit changed.
    WrongChecksum(&'static str),
    /// The packet has more bytes than its 16-bit length field can count.
    TooLong(usize),
    /// A part of a domain name must have 1 to 63 characters, and the whole name at most 253.
    WrongName,
}

impl fmt::Display for PacketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { needed, got } => write!(f, "needs {needed} bytes, but got {got}"),
            Self::NotIpv4(kind) => write!(f, "type {kind:#06x} is not IPv4"),
            Self::NotVersion4(version) => write!(f, "is version {version} and not 4"),
            Self::WrongLength(length) => write!(f, "length {length} is shorter than its header"),
            Self::WrongChecksum(name) => write!(f, "the {name} checksum does not match"),
            Self::TooLong(length) => write!(f, "{length} bytes do not fit into one packet"),
            Self::WrongName => write!(f, "this is not a domain name"),
        }
    }
}

impl std::error::Error for PacketError {}

/// Adds two 16-bit numbers. A carry out of the top comes back in at the bottom.
#[inline]
#[must_use]
pub const fn add_around(a: u16, b: u16) -> u16 {
    let (sum, carry) = a.overflowing_add(b);
    sum + carry as u16
}

/// The Internet checksum: add all 16-bit words with [`add_around`], then turn every bit around.
///
/// A sender writes zero into the checksum field, computes this, and puts the result into the field.
/// The receiver computes it over the same bytes with the checksum inside, and gets 0. An odd byte
/// at the end counts as the high half of a word.
///
/// Braden, Borman and Partridge, *Computing the Internet Checksum*, RFC 1071, 1988.
///
/// # Examples
///
/// ```
/// use algorithms::networks::packets::checksum;
///
/// // The example of RFC 1071.
/// let mut bytes = vec![0x00, 0x01, 0xf2, 0x03, 0xf4, 0xf5, 0xf6, 0xf7];
/// let sum = checksum(&bytes);
/// assert_eq!(sum, 0x220d);
/// bytes.extend(sum.to_be_bytes());
/// assert_eq!(checksum(&bytes), 0);
/// ```
#[must_use]
pub fn checksum(bytes: &[u8]) -> u16 {
    !fold(add_words(0, bytes))
}

/// Adds words to a wide sum. The carries wait in its upper half until [`fold`] brings them back,
/// which is faster than one check per word and gives the same result.
fn add_words(mut sum: u64, bytes: &[u8]) -> u64 {
    let (words, rest) = bytes.as_chunks::<2>();
    for &word in words {
        sum += u64::from(u16::from_be_bytes(word));
    }
    if let [odd] = rest {
        sum += u64::from(*odd) << 8;
    }
    sum
}

/// Adds the upper bits of the sum to the lower 16 until none are left.
const fn fold(mut sum: u64) -> u16 {
    while sum > 0xffff {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    sum as u16
}

/// Checksum of UDP and TCP. It also covers a pseudo header that is never sent: both addresses, the
/// protocol and the length. So a segment that reaches the wrong computer does not pass.
#[must_use]
pub fn transport_checksum(
    source: [u8; 4],
    destination: [u8; 4],
    protocol: u8,
    segment: &[u8],
) -> u16 {
    let mut sum = add_words(0, &source);
    sum = add_words(sum, &destination);
    sum += u64::from(protocol) + segment.len() as u64;
    !fold(add_words(sum, segment))
}

/// The remainders of all 256 bytes, for [`crc32`].
const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut rest = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            rest = (rest >> 1) ^ (if rest & 1 == 1 { 0xedb8_8320 } else { 0 });
            bit += 1;
        }
        table[byte] = rest;
        byte += 1;
    }
    table
};

/// The CRC-32 of Ethernet, which is also used in ZIP and PNG files.
///
/// It is the remainder of a division, where the bytes are one very long number and subtraction is
/// an exclusive or. It finds much more than a sum, for example two words that changed places.
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |rest, &byte| {
        (rest >> 8) ^ CRC_TABLE[((rest as u8) ^ byte) as usize]
    })
}

/// Appends the frame check, which is the last thing that goes over an Ethernet cable.
pub fn add_frame_check(frame: &mut Vec<u8>) {
    frame.extend(crc32(frame).to_le_bytes());
}

/// Tests the frame check and returns the frame without it.
///
/// A network card does this by itself, so a program normally gets frames without the check.
///
/// # Errors
///
/// [`PacketError::WrongChecksum`] if a bit changed, or [`PacketError::TooShort`].
pub fn strip_frame_check(bytes: &[u8]) -> Result<&[u8], PacketError> {
    let short = PacketError::TooShort {
        needed: 4,
        got: bytes.len(),
    };
    let (frame, check) = bytes.split_last_chunk::<4>().ok_or(short)?;
    if crc32(frame) != u32::from_le_bytes(*check) {
        return Err(PacketError::WrongChecksum("Ethernet"));
    }
    Ok(frame)
}

/// Splits off a header of `N` bytes.
fn split<const N: usize>(bytes: &[u8]) -> Result<(&[u8; N], &[u8]), PacketError> {
    bytes.split_first_chunk().ok_or(PacketError::TooShort {
        needed: N,
        got: bytes.len(),
    })
}

/// Cuts the bytes at a length that a header promises. The header itself has `header` bytes.
fn cut(bytes: &[u8], header: usize, length: usize) -> Result<&[u8], PacketError> {
    if length < header {
        return Err(PacketError::WrongLength(length));
    }
    bytes.get(..length).ok_or(PacketError::TooShort {
        needed: length,
        got: bytes.len(),
    })
}

/// The 16-bit number at a place of a header.
fn word(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

/// The 32-bit number at a place of a header.
fn long(bytes: &[u8], at: usize) -> u32 {
    u32::from(word(bytes, at)) << 16 | u32::from(word(bytes, at + 2))
}

/// Writes a 16-bit number into a header.
fn put(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_be_bytes());
}

/// Header of an Ethernet II frame: from one network card to the next one on the same cable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EthernetHeader {
    /// Hardware address of the card that should take the frame.
    pub destination: [u8; 6],
    /// Hardware address of the card that sent it.
    pub source: [u8; 6],
    /// What is inside, for example [`ETHERNET_IPV4`].
    pub kind: u16,
}

impl EthernetHeader {
    /// Reads the header and returns the rest of the frame. Short frames end with padding, so the
    /// rest may be longer than the packet inside.
    ///
    /// # Errors
    ///
    /// [`PacketError::TooShort`]
    pub fn parse(bytes: &[u8]) -> Result<(Self, &[u8]), PacketError> {
        let (h, rest) = split::<14>(bytes)?;
        let header = Self {
            destination: std::array::from_fn(|i| h[i]),
            source: std::array::from_fn(|i| h[6 + i]),
            kind: word(h, 12),
        };
        Ok((header, rest))
    }

    /// The 14 bytes of the header.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; 14] {
        let mut h = [0; 14];
        h[..6].copy_from_slice(&self.destination);
        h[6..12].copy_from_slice(&self.source);
        put(&mut h, 12, self.kind);
        h
    }
}

/// Header of an IPv4 packet: from one computer to another, across any number of routers.
///
/// The length and the checksum are not here, because they follow from the rest. Options are skipped,
/// because almost no packet has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ipv4Header {
    /// Priority of the packet, and a mark that routers set when they are busy.
    pub service: u8,
    /// Number that the pieces of one packet have in common.
    pub identification: u16,
    /// Routers must not cut the packet into pieces.
    pub dont_fragment: bool,
    /// This is a piece, and not the last one.
    pub more_fragments: bool,
    /// Place of this piece in the whole packet, in units of 8 bytes, with 13 bits.
    pub fragment_offset: u16,
    /// Every router takes one away. At zero, the packet is dropped, so it cannot run in circles.
    pub time_to_live: u8,
    /// What is inside, for example [`PROTOCOL_UDP`].
    pub protocol: u8,
    /// Address of the sender.
    pub source: [u8; 4],
    /// Address of the receiver.
    pub destination: [u8; 4],
}

impl Ipv4Header {
    /// Reads the header, tests its checksum, and returns what is inside of the packet.
    ///
    /// # Errors
    ///
    /// [`PacketError`] if the bytes are too short, not of version 4 or have a wrong checksum.
    pub fn parse(bytes: &[u8]) -> Result<(Self, &[u8]), PacketError> {
        let (h, _) = split::<20>(bytes)?;
        if h[0] >> 4 != 4 {
            return Err(PacketError::NotVersion4(h[0] >> 4));
        }
        let size = 4 * usize::from(h[0] & 15);
        if checksum(cut(bytes, 20, size)?) != 0 {
            return Err(PacketError::WrongChecksum("IPv4"));
        }
        let packet = cut(bytes, size, word(h, 2).into())?;
        let header = Self {
            service: h[1],
            identification: word(h, 4),
            dont_fragment: h[6] & 0x40 != 0,
            more_fragments: h[6] & 0x20 != 0,
            fragment_offset: word(h, 6) & 0x1fff,
            time_to_live: h[8],
            protocol: h[9],
            source: std::array::from_fn(|i| h[12 + i]),
            destination: std::array::from_fn(|i| h[16 + i]),
        };
        Ok((header, &packet[size..]))
    }

    /// The 20 bytes of the header for a payload of this length, with the checksum.
    ///
    /// # Errors
    ///
    /// [`PacketError::TooLong`] if both together have more than 65535 bytes.
    pub fn to_bytes(&self, payload_length: usize) -> Result<[u8; 20], PacketError> {
        let mut h = [0; 20];
        let length = payload_length + h.len();
        h[0] = 0x45; // version 4, and 5 times 4 bytes
        h[1] = self.service;
        put(&mut h, 2, short(length)?);
        put(&mut h, 4, self.identification);
        let flags = u16::from(self.dont_fragment) << 14 | u16::from(self.more_fragments) << 13;
        put(&mut h, 6, flags | self.fragment_offset & 0x1fff);
        h[8] = self.time_to_live;
        h[9] = self.protocol;
        h[12..16].copy_from_slice(&self.source);
        h[16..].copy_from_slice(&self.destination);
        let sum = checksum(&h);
        put(&mut h, 10, sum);
        Ok(h)
    }
}

/// A length as a 16-bit number.
fn short(length: usize) -> Result<u16, PacketError> {
    u16::try_from(length).map_err(|_| PacketError::TooLong(length))
}

/// Header of UDP: a packet from one program to another. Nobody checks whether it arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UdpHeader {
    /// Number of the program that sent the packet.
    pub source_port: u16,
    /// Number of the program that should get it. For example, 53 is DNS.
    pub destination_port: u16,
}

impl UdpHeader {
    /// Reads the header, tests the checksum with the addresses of `ip`, and returns the payload.
    ///
    /// # Errors
    ///
    /// [`PacketError`] if the bytes are too short or have a wrong checksum.
    pub fn parse<'a>(bytes: &'a [u8], ip: &Ipv4Header) -> Result<(Self, &'a [u8]), PacketError> {
        let (h, _) = split::<8>(bytes)?;
        let segment = cut(bytes, h.len(), word(h, 4).into())?;
        // Zero means that the sender did not compute a checksum.
        let checked = word(h, 6) != 0;
        if checked && transport_checksum(ip.source, ip.destination, PROTOCOL_UDP, segment) != 0 {
            return Err(PacketError::WrongChecksum("UDP"));
        }
        let header = Self {
            source_port: word(h, 0),
            destination_port: word(h, 2),
        };
        Ok((header, &segment[h.len()..]))
    }

    /// Appends the header and the payload, with the length and the checksum.
    ///
    /// # Errors
    ///
    /// [`PacketError::TooLong`] if both together have more than 65535 bytes.
    pub fn write(
        &self,
        ip: &Ipv4Header,
        payload: &[u8],
        out: &mut Vec<u8>,
    ) -> Result<(), PacketError> {
        let start = out.len();
        out.extend(self.source_port.to_be_bytes());
        out.extend(self.destination_port.to_be_bytes());
        out.extend(short(payload.len() + 8)?.to_be_bytes());
        out.extend([0, 0]);
        out.extend(payload);
        let sum = transport_checksum(ip.source, ip.destination, PROTOCOL_UDP, &out[start..]);
        // Zero already has another meaning. Its other form in this arithmetic is 65535.
        put(out, start + 6, if sum == 0 { u16::MAX } else { sum });
        Ok(())
    }
}

/// Header of TCP: a part of a stream of bytes, where lost parts are sent again.
///
/// Options are skipped when a packet is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcpHeader {
    /// Number of the program that sent the segment.
    pub source_port: u16,
    /// Number of the program that should get it. For example, 80 is HTTP.
    pub destination_port: u16,
    /// Place of the first byte of this segment in the stream.
    pub sequence: u32,
    /// The next byte that the sender of this segment expects from the other side.
    pub acknowledgment: u32,
    /// The bits [`TcpHeader::FIN`], [`TcpHeader::SYN`] and so on.
    pub flags: u8,
    /// How many bytes the other side may send without an acknowledgment.
    pub window: u16,
}

impl TcpHeader {
    /// The sender has no more bytes.
    pub const FIN: u8 = 1;
    /// Opens a connection.
    pub const SYN: u8 = 2;
    /// Ends a connection at once, after an error.
    pub const RST: u8 = 4;
    /// Give the bytes to the program now.
    pub const PSH: u8 = 8;
    /// The field `acknowledgment` is valid.
    pub const ACK: u8 = 16;

    /// Reads the header, tests the checksum with the addresses of `ip`, and returns the payload.
    ///
    /// # Errors
    ///
    /// [`PacketError`] if the bytes are too short or have a wrong checksum.
    pub fn parse<'a>(bytes: &'a [u8], ip: &Ipv4Header) -> Result<(Self, &'a [u8]), PacketError> {
        let (h, _) = split::<20>(bytes)?;
        let size = 4 * usize::from(h[12] >> 4);
        cut(bytes, h.len(), size)?;
        if transport_checksum(ip.source, ip.destination, PROTOCOL_TCP, bytes) != 0 {
            return Err(PacketError::WrongChecksum("TCP"));
        }
        let header = Self {
            source_port: word(h, 0),
            destination_port: word(h, 2),
            sequence: long(h, 4),
            acknowledgment: long(h, 8),
            flags: h[13],
            window: word(h, 14),
        };
        Ok((header, &bytes[size..]))
    }

    /// Appends the header and the payload, with the checksum.
    pub fn write(&self, ip: &Ipv4Header, payload: &[u8], out: &mut Vec<u8>) {
        let start = out.len();
        out.extend(self.source_port.to_be_bytes());
        out.extend(self.destination_port.to_be_bytes());
        out.extend(self.sequence.to_be_bytes());
        out.extend(self.acknowledgment.to_be_bytes());
        out.extend([0x50, self.flags]); // the header has 5 times 4 bytes
        out.extend(self.window.to_be_bytes());
        out.extend([0; 4]); // checksum, and a pointer to urgent data that nobody uses today
        out.extend(payload);
        let sum = transport_checksum(ip.source, ip.destination, PROTOCOL_TCP, &out[start..]);
        put(out, start + 16, sum);
    }
}

/// Header of an ICMP echo, which is what `ping` sends and gets back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EchoHeader {
    /// Whether this is the answer.
    pub reply: bool,
    /// Number of the program that asked.
    pub identifier: u16,
    /// Counts the questions of one program.
    pub sequence: u16,
}

impl EchoHeader {
    /// Reads the header, tests the checksum, and returns the payload. Other ICMP messages, such as
    /// “no route to this address”, give `None`.
    ///
    /// # Errors
    ///
    /// [`PacketError`] if the bytes are too short or have a wrong checksum.
    pub fn parse(bytes: &[u8]) -> Result<Option<(Self, &[u8])>, PacketError> {
        let (h, payload) = split::<8>(bytes)?;
        if checksum(bytes) != 0 {
            return Err(PacketError::WrongChecksum("ICMP"));
        }
        let header = Self {
            reply: h[0] == 0,
            identifier: word(h, 4),
            sequence: word(h, 6),
        };
        Ok(matches!(h[..2], [0 | 8, 0]).then_some((header, payload)))
    }

    /// Appends the header and the payload, with the checksum.
    pub fn write(&self, payload: &[u8], out: &mut Vec<u8>) {
        let start = out.len();
        out.extend([if self.reply { 0 } else { 8 }, 0, 0, 0]);
        out.extend(self.identifier.to_be_bytes());
        out.extend(self.sequence.to_be_bytes());
        out.extend(payload);
        let sum = checksum(&out[start..]);
        put(out, start + 2, sum);
    }
}

/// What an IPv4 packet carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// A single message between two programs.
    Udp(UdpHeader),
    /// A part of a stream between two programs.
    Tcp(TcpHeader),
    /// A ping or its answer.
    Echo(EchoHeader),
    /// Something else, or a piece of a packet that was cut. The payload has all of its bytes.
    Other,
}

/// A whole Ethernet frame with an IPv4 packet inside.
///
/// # Examples
///
/// ```
/// use algorithms::networks::packets::*;
///
/// let packet = Packet {
///     ethernet: EthernetHeader {
///         destination: [0, 0, 0x5e, 0, 0x53, 1],
///         source: [0, 0, 0x5e, 0, 0x53, 2],
///         kind: ETHERNET_IPV4,
///     },
///     ipv4: Ipv4Header {
///         service: 0,
///         identification: 1,
///         dont_fragment: true,
///         more_fragments: false,
///         fragment_offset: 0,
///         time_to_live: 64,
///         protocol: PROTOCOL_UDP,
///         source: [192, 0, 2, 1],
///         destination: [198, 51, 100, 7],
///     },
///     transport: Transport::Udp(UdpHeader { source_port: 49152, destination_port: 7 }),
///     payload: b"Hello",
/// };
/// let bytes = packet.to_bytes()?;
/// assert_eq!(Packet::parse(&bytes)?, packet);
///
/// // One changed bit is enough to be noticed.
/// let mut changed = bytes;
/// changed[42] ^= 1;
/// assert_eq!(Packet::parse(&changed), Err(PacketError::WrongChecksum("UDP")));
/// # Ok::<(), PacketError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packet<'a> {
    /// The outer header, for the next cable.
    pub ethernet: EthernetHeader,
    /// The header for the whole way.
    pub ipv4: Ipv4Header,
    /// The header for the program at the end.
    pub transport: Transport,
    /// The bytes that the program gets.
    pub payload: &'a [u8],
}

impl<'a> Packet<'a> {
    /// Reads all headers and tests all checksums. The frame has no frame check at its end.
    ///
    /// # Errors
    ///
    /// [`PacketError`] of the first header that is wrong.
    pub fn parse(frame: &'a [u8]) -> Result<Self, PacketError> {
        let (ethernet, rest) = EthernetHeader::parse(frame)?;
        if ethernet.kind != ETHERNET_IPV4 {
            return Err(PacketError::NotIpv4(ethernet.kind));
        }
        let (ipv4, inside) = Ipv4Header::parse(rest)?;
        let is_piece = ipv4.more_fragments || ipv4.fragment_offset != 0;
        let (transport, payload) = match ipv4.protocol {
            _ if is_piece => (Transport::Other, inside),
            PROTOCOL_UDP => {
                let (udp, payload) = UdpHeader::parse(inside, &ipv4)?;
                (Transport::Udp(udp), payload)
            }
            PROTOCOL_TCP => {
                let (tcp, payload) = TcpHeader::parse(inside, &ipv4)?;
                (Transport::Tcp(tcp), payload)
            }
            PROTOCOL_ICMP => match EchoHeader::parse(inside)? {
                Some((echo, payload)) => (Transport::Echo(echo), payload),
                None => (Transport::Other, inside),
            },
            _ => (Transport::Other, inside),
        };
        Ok(Self {
            ethernet,
            ipv4,
            transport,
            payload,
        })
    }

    /// The bytes of the frame, with all lengths and checksums, and with zeros at the end if it
    /// would be shorter than Ethernet allows.
    ///
    /// # Errors
    ///
    /// [`PacketError::TooLong`] if the IPv4 packet has more than 65535 bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>, PacketError> {
        let header = match self.transport {
            Transport::Udp(_) | Transport::Echo(_) => 8,
            Transport::Tcp(_) => 20,
            Transport::Other => 0,
        };
        let inside = header + self.payload.len();
        let mut out = Vec::with_capacity((14 + 20 + inside + 4).max(SHORTEST_FRAME + 4));
        out.extend(self.ethernet.to_bytes());
        out.extend(self.ipv4.to_bytes(inside)?);
        match &self.transport {
            Transport::Udp(udp) => udp.write(&self.ipv4, self.payload, &mut out)?,
            Transport::Tcp(tcp) => tcp.write(&self.ipv4, self.payload, &mut out),
            Transport::Echo(echo) => echo.write(self.payload, &mut out),
            Transport::Other => out.extend(self.payload),
        }
        out.resize(out.len().max(SHORTEST_FRAME), 0);
        Ok(out)
    }
}

/// The message that asks a DNS server for the IPv4 address of a name. It goes to UDP port 53.
///
/// A name is written as its parts, each with its length in front: `7 example 3 com 0`.
///
/// # Errors
///
/// [`PacketError::WrongName`] if a part is empty, too long, or not ASCII.
///
/// # Examples
///
/// ```
/// use algorithms::networks::packets::dns_question;
///
/// let bytes = dns_question(7, "example.com")?;
/// assert_eq!(&bytes[12..25], b"\x07example\x03com\x00");
/// # Ok::<(), algorithms::networks::packets::PacketError>(())
/// ```
pub fn dns_question(id: u16, name: &str) -> Result<Vec<u8>, PacketError> {
    if name.len() > 253 || !name.is_ascii() {
        return Err(PacketError::WrongName);
    }
    let mut out = Vec::with_capacity(12 + name.len() + 6);
    out.extend(id.to_be_bytes());
    out.extend([1, 0]); // a question, and the server may ask other servers
    out.extend([0, 1, 0, 0, 0, 0, 0, 0]); // one question, and no answers yet
    for part in name.split('.') {
        if !(1..=63).contains(&part.len()) {
            return Err(PacketError::WrongName);
        }
        out.push(part.len() as u8);
        out.extend(part.as_bytes());
    }
    out.extend([0, 0, 1, 0, 1]); // end of the name, an IPv4 address (A), and the Internet (IN)
    Ok(out)
}
