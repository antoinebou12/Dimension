//! Reliable transfer over a line that loses packets, the way TCP Reno does it.
//!
//! The receiver always answers with the number of the next segment that it is waiting for. The
//! sender may have a window of segments on the way, and sends a segment again after a timeout or
//! after three equal answers. Nobody tells the sender how fast the network is, so it finds out by
//! itself: the window grows until something is lost, and then becomes half as large.
//!
//! [`Sender`] and [`Receiver`] are the two ends. They only react to calls, so they work with a real
//! network as well. [`Simulation`] connects them with a link in a computer, where every run with
//! the same seed is the same. Compared to real TCP, segments have numbers instead of bytes, each
//! segment gets its own answer, and there is no opening and closing of a connection.
//!
//! Allman, Paxson and Blanton, *TCP Congestion Control*, RFC 5681, 2009. The answer to several
//! losses in one window is from RFC 6582 (NewReno), and the timeout is from RFC 6298.

use crate::statistic::Pcg32;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, VecDeque};
use std::ops::Range;

/// All times are whole microseconds, so that they are the same on every computer.
pub const SECOND: u64 = 1_000_000;

/// The shortest timeout, as in Linux. RFC 6298 recommends a whole second.
const SHORTEST_TIMEOUT: u64 = SECOND / 5;
const LONGEST_TIMEOUT: u64 = 60 * SECOND;

/// How the window of a [`Sender`] changes now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// It doubles in each round trip.
    SlowStart,
    /// It grows by one segment in each round trip.
    CongestionAvoidance,
    /// Lost segments are sent again.
    FastRecovery,
}

/// The end that sends segments with the numbers 0, 1, 2 and so on.
///
/// Ask [`next_segment`](Self::next_segment) until it returns `None`, and pass on what comes back.
/// If the time of [`deadline`](Self::deadline) is over, call [`on_timeout`](Self::on_timeout).
#[derive(Debug, Clone)]
pub struct Sender {
    /// How many segments there are to send.
    segments: u64,
    /// How many segments the receiver can keep.
    receiver_window: f64,
    /// The oldest segment without an answer. All before it have arrived.
    oldest: u64,
    /// The next segment to send. After a timeout, it goes back.
    next: u64,
    /// One more than the highest number that was ever sent.
    end: u64,
    /// Congestion window: how many segments may be on the way.
    window: f64,
    /// Below this window, the sender grows fast.
    threshold: f64,
    /// How often the receiver gave the same answer in a row.
    duplicates: u32,
    /// Whether a lost segment is being replaced, without a timeout.
    recovering: bool,
    /// Losses before this segment belong to one event, which only counts once.
    recover: u64,
    /// The oldest segment has to go out again now.
    resend: bool,
    /// A segment and the time when it was sent, to measure the round trip.
    timed: Option<(u64, u64)>,
    /// The average round trip, and how much it varies.
    round_trip: Option<(f64, f64)>,
    timeout: u64,
    deadline: Option<u64>,
}

impl Sender {
    /// A sender with this many segments, for a receiver that can keep `receiver_window` of them.
    #[must_use]
    pub fn new(segments: u64, receiver_window: u32) -> Self {
        Self {
            segments,
            receiver_window: f64::from(receiver_window.max(1)),
            oldest: 0,
            next: 0,
            end: 0,
            window: 1.0,
            threshold: f64::INFINITY,
            duplicates: 0,
            recovering: false,
            recover: 0,
            resend: false,
            timed: None,
            round_trip: None,
            timeout: SECOND,
            deadline: None,
        }
    }

