use crate::convert::invalid;
use algorithms::distributed::blockchain::{self, BlockHeader};
use algorithms::distributed::merkle;
use algorithms::distributed::sha256::{digest, hex};
use algorithms::networks::packets::{self, Packet, Transport};
use algorithms::networks::routing::{self, Prefix, RoutingTable};
use pyo3::prelude::*;

/// Packets, routes, hashes and blocks.
#[pymodule]
pub mod networks {
    use super::*;

    /// The checksum in the headers of IP, UDP and TCP.
    #[pyfunction]
    fn internet_checksum(data: &[u8]) -> u16 {
        packets::checksum(data)
    }

    /// The checksum at the end of an Ethernet frame.
    #[pyfunction]
    fn crc32(data: &[u8]) -> u32 {
        packets::crc32(data)
    }

    /// Reads an Ethernet frame with an IPv4 packet, without its last four bytes, and checks its
    /// checksums. Returns the protocol, the source, the destination and the data.
    ///
    /// Source and destination are pairs of an address and a port, which is None without ports.
    #[pyfunction]
    #[allow(clippy::type_complexity)]
    fn parse_packet(
        frame: &[u8],
    ) -> PyResult<(
        String,
        (String, Option<u16>),
        (String, Option<u16>),
        Vec<u8>,
    )> {
        let packet = Packet::parse(frame).map_err(invalid)?;
        let (protocol, ports) = match packet.transport {
            Transport::Udp(udp) => ("UDP".into(), Some((udp.source_port, udp.destination_port))),
            Transport::Tcp(tcp) => ("TCP".into(), Some((tcp.source_port, tcp.destination_port))),
            Transport::Echo(_) => ("ICMP".into(), None),
            Transport::Other => (packet.ipv4.protocol.to_string(), None),
        };
        let address = |bytes| routing::format_address(u32::from_be_bytes(bytes));
        Ok((
            protocol,
            (address(packet.ipv4.source), ports.map(|p| p.0)),
            (address(packet.ipv4.destination), ports.map(|p| p.1)),
            packet.payload.to_vec(),
        ))
    }

    /// Where a router sends packets: the longest prefix that fits decides.
    #[pyclass(name = "RoutingTable")]
    #[derive(Default)]
    struct PyRoutingTable(RoutingTable);

    #[pymethods]
    impl PyRoutingTable {
        #[new]
        fn new() -> Self {
            Self::default()
        }

        fn __len__(&self) -> usize {
            self.0.len()
        }

        /// Adds a route such as "10.1.0.0/16" to the number of the next router.
        fn add(&mut self, prefix: &str, next_hop: u32) -> PyResult<()> {
            let prefix: Prefix = prefix.parse().map_err(invalid)?;
            self.0.insert(prefix, next_hop);
            Ok(())
        }

        /// Takes a route out. Returns False if there was none.
        fn remove(&mut self, prefix: &str) -> PyResult<bool> {
            let prefix: Prefix = prefix.parse().map_err(invalid)?;
            Ok(self.0.remove(prefix).is_some())
        }

        /// The next router for an address such as "10.1.2.3", or None.
        fn lookup(&self, address: &str) -> PyResult<Option<u32>> {
            let address = routing::parse_address(address).map_err(invalid)?;
            Ok(self.0.lookup(address).map(|(_, next_hop)| next_hop))
        }
    }

    /// The SHA-256 fingerprint of some bytes.
    #[pyfunction]
    fn sha256(data: &[u8]) -> [u8; 32] {
        digest(data)
    }

    /// The top of the Merkle tree over some hashes, as in Bitcoin, or None for an empty list.
    #[pyfunction]
    fn merkle_root(hashes: Vec<[u8; 32]>) -> Option<[u8; 32]> {
        merkle::root(&hashes)
    }

    /// The hash of the 80 bytes of a Bitcoin block header, written as usual: back to front.
    #[pyfunction]
    fn block_hash(header: [u8; 80]) -> String {
        let mut hash = BlockHeader::from_bytes(&header).hash();
        hash.reverse();
        hex(&hash)
    }

    /// Tries `count` numbers in the last four bytes of a block header, starting with the number
    /// that is there. Returns the first one that makes the hash small enough, or None.
    #[pyfunction]
    fn mine(py: Python<'_>, header: [u8; 80], count: u32) -> Option<u32> {
        let header = BlockHeader::from_bytes(&header);
        py.detach(|| blockchain::mine(&header, count))
    }
}
