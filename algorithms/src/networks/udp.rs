//! What UDP leaves out, and what it costs to have it: the same messages over the same line, once
//! as UDP datagrams and once in order, as TCP hands them over.
//!
//! A datagram travels alone. UDP does not open a connection, does not number the datagrams and
//! never sends one again. A reliable stream numbers its messages, repeats lost ones, and hands
//! them over in order. So one lost message holds back all later ones, although they have already
//! arrived. This is called head-of-line blocking.
//!
//! [`race`] gives both the same luck: if the first copy of a message gets lost in one lane, it gets
//! lost in the other one too. The ordered lane opens its connection first, answers each message,
//! and repeats one after three equal answers or after a timeout. It has no window, so that
//! nothing but the order slows it down. [`tcp`](super::tcp) has the window.
//!
//! Postel, *User Datagram Protocol*, RFC 768, 1980.

use super::tcp::{Receiver, SECOND};
use crate::statistic::Pcg32;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The shortest wait before the ordered lane sends a message again without a hint.
const SHORTEST_TIMEOUT: u64 = SECOND / 5;
/// The wait doubles after each miss, up to this.
const LONGEST_TIMEOUT: u64 = 60 * SECOND;

/// A program that makes one message after the other, and the line that carries them. All times are
/// whole microseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stream {
    /// Time between two messages.
    pub interval: u64,
    /// The least time that anything needs from one end to the other.
    pub delay: u64,
    /// Each message needs up to this much longer.
    pub jitter: u64,
    /// The shortest time between two messages on the line.
    pub service: u64,
    /// Chance from 0 to 1 that a message that is sent again gets lost too.
    pub loss: f64,
}

/// Which way of sending something belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    /// Datagrams that travel alone.
    Udp,
    /// A connection that keeps the order.
    Tcp,
}

/// What a [`Trip`] carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cargo {
    /// The sender asks for a connection.
    Hello,
    /// The receiver agrees.
    Welcome,
    /// A message of the program.
    Message,
    /// The number that the receiver is waiting for.
    Answer,
}

/// Something on its way from one end to the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trip {
    /// Where it travels.
    pub lane: Lane,
    /// What it is.
    pub cargo: Cargo,
    /// The number of the message, or the number in the answer.
    pub number: usize,
    /// Whether this message was sent before.
    pub again: bool,
    /// When it left.
    pub start: u64,
    /// When it arrived or would have arrived.
    pub end: u64,
    /// Whether it disappeared on the way.
    pub lost: bool,
}

/// When one message reached the other side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Message {
    /// When the program made it.
    pub made: u64,
    /// When the program at the other end got it as a datagram. `None` if it got lost.
    pub udp: Option<u64>,
    /// When a copy first arrived in the ordered lane.
    pub arrived: Option<u64>,
    /// When the ordered lane handed it over, because all before it were there.
    pub in_order: Option<u64>,
}

/// Everything that happened in both lanes.
#[derive(Debug, Clone, Default)]
pub struct Race {
    /// All trips, in the order in which they started within each lane.
    pub trips: Vec<Trip>,
    /// The messages by number.
    pub messages: Vec<Message>,
}

impl Race {
    /// Datagrams that arrived after one with a higher number.
    #[must_use]
    pub fn out_of_order(&self) -> usize {
        let mut soonest = u64::MAX;
        let from_the_end = self.messages.iter().rev().filter_map(|message| message.udp);
        from_the_end
            .filter(|&time| {
                let late = time > soonest;
                soonest = soonest.min(time);
                late
            })
            .count()
    }
}

/// Decides by chance which of the first copies get lost.
#[must_use]
pub fn random_losses(count: usize, loss: f64, seed: u64) -> Vec<bool> {
    let mut random = Pcg32::new(seed);
    (0..count).map(|_| random.unit() < loss).collect()
}