    /// The number of a segment to send now, or `None` if the window is full or all is sent.
    pub fn next_segment(&mut self, now: u64) -> Option<u64> {
        let limit = self.oldest + self.window.min(self.receiver_window) as u64;
        let number = if self.resend {
            self.resend = false;
            self.oldest
        } else if self.next < self.segments.min(limit) {
            self.next += 1;
            self.next - 1
        } else {
            return None;
        };
        if number < self.end {
            // An answer could belong to the first or to the second copy, so it says nothing about
            // the round trip (Karn's algorithm).
            self.timed = None;
        } else {
            self.end = number + 1;
            self.timed.get_or_insert((number, now));
        }
        self.deadline.get_or_insert(now + self.timeout);
        Some(number)
    }

    /// The receiver has everything before `expected`.
    pub fn on_acknowledgment(&mut self, expected: u64, now: u64) {
        if expected > self.oldest {
            self.on_progress(expected, now);
        } else if expected == self.oldest && self.oldest < self.next {
            self.on_duplicate();
        }
    }

    fn on_progress(&mut self, expected: u64, now: u64) {
        let count = (expected - self.oldest) as f64;
        self.oldest = expected;
        self.next = self.next.max(expected);
        self.duplicates = 0;
        if let Some((segment, sent)) = self.timed
            && segment < expected
        {
            self.timed = None;
            self.measure(now - sent);
        }

        if self.recovering && expected < self.recover {
            // The answer stops at the next hole of the same window.
            self.resend = true;
            self.window = (self.window - count + 1.0).max(1.0);
        } else if self.recovering {
            self.recovering = false;
            self.window = self.threshold;
        } else if self.window < self.threshold {
            // Slow start: one more for each answer, so the window doubles in each round trip.
            self.window += 1.0;
        } else {
            // Congestion avoidance: one more in each round trip.
            self.window += 1.0 / self.window;
        }
        if !self.recovering {
            // A window that the receiver does not allow says nothing about the network.
            self.window = self.window.min(self.receiver_window);
        }
        self.deadline = (self.oldest < self.next).then_some(now + self.timeout);
    }

    /// The receiver got a segment, but not the one that it is waiting for.
    fn on_duplicate(&mut self) {
        self.duplicates += 1;
        if self.recovering {
            // Another segment has left the network, so there is room for a new one.
            self.window += 1.0;
        } else if self.duplicates == 3 && self.oldest >= self.recover {
            // Fast retransmit. One or two equal answers may only mean that segments have changed
            // their order.
            self.threshold = (self.in_flight() as f64 / 2.0).max(2.0);
            self.window = self.threshold + 3.0;
            self.recovering = true;
            self.recover = self.end;
            self.resend = true;
        }
    }

    /// No answer came in time. Everything on the way counts as lost, and the window starts again
    /// at one segment.
    pub fn on_timeout(&mut self) {
        self.threshold = (self.in_flight() as f64 / 2.0).max(2.0);
        self.window = 1.0;
        self.next = self.oldest;
        self.recover = self.end;
        self.recovering = false;
        self.resend = false;
        self.duplicates = 0;
        self.timed = None;
        self.timeout = (2 * self.timeout).min(LONGEST_TIMEOUT);
        self.deadline = None;
    }

    /// Updates the timeout from one measured round trip: the average plus four times the usual
    /// distance from it.
    fn measure(&mut self, sample: u64) {
        let sample = sample as f64;
        let (average, variation) = match self.round_trip {
            None => (sample, sample / 2.0),
            Some((average, variation)) => (
                0.875 * average + 0.125 * sample,
                0.75 * variation + 0.25 * (average - sample).abs(),
            ),
        };
        self.round_trip = Some((average, variation));
        let timeout = (average + 4.0 * variation) as u64;
        self.timeout = timeout.clamp(SHORTEST_TIMEOUT, LONGEST_TIMEOUT);
    }

    /// When to call [`on_timeout`](Self::on_timeout), if no answer changes that before.
    #[must_use]
    pub const fn deadline(&self) -> Option<u64> {
        self.deadline
    }

    /// How many segments are sent and not answered yet, as far as the sender knows.
    #[must_use]
    pub const fn in_flight(&self) -> u64 {
        self.next - self.oldest
    }

