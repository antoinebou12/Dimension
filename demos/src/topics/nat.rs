//! Bindings of `algorithms::networks::nat` for its page.

use algorithms::networks::nat::{
    self, BadEndpoint, Connection, Endpoint, Line, Nat, NatKind, Note, Refusal,
};
use wasm_bindgen::prelude::*;

/// The kinds by name, in the order of `NatKind::ALL`.
fn kind(name: &str) -> Result<NatKind, String> {
    match name {
        "full" => Ok(NatKind::FullCone),
        "address" => Ok(NatKind::AddressRestricted),
        "port" => Ok(NatKind::PortRestricted),
        "symmetric" => Ok(NatKind::Symmetric),
        _ => Err(format!("unknown router {name}")),
    }
}

fn endpoint(text: &str) -> Result<Endpoint, String> {
    text.parse().map_err(|error: BadEndpoint| error.to_string())
}

const fn reason(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::NoLine => "line",
        Refusal::UnknownAddress => "address",
        Refusal::UnknownPort => "port",
    }
}

/// Three texts for each line: the program inside, the public port, and who was contacted,
/// separated by spaces.
fn texts(table: &[Line]) -> Vec<String> {
    let line = |line: &Line| {
        let contacted: Vec<_> = line.contacted.iter().map(ToString::to_string).collect();
        [
            line.inside.to_string(),
            line.port.to_string(),
            contacted.join(" "),
        ]
    };
    table.iter().flat_map(line).collect()
}

/// A home router. Addresses are texts like `192.0.2.1:80`.
#[wasm_bindgen]
pub struct NatRouter {
    nat: Nat,
}

#[wasm_bindgen]
impl NatRouter {
    /// `kind` is `full`, `address`, `port` or `symmetric`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, seed: u32) -> Result<Self, String> {
        let nat = Nat::new([203, 0, 113, 5], kind(name)?, seed.into());
        Ok(Self { nat })
    }

    /// A program at home sends something. Returns the public sender.
    pub fn outgoing(&mut self, inside: &str, to: &str) -> Result<String, String> {
        let seen = self.nat.outgoing(endpoint(inside)?, endpoint(to)?);
        Ok(seen.to_string())
    }

    /// Something arrives. Returns who gets it at home, or `line`, `address` or `port` for what
    /// did not fit.
    pub fn incoming(&self, from: &str, port: u16) -> Result<String, String> {
        Ok(match self.nat.incoming(endpoint(from)?, port) {
            Ok(inside) => inside.to_string(),
            Err(refusal) => reason(refusal).to_owned(),
        })
    }

    /// Three texts for each line: the program inside, the public port, and who was contacted.
    pub fn table(&self) -> Vec<String> {
        texts(self.nat.table())
    }
}

/// Two computers behind routers that try to reach each other.
#[wasm_bindgen]
pub struct NatConnection {
    connection: Connection,
}

#[wasm_bindgen]
impl NatConnection {
    /// The kinds of both routers.
    #[wasm_bindgen(constructor)]
    pub fn new(a: &str, b: &str) -> Result<Self, String> {
        let connection = nat::connect(kind(a)?, kind(b)?);
        Ok(Self { connection })
    }

    /// Whether they need no relay.
    #[wasm_bindgen(getter)]
    pub fn direct(&self) -> bool {
        self.connection.direct
    }

    /// How many datagrams there are.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.connection.steps.len()
    }

    /// One datagram: who sends, for whom, the public sender, the destination, what it says, the
    /// address in it, why it was refused, and what A and B know about each other. Texts can be
    /// empty.
    pub fn step(&self, index: usize) -> Result<Vec<String>, String> {
        let step = self.connection.steps.get(index).ok_or("no such step")?;
        let (note, address) = match step.note {
            Note::WhoAmI => ("who am I", None),
            Note::YouAre(address) => ("you are", Some(address)),
            Note::OtherIs(address) => ("other is", Some(address)),
            Note::Hello => ("hello", None),
            Note::LendAddress => ("lend", None),
            Note::Lent(address) => ("lent", Some(address)),
            Note::TellOther(address) => ("tell", Some(address)),
            Note::Data => ("data", None),
        };
        let text = |endpoint: Option<Endpoint>| endpoint.map_or(String::new(), |e| e.to_string());
        Ok(vec![
            format!("{:?}", step.from),
            format!("{:?}", step.to),
            step.source.to_string(),
            step.target.to_string(),
            note.to_owned(),
            text(address),
            step.refused.map_or("", reason).to_owned(),
            text(step.knows[0]),
            text(step.knows[1]),
        ])
    }

    /// The table of a router after a step, as in `NatRouter`. `b` asks for the second router.
    pub fn table(&self, index: usize, b: bool) -> Result<Vec<String>, String> {
        let step = self.connection.steps.get(index).ok_or("no such step")?;
        Ok(texts(&step.tables[usize::from(b)]))
    }
}

/// For each pair of kinds, 1 if two such routers find a direct way. The first four are for a full
/// cone as the first router.
#[wasm_bindgen(js_name = natPairs)]
pub fn pairs() -> Vec<u8> {
    let pair = |a| NatKind::ALL.map(|b| u8::from(nat::connect(a, b).direct));
    NatKind::ALL.iter().flat_map(|&a| pair(a)).collect()
}