/// Sends one message for each entry of `lost` through both lanes. The entry says whether the first
/// copy of this message disappears.
///
/// # Examples
///
/// ```
/// use algorithms::networks::udp::{Stream, race};
///
/// let ms = 1000;
/// let stream = Stream { interval: 20 * ms, delay: 60 * ms, jitter: 0, service: ms, loss: 0.0 };
/// let race = race(&stream, &[false, true, false], 1);
/// assert_eq!(race.messages[0].udp, Some(60 * ms)); // no greeting, it just leaves
/// assert_eq!(race.messages[1].udp, None); // and nobody notices when one is missing
/// assert!(race.messages[2].in_order > race.messages[2].arrived); // held back by message 1
/// ```
#[must_use]
pub fn race(stream: &Stream, lost: &[bool], seed: u64) -> Race {
    let mut random = Pcg32::new(seed);
    let luck: Vec<Luck> = lost
        .iter()
        .map(|&lost| Luck {
            lost,
            extra: jitter(stream, &mut random),
        })
        .collect();
    let mut race = Race {
        trips: Vec::new(),
        messages: (0..lost.len() as u64)
            .map(|i| Message {
                made: i * stream.interval,
                ..Message::default()
            })
            .collect(),
    };
    send_datagrams(stream, &luck, &mut race);
    Ordered::new(stream, &luck, random).run(&mut race);
    race
}

/// The share of messages that were there after at most `limit`, from 0 to 1. A message that never
/// came is `None`.
#[must_use]
pub fn share_in_time(delays: impl IntoIterator<Item = Option<u64>>, limit: u64) -> f64 {
    let (mut all, mut good) = (0_u32, 0_u32);
    for delay in delays {
        all += 1;
        good += u32::from(delay.is_some_and(|delay| delay <= limit));
    }
    f64::from(good) / f64::from(all.max(1))
}

/// What happens to the first copy of a message, no matter in which lane.
#[derive(Debug, Clone, Copy)]
struct Luck {
    lost: bool,
    extra: u64,
}

fn jitter(stream: &Stream, random: &mut Pcg32) -> u64 {
    (random.unit() * stream.jitter as f64) as u64
}