    /// The congestion window in segments.
    #[must_use]
    pub const fn window(&self) -> f64 {
        self.window
    }

    /// How the window changes now.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        if self.recovering {
            Phase::FastRecovery
        } else if self.window < self.threshold {
            Phase::SlowStart
        } else {
            Phase::CongestionAvoidance
        }
    }

    /// Whether every segment has arrived.
    #[must_use]
    pub const fn is_finished(&self) -> bool {
        self.oldest == self.segments
    }
}

/// The end that puts the segments back into order.
#[derive(Debug, Clone, Default)]
pub struct Receiver {
    expected: u64,
    /// Segments that came before their turn.
    early: BTreeSet<u64>,
}

impl Receiver {
    /// Takes a segment and returns the numbers that are now complete and in order. Each number
    /// comes out exactly once, no matter how often the segment arrives.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::networks::tcp::Receiver;
    ///
    /// let mut receiver = Receiver::default();
    /// assert_eq!(receiver.on_segment(0), 0..1);
    /// assert_eq!(receiver.on_segment(2), 1..1); // 1 is missing, so 2 has to wait
    /// assert_eq!(receiver.on_segment(1), 1..3);
    /// ```
    pub fn on_segment(&mut self, number: u64) -> Range<u64> {
        let start = self.expected;
        if number >= start {
            self.early.insert(number);
        }
        while self.early.first() == Some(&self.expected) {
            self.early.pop_first();
            self.expected += 1;
        }
        start..self.expected
    }

    /// The number to send back: the first segment that is still missing.
    #[must_use]
    pub const fn expected(&self) -> u64 {
        self.expected
    }
}

/// One sender of a [`Simulation`].
#[derive(Debug, Clone, Copy)]
pub struct Flow {
    /// When it starts.
    pub start: u64,
    /// How long a segment is on the way after the link, and the answer on the way back.
    pub delay: u64,
    /// How many segments it wants to send.
    pub segments: u64,
}

/// A link that all senders share, with a queue in front of it.
#[derive(Debug, Clone, Copy)]
pub struct Link {
    /// Time for one segment, which sets the speed.
    pub service: u64,
    /// How many segments fit into the queue, with the one that is being sent. More are dropped.
    pub queue: usize,
    /// Chance from 0 to 1 that a segment or an answer gets lost on the way.
    pub loss: f64,
    /// How many segments each receiver can keep.
    pub receiver_window: u32,
}

/// What happened to a segment or to an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// It got to the other end.
    Arrived,
    /// It disappeared on the way.
    Lost,
    /// The queue was full.
    Dropped,
}

/// One segment or one answer on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flight {
    /// Which sender it belongs to.
    pub flow: usize,
    /// Whether this is an answer of the receiver.
    pub is_answer: bool,
    /// The number of the segment, or the number that the receiver is waiting for.
    pub number: u64,
    /// Whether this segment was sent before.
    pub again: bool,
    /// When it started.
    pub start: u64,
    /// When it arrived or would have arrived.
    pub end: u64,
    /// How it ended.
    pub fate: Fate,
}

/// Why a sender changed its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// New segments have arrived.
    Progress,
    /// The same answer came again.
    Duplicate,
    /// The third equal answer in a row, so a segment is lost.
    FastRetransmit,
    /// No answer in time.
    Timeout,
}

/// What a sender knew after an event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    /// When it happened.
    pub time: u64,
    /// Which sender.
    pub flow: usize,
    /// What happened.
    pub cause: Cause,
    /// All segments before this one have arrived.
    pub oldest: u64,
    /// The next segment that was never sent.
    pub next: u64,
    /// The congestion window in segments.
    pub window: f64,
    /// How the window changes from here on.
    pub phase: Phase,
}

