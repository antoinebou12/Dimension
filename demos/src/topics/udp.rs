//! Bindings of `algorithms::networks::udp` for its page.

use algorithms::networks::udp::{self, Lane, Message, Race, Stream};
use wasm_bindgen::prelude::*;

/// More messages than this are no help for a picture.
const MOST: usize = 20_000;

fn micros(ms: f64) -> u64 {
    (ms.clamp(0.0, 1e6) * 1e3).round() as u64
}

fn millis(micros: u64) -> f64 {
    micros as f64 / 1e3
}

/// Messages of a program that travel as datagrams and over a connection. All times are in
/// milliseconds.
#[wasm_bindgen]
pub struct UdpRace {
    race: Race,
}

#[wasm_bindgen]
impl UdpRace {
    /// `lost` has one entry for each message, which is not 0 if its first copy gets lost. Later
    /// copies get lost with the chance `loss`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        interval: f64,
        delay: f64,
        jitter: f64,
        lost: &[u8],
        loss: f64,
        seed: u32,
    ) -> Result<Self, String> {
        if lost.len() > MOST {
            return Err(format!("at most {MOST} messages"));
        }
        let stream = Stream {
            interval: micros(interval),
            delay: micros(delay),
            jitter: micros(jitter),
            service: micros(8.0),
            loss: loss.clamp(0.0, 0.9),
        };
        let lost: Vec<bool> = lost.iter().map(|&lost| lost != 0).collect();
        let race = udp::race(&stream, &lost, seed.into());
        Ok(Self { race })
    }

    /// Everything that travels: lane (0 for UDP, 1 for TCP), what it is (0 hello, 1 welcome,
    /// 2 message, 3 answer), number, whether it is sent again, start, end and whether it is lost.
    pub fn trips(&self) -> Vec<f64> {
        let numbers = |t: &udp::Trip| {
            [
                f64::from(u8::from(t.lane == Lane::Tcp)),
                f64::from(t.cargo as u8),
                t.number as f64,
                f64::from(u8::from(t.again)),
                millis(t.start),
                millis(t.end),
                f64::from(u8::from(t.lost)),
            ]
        };
        self.race.trips.iter().flat_map(numbers).collect()
    }

    /// For each message: when it was made, when it came as a datagram, when it arrived over the
    /// connection, and when the connection handed it over. −1 stands for never.
    pub fn messages(&self) -> Vec<f64> {
        let time = |time: Option<u64>| time.map_or(-1.0, millis);
        let numbers = |m: &Message| {
            [
                millis(m.made),
                time(m.udp),
                time(m.arrived),
                time(m.in_order),
            ]
        };
        self.race.messages.iter().flat_map(numbers).collect()
    }

    /// Datagrams that arrived after a later one.
    #[wasm_bindgen(getter, js_name = outOfOrder)]
    pub fn out_of_order(&self) -> usize {
        self.race.out_of_order()
    }

    /// The share of messages that were there in time, for each limit. `ordered` asks for the
    /// connection instead of the datagrams.
    pub fn shares(&self, ordered: bool, limits: &[f64]) -> Vec<f64> {
        let end = |m: &Message| if ordered { m.in_order } else { m.udp };
        let share = |&limit: &f64| {
            let messages = self.race.messages.iter();
            let delays = messages.map(|m| end(m).map(|time| time - m.made));
            udp::share_in_time(delays, micros(limit))
        };
        limits.iter().map(share).collect()
    }
}

/// Which of the first copies get lost by chance. 1 means lost.
#[wasm_bindgen(js_name = udpLosses)]
pub fn losses(count: usize, loss: f64, seed: u32) -> Vec<u8> {
    let lost = udp::random_losses(count.min(MOST), loss, seed.into());
    lost.into_iter().map(u8::from).collect()
}