/// The whole of UDP: each message leaves when it is ready, and arrives or not.
fn send_datagrams(stream: &Stream, luck: &[Luck], race: &mut Race) {
    for (number, (message, luck)) in race.messages.iter_mut().zip(luck).enumerate() {
        let end = message.made + stream.delay + luck.extra;
        message.udp = (!luck.lost).then_some(end);
        race.trips.push(Trip {
            lane: Lane::Udp,
            cargo: Cargo::Message,
            number,
            again: false,
            start: message.made,
            end,
            lost: luck.lost,
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Event {
    /// The program made a message, or the connection has just opened for it.
    Send(usize),
    Arrive(usize),
    Answer(usize),
    /// The clock of the sender ran out. Only the newest clock counts.
    Timeout(u32),
}

/// Two round trips, so that a slow answer is not taken for a loss.
fn first_timeout(stream: &Stream) -> u64 {
    SHORTEST_TIMEOUT.max(2 * (2 * stream.delay + stream.jitter))
}

/// The lane that keeps the order.
struct Ordered<'a> {
    stream: &'a Stream,
    luck: &'a [Luck],
    random: Pcg32,
    /// Time, order and event. The order makes events at the same time come out as they went in.
    events: BinaryHeap<Reverse<(u64, u64, Event)>>,
    order: u64,
    now: u64,
    /// When the line can take the next message.
    free: u64,
    receiver: Receiver,
    /// The sender knows that all before this one have arrived.
    oldest: usize,
    /// One more than the last message that was sent.
    sent: usize,
    /// How often the receiver gave the same answer in a row.
    duplicates: u32,
    /// Losses before this message belong to one group. Each gap in it is filled as soon as the
    /// answer names it.
    recover: usize,
    timeout: u64,
    clock: u32,
}

impl<'a> Ordered<'a> {
    fn new(stream: &'a Stream, luck: &'a [Luck], random: Pcg32) -> Self {
        Self {
            stream,
            luck,
            random,
            events: BinaryHeap::new(),
            order: 0,
            now: 0,
            free: 0,
            receiver: Receiver::default(),
            oldest: 0,
            sent: 0,
            duplicates: 0,
            recover: 0,
            timeout: first_timeout(stream),
            clock: 0,
        }
    }

    fn schedule(&mut self, time: u64, event: Event) {
        self.events.push(Reverse((time, self.order, event)));
        self.order += 1;
    }

    fn run(mut self, race: &mut Race) {
        if self.luck.is_empty() {
            return;
        }
        let open = self.shake_hands(race);
        for (number, message) in race.messages.iter().enumerate() {
            self.schedule(message.made.max(open), Event::Send(number));
        }
        while let Some(Reverse((time, _, event))) = self.events.pop() {
            self.now = time;
            match event {
                Event::Send(number) => {
                    self.sent = number + 1;
                    self.send(number, false, race);
                    if self.oldest == number {
                        self.start_clock();
                    }
                }
                Event::Arrive(number) => self.arrive(number, race),
                Event::Answer(expected) => self.on_answer(expected, race),
                Event::Timeout(clock) => self.on_timeout(clock, race),
            }
        }
    }

    /// Both ends agree to talk before the first message leaves. Returns when that is done.
    fn shake_hands(&self, race: &mut Race) -> u64 {
        let delay = self.stream.delay;
        for (cargo, start) in [(Cargo::Hello, 0), (Cargo::Welcome, delay)] {
            race.trips.push(Trip {
                lane: Lane::Tcp,
                cargo,
                number: 0,
                again: false,
                start,
                end: start + delay,
                lost: false,
            });
        }
        2 * delay
    }

    fn send(&mut self, number: usize, again: bool, race: &mut Race) {
        let start = self.now.max(self.free);
        self.free = start + self.stream.service;
        let luck = if again {
            Luck {
                extra: jitter(self.stream, &mut self.random),
                lost: self.random.unit() < self.stream.loss,
            }
        } else {
            self.luck[number]
        };
        let end = start + self.stream.delay + luck.extra;
        if !luck.lost {
            self.schedule(end, Event::Arrive(number));
        }
        race.trips.push(Trip {
            lane: Lane::Tcp,
            cargo: Cargo::Message,
            number,
            again,
            start,
            end,
            lost: luck.lost,
        });
    }

    /// The receiver keeps the message, hands over what is complete, and says what is missing.
    fn arrive(&mut self, number: usize, race: &mut Race) {
        race.messages[number].arrived.get_or_insert(self.now);
        for ready in self.receiver.on_segment(number as u64) {
            race.messages[ready as usize].in_order = Some(self.now);
        }
        let expected = self.receiver.expected() as usize;
        let end = self.now + self.stream.delay;
        self.schedule(end, Event::Answer(expected));
        race.trips.push(Trip {
            lane: Lane::Tcp,
            cargo: Cargo::Answer,
            number: expected,
            again: false,
            start: self.now,
            end,
            lost: false,
        });
    }

    fn on_answer(&mut self, expected: usize, race: &mut Race) {
        if expected > self.oldest {
            self.oldest = expected;
            self.duplicates = 0;
            self.timeout = first_timeout(self.stream);
            if self.oldest < self.recover {
                self.repeat_oldest(race); // the next gap of the same group
            } else if self.oldest < self.sent {
                self.start_clock();
            }
        } else if expected == self.oldest && self.oldest < self.sent {
            self.duplicates += 1;
            if self.duplicates == 3 && self.oldest >= self.recover {
                self.recover = self.sent;
                self.repeat_oldest(race);
            }
        }
    }

    fn on_timeout(&mut self, clock: u32, race: &mut Race) {
        if clock != self.clock || self.oldest == self.sent {
            return;
        }
        self.timeout = self.timeout.max(LONGEST_TIMEOUT.min(2 * self.timeout));
        self.duplicates = 0;
        self.recover = self.sent;
        self.repeat_oldest(race);
    }

    fn repeat_oldest(&mut self, race: &mut Race) {
        self.send(self.oldest, true, race);
        self.start_clock();
    }

    fn start_clock(&mut self) {
        self.clock += 1;
        self.schedule(self.now + self.timeout, Event::Timeout(self.clock));
    }
}