/// Everything that happened, for a picture or a test.
#[derive(Debug, Clone, Default)]
pub struct Record {
    /// All segments and answers, in the order in which they started.
    pub flights: Vec<Flight>,
    /// The windows of all senders.
    pub states: Vec<State>,
    /// Numbers that a receiver passed on in order, each with the sender it belongs to.
    pub deliveries: Vec<(usize, Range<u64>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Event {
    Start,
    Segment(u64),
    Answer(u64),
    Timer,
}

/// Both ends of a flow, and its next timer event.
#[derive(Debug, Clone)]
struct Pair {
    sender: Sender,
    receiver: Receiver,
    delay: u64,
    timer: u64,
}

/// Several senders that share one link, driven by a queue of events.
///
/// # Examples
///
/// ```
/// use algorithms::networks::tcp::{Flow, Link, SECOND, Simulation};
///
/// // 200 segments over a link with a round trip of 100 ms that loses 5 % of them.
/// let flow = Flow { start: 0, delay: SECOND / 20, segments: 200 };
/// let link = Link { service: 1000, queue: 50, loss: 0.05, receiver_window: 16 };
/// let mut simulation = Simulation::new(link, &[flow], 1);
/// simulation.run_until(60 * SECOND);
/// assert_eq!(simulation.delivered(0), 200);
/// ```
#[derive(Debug, Clone)]
pub struct Simulation {
    link: Link,
    pairs: Vec<Pair>,
    /// Time, order, flow and event. The order makes events at the same time come out as they went
    /// in.
    events: BinaryHeap<Reverse<(u64, u64, usize, Event)>>,
    order: u64,
    now: u64,
    /// When each segment in the queue will be gone.
    queue: VecDeque<u64>,
    random: Pcg32,
    /// What happened so far.
    pub record: Record,
}

impl Simulation {
    /// A link and its senders. The seed decides which segments get lost.
    #[must_use]
    pub fn new(link: Link, flows: &[Flow], seed: u64) -> Self {
        let mut new = Self {
            link,
            pairs: Vec::with_capacity(flows.len()),
            events: BinaryHeap::new(),
            order: 0,
            now: 0,
            queue: VecDeque::new(),
            random: Pcg32::new(seed),
            record: Record::default(),
        };
        for (i, flow) in flows.iter().enumerate() {
            new.pairs.push(Pair {
                sender: Sender::new(flow.segments, link.receiver_window),
                receiver: Receiver::default(),
                delay: flow.delay,
                timer: u64::MAX,
            });
            new.schedule(flow.start, i, Event::Start);
        }
        new
    }

    fn schedule(&mut self, time: u64, flow: usize, event: Event) {
        self.events.push(Reverse((time, self.order, flow, event)));
        self.order += 1;
    }

    /// Handles all events up to a time.
    pub fn run_until(&mut self, time: u64) {
        while let Some(&Reverse((at, _, flow, event))) = self.events.peek()
            && at <= time
        {
            self.events.pop();
            self.now = at;
            self.handle(flow, event);
        }
        self.now = self.now.max(time);
    }

    fn handle(&mut self, flow: usize, event: Event) {
        match event {
            Event::Start => {}
            Event::Segment(number) => return self.arrive(flow, number),
            Event::Answer(expected) => {
                let sender = &mut self.pairs[flow].sender;
                let (oldest, was_recovering) = (sender.oldest, sender.recovering);
                sender.on_acknowledgment(expected, self.now);
                let cause = if sender.oldest > oldest {
                    Cause::Progress
                } else if sender.recovering && !was_recovering {
                    Cause::FastRetransmit
                } else {
                    Cause::Duplicate
                };
                self.note(flow, cause);
            }
            Event::Timer => {
                let pair = &mut self.pairs[flow];
                if pair.timer != self.now {
                    return; // an earlier timer took its place
                }
                pair.timer = u64::MAX;
                if pair.sender.deadline.is_some_and(|time| time <= self.now) {
                    pair.sender.on_timeout();
                    self.note(flow, Cause::Timeout);
                }
            }
        }
        while let Some(number) = self.send_one(flow) {
            self.enter_link(flow, number);
        }
        // Most answers move the deadline. A new timer is only needed if it moves forward.
        let pair = &mut self.pairs[flow];
        if let Some(deadline) = pair.sender.deadline
            && deadline < pair.timer
        {
            pair.timer = deadline;
            self.schedule(deadline, flow, Event::Timer);
        }
    }

    fn note(&mut self, flow: usize, cause: Cause) {
        let sender = &self.pairs[flow].sender;
        self.record.states.push(State {
            time: self.now,
            flow,
            cause,
            oldest: sender.oldest,
            next: sender.end,
            window: sender.window,
            phase: sender.phase(),
        });
    }

    /// The next segment of a sender, and whether it was sent before.
    fn send_one(&mut self, flow: usize) -> Option<(u64, bool)> {
        let sender = &mut self.pairs[flow].sender;
        let end = sender.end;
        let number = sender.next_segment(self.now)?;
        Some((number, number < end))
    }

    /// A segment waits in the queue, goes through the link, and is then on the way for some time.
    fn enter_link(&mut self, flow: usize, (number, again): (u64, bool)) {
        while self.queue.front().is_some_and(|&gone| gone <= self.now) {
            self.queue.pop_front();
        }
        let free = self.queue.back().copied().unwrap_or(self.now);
        let end = free + self.link.service + self.pairs[flow].delay;
        let fate = if self.queue.len() >= self.link.queue {
            Fate::Dropped
        } else {
            self.queue.push_back(free + self.link.service);
            self.luck()
        };
        if fate == Fate::Arrived {
            self.schedule(end, flow, Event::Segment(number));
        }
        self.record.flights.push(Flight {
            flow,
            is_answer: false,
            number,
            again,
            start: self.now,
            end,
            fate,
        });
    }

    fn luck(&mut self) -> Fate {
        if self.random.unit() < self.link.loss {
            Fate::Lost
        } else {
            Fate::Arrived
        }
    }

    /// The receiver takes a segment and answers. The way back has no queue.
    fn arrive(&mut self, flow: usize, number: u64) {
        let pair = &mut self.pairs[flow];
        let complete = pair.receiver.on_segment(number);
        let expected = pair.receiver.expected();
        // No computer is exactly on time. Without this, senders on a perfect clock could always
        // meet the full queue in the same order, and one of them would lose every time.
        let late = u64::from(self.random.below(self.link.service.clamp(1, SECOND) as u32));
        let end = self.now + pair.delay + late;
        if !complete.is_empty() {
            self.record.deliveries.push((flow, complete));
        }
        let fate = self.luck();
        if fate == Fate::Arrived {
            self.schedule(end, flow, Event::Answer(expected));
        }
        self.record.flights.push(Flight {
            flow,
            is_answer: true,
            number: expected,
            again: false,
            start: self.now,
            end,
            fate,
        });
    }

    /// How many segments a receiver has passed on in order.
    ///
    /// # Panics
    ///
    /// If there is no such flow.
    #[must_use]
    pub fn delivered(&self, flow: usize) -> u64 {
        self.pairs[flow].receiver.expected()
    }

    /// Whether every sender knows that all of its segments have arrived.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.pairs.iter().all(|pair| pair.sender.is_finished())
    }

    /// How many segments are in the queue now.
    #[must_use]
    pub fn queue_length(&self) -> usize {
        self.queue.iter().filter(|&&gone| gone > self.now).count()
    }
}

/// How equal some shares are: 1 if all are the same, and 1/n if one of n gets everything.
///
/// Jain, Chiu and Hawe, *A Quantitative Measure of Fairness and Discrimination*, 1984.
#[must_use]
pub fn fairness(shares: &[f64]) -> f64 {
    let sum: f64 = shares.iter().sum();
    let squares: f64 = shares.iter().map(|share| share * share).sum();
    if squares == 0.0 {
        return 1.0;
    }
    sum * sum / (shares.len() as f64 * squares)
}
