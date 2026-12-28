//! Raft: several computers keep the same list, although some of them fail.
//!
//! One computer is the leader. It takes new values, sends them to the others, and counts a value as
//! committed when more than half of all computers have it. If the leader is silent for too long, the
//! others vote for a new one. Any two groups of more than half share at least one computer, so there
//! are never two leaders in one term, and a new leader always has every committed value. The answer
//! to a value needs one round trip.
//!
//! [`Node`] is a pure state machine: a message goes in and messages come out. It has no clock, no
//! threads and no sockets, so it works with any network. [`Cluster`] is a network in one computer
//! with delays, losses, failures and cuts, where the same seed always gives the same story.
//!
//! Two parts of the paper are missing here: snapshots, which keep the log short, and changes of the
//! members.
//!
//! Ongaro and Ousterhout, *In Search of an Understandable Consensus Algorithm*, 2014.

use crate::more_statistic::Pcg32;

/// A leader sends something to everyone at least this often. One tick is about a millisecond.
pub const HEARTBEAT: u32 = 50;
/// A follower waits at least this long before it starts an election, and up to twice as long. The
/// time is random, so that two of them seldom start together.
pub const ELECTION: u32 = 150;

/// One line of the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// The term of the leader that took the value.
    pub term: u64,
    /// What to agree on. This is a number here, and a command for a database in a real system.
    pub value: u32,
}

/// What a computer does at the moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Listens to the leader.
    Follower,
    /// Asks for votes.
    Candidate,
    /// Takes values and sends them to the others.
    Leader,
}

/// A message between two computers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Who sends it.
    pub from: usize,
    /// Who should get it.
    pub to: usize,
    /// The term of the sender. A computer that sees a higher term than its own takes it over.
    pub term: u64,
    /// The question or the answer.
    pub body: Body,
}

/// The four messages of Raft. Places in the log count from 1, and 0 means “before the start”.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// Please vote for me. My log ends here.
    RequestVote {
        /// How many entries the log has.
        last_index: usize,
        /// The term of the last one.
        last_term: u64,
    },
    /// The answer to a request for a vote.
    Vote {
        /// Whether it is a yes.
        granted: bool,
    },
    /// Put these entries into your log. Without entries, it only says that the leader is alive.
    Append {
        /// Place of the entry before the new ones.
        previous_index: usize,
        /// The term of that entry. If the follower has another one there, the logs differ.
        previous_term: u64,
        /// The new entries.
        entries: Vec<Entry>,
        /// How many entries are committed.
        commit: usize,
    },
    /// The answer to `Append`.
    Appended {
        /// Whether the previous entry was there.
        success: bool,
        /// If it was, both logs are the same up to here. If not, try again from here.
        last_index: usize,
    },
}

/// One computer.
///
/// Call [`tick`](Self::tick) once per millisecond and [`receive`](Self::receive) for each message,
/// and send the messages that they return. Before a real system sends them, it writes `term`,
/// `voted_for` and `log` to its disk.
///
/// # Examples
///
/// ```
/// use algorithms::distributed::raft::{Node, Role};
///
/// let mut nodes = [0, 1, 2].map(|id| Node::new(id, 3, id as u64));
/// let mut messages = Vec::new();
/// while nodes.iter().all(|node| node.role() != Role::Leader) {
///     for node in &mut nodes {
///         messages.extend(node.tick());
///     }
///     // A perfect network without delays.
///     while let Some(message) = messages.pop() {
///         messages.extend(nodes[message.to].receive(message));
///     }
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Node {
    id: usize,
    count: usize,

    // These three survive a crash.
    term: u64,
    voted_for: Option<usize>,
    log: Vec<Entry>,

    role: Role,
    /// How many entries are known to be committed.
    commit: usize,
    /// Ticks until this computer does something by itself.
    timer: u32,
    /// Who voted for this candidate.
    votes: Vec<bool>,
    /// For each follower, the place of the next entry to send.
    next: Vec<usize>,
    /// For each follower, how many entries are certainly the same as here.
    matched: Vec<usize>,
    random: Pcg32,
}

impl Node {
    /// Computer number `id` out of `count`, with an empty log. The seed should be different for each
    /// one.
    #[must_use]
    pub fn new(id: usize, count: usize, seed: u64) -> Self {
        let mut node = Self {
            id,
            count,
            term: 0,
            voted_for: None,
            log: Vec::new(),
            role: Role::Follower,
            commit: 0,
            timer: 0,
            votes: vec![false; count],
            next: vec![1; count],
            matched: vec![0; count],
            random: Pcg32::with_stream(seed, id as u64),
        };
        node.reset_timer();
        node
    }

    /// Starts again after a crash. Only the term, the vote and the log are left.
    pub fn restart(&mut self) {
        self.role = Role::Follower;
        self.commit = 0;
        self.reset_timer();
    }

    fn reset_timer(&mut self) {
        self.timer = ELECTION + self.random.below(ELECTION);
    }

    /// A millisecond is over. A leader may send a heartbeat, and the others may start an election.
    pub fn tick(&mut self) -> Vec<Message> {
        self.timer = self.timer.saturating_sub(1);
        match self.role {
            _ if self.timer > 0 => Vec::new(),
            Role::Leader => self.send_log(),
            Role::Follower | Role::Candidate => self.start_election(),
        }
    }

    fn start_election(&mut self) -> Vec<Message> {
        self.term += 1;
        self.role = Role::Candidate;
        self.voted_for = Some(self.id);
        self.votes.fill(false);
        self.votes[self.id] = true;
        self.reset_timer();
        if self.count == 1 {
            return self.become_leader();
        }
        let (last_index, last_term) = self.end_of_log();
        self.to_all_others(|_| Body::RequestVote {
            last_index,
            last_term,
        })
    }

    fn become_leader(&mut self) -> Vec<Message> {
        self.role = Role::Leader;
        self.next.fill(self.log.len() + 1);
        self.matched.fill(0);
        self.send_log()
    }

    /// Follows someone else. A new term also brings a new vote.
    fn become_follower(&mut self, term: u64) {
        if term > self.term {
            self.term = term;
            self.voted_for = None;
        }
        self.role = Role::Follower;
    }

    fn end_of_log(&self) -> (usize, u64) {
        (
            self.log.len(),
            self.log.last().map_or(0, |entry| entry.term),
        )
    }

    fn message(&self, to: usize, body: Body) -> Message {
        Message {
            from: self.id,
            to,
            term: self.term,
            body,
        }
    }

    fn to_all_others(&self, body: impl Fn(usize) -> Body) -> Vec<Message> {
        let others = (0..self.count).filter(|&other| other != self.id);
        others.map(|to| self.message(to, body(to))).collect()
    }

    /// Sends every follower what it is missing.
    fn send_log(&mut self) -> Vec<Message> {
        self.timer = HEARTBEAT;
        self.advance_commit(); // a leader without followers has nobody to wait for
        self.to_all_others(|to| self.missing_entries(to))
    }

    fn missing_entries(&self, to: usize) -> Body {
        let previous_index = self.next[to] - 1;
        Body::Append {
            previous_index,
            previous_term: self.term_at(previous_index),
            entries: self.log[previous_index..].to_vec(),
            commit: self.commit,
        }
    }

    /// The term of an entry, and 0 for the place before the first one.
    fn term_at(&self, index: usize) -> u64 {
        index.checked_sub(1).map_or(0, |i| self.log[i].term)
    }

    /// Gives a new value to the leader. It is safe only when it is committed, which takes a round trip.
    /// Returns `None` if this computer is not the leader.
    pub fn propose(&mut self, value: u32) -> Option<Vec<Message>> {
        if self.role != Role::Leader {
            return None;
        }
        let term = self.term;
        self.log.push(Entry { term, value });
        Some(self.send_log())
    }

    /// Takes a message and returns the answers.
    ///
    /// # Panics
    ///
    /// If `message.from` is not one of the computers.
    pub fn receive(&mut self, message: Message) -> Vec<Message> {
        let Message {
            from, term, body, ..
        } = message;
        if term > self.term {
            self.become_follower(term);
        }
        let is_current = term == self.term;
        match body {
            Body::RequestVote {
                last_index,
                last_term,
            } => {
                let granted = is_current && self.can_vote_for(from, last_index, last_term);
                if granted {
                    self.voted_for = Some(from);
                    self.reset_timer();
                }
                vec![self.message(from, Body::Vote { granted })]
            }
            Body::Vote { granted } => {
                if granted && is_current && self.role == Role::Candidate {
                    self.votes[from] = true;
                    let yes = self.votes.iter().filter(|&&vote| vote).count();
                    if 2 * yes > self.count {
                        return self.become_leader();
                    }
                }
                Vec::new()
            }
            Body::Append {
                previous_index,
                previous_term,
                entries,
                commit,
            } => {
                let body = if is_current {
                    self.become_follower(term);
                    self.reset_timer();
                    self.append(previous_index, previous_term, &entries, commit)
                } else {
                    // The answer has a higher term, so the old leader will notice and step down.
                    Body::Appended {
                        success: false,
                        last_index: 0,
                    }
                };
                vec![self.message(from, body)]
            }
            Body::Appended {
                success,
                last_index,
            } => {
                if !is_current || self.role != Role::Leader {
                    return Vec::new();
                }
                if success {
                    self.matched[from] = self.matched[from].max(last_index);
                    self.next[from] = self.matched[from] + 1;
                    self.advance_commit();
                    return Vec::new();
                }
                // Go back until both logs agree. An old answer must not go behind what is certain.
                let earlier = (self.next[from] - 1).min(last_index + 1);
                self.next[from] = earlier.max(self.matched[from] + 1);
                vec![self.message(from, self.missing_entries(from))]
            }
        }
    }

    /// One vote per term, and only for a computer whose log is not behind this one. The second rule
    /// keeps committed entries safe: a majority has them, so nobody without them can win.
    fn can_vote_for(&self, candidate: usize, last_index: usize, last_term: u64) -> bool {
        let is_free = self.voted_for.is_none_or(|other| other == candidate);
        let (own_index, own_term) = self.end_of_log();
        is_free && (last_term, last_index) >= (own_term, own_index)
    }

    /// Takes entries from the leader, if they fit to the own log.
    fn append(
        &mut self,
        previous_index: usize,
        previous_term: u64,
        entries: &[Entry],
        commit: usize,
    ) -> Body {
        if previous_index > self.log.len() || self.term_at(previous_index) != previous_term {
            return Body::Appended {
                success: false,
                last_index: self.log.len().min(previous_index - 1),
            };
        }
        for (index, &entry) in (previous_index..).zip(entries) {
            // Only cut the log where it really differs. The message may be old and shorter.
            if self
                .log
                .get(index)
                .is_some_and(|old| old.term != entry.term)
            {
                self.log.truncate(index);
            }
            if index == self.log.len() {
                self.log.push(entry);
            }
        }
        let last_index = previous_index + entries.len();
        self.commit = self.commit.max(commit.min(last_index));
        Body::Appended {
            success: true,
            last_index,
        }
    }

    /// Commits everything that more than half of the computers have.
    ///
    /// Only an entry of the own term counts directly, and it takes all older ones with it. An older
    /// entry alone could still be replaced, even if a majority has it (figure 8 of the paper).
    fn advance_commit(&mut self) {
        self.matched[self.id] = self.log.len();
        let mut sorted = self.matched.clone();
        sorted.sort_unstable();
        let index = sorted[(self.count - 1) / 2];
        if index > self.commit && self.term_at(index) == self.term {
            self.commit = index;
        }
    }

    /// The number of the term, which goes up with every election.
    #[must_use]
    pub const fn term(&self) -> u64 {
        self.term
    }

    /// What this computer does.
    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }

    /// Who got the vote of this computer in this term.
    #[must_use]
    pub const fn voted_for(&self) -> Option<usize> {
        self.voted_for
    }

    /// All entries. The ones after [`committed`](Self::committed) may still disappear.
    #[must_use]
    pub fn log(&self) -> &[Entry] {
        &self.log
    }

    /// The entries that will never change again.
    #[must_use]
    pub fn committed(&self) -> &[Entry] {
        &self.log[..self.commit]
    }

    /// Ticks until the next heartbeat or election.
    #[must_use]
    pub const fn timer(&self) -> u32 {
        self.timer
    }
}

/// A message on its way through a [`Cluster`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Travel {
    /// What is on the way.
    pub message: Message,
    /// The tick when it was sent.
    pub sent: u64,
    /// The tick when it arrives.
    pub arrives: u64,
    /// It will never arrive, because the network loses it.
    pub is_lost: bool,
}

/// Several computers and an unreliable network between them.
#[derive(Debug, Clone)]
pub struct Cluster {
    nodes: Vec<Node>,
    is_running: Vec<bool>,
    /// Computers with the same number can talk to each other.
    side: Vec<u32>,
    travels: Vec<Travel>,
    now: u64,
    random: Pcg32,
    /// How many ticks a message takes, from the first number up to twice as many.
    pub delay: u32,
    /// Chance from 0 to 1 that a message gets lost.
    pub loss: f64,
}

impl Cluster {
    /// Computers that all run and can reach each other.
    #[must_use]
    pub fn new(count: usize, seed: u64) -> Self {
        Self {
            nodes: (0..count).map(|id| Node::new(id, count, seed)).collect(),
            is_running: vec![true; count],
            side: vec![0; count],
            travels: Vec::new(),
            now: 0,
            random: Pcg32::with_stream(seed, u64::MAX),
            delay: 5,
            loss: 0.0,
        }
    }

    /// One millisecond: messages arrive, and the clocks of all computers go on.
    pub fn step(&mut self) {
        self.now += 1;
        let mut i = 0;
        while i < self.travels.len() {
            if self.travels[i].arrives > self.now {
                i += 1;
                continue;
            }
            let Travel {
                message, is_lost, ..
            } = self.travels.swap_remove(i);
            let Message { from, to, .. } = message;
            if !is_lost && self.is_running[to] && self.side[from] == self.side[to] {
                let answers = self.nodes[to].receive(message);
                self.send(answers);
            }
        }
        for id in 0..self.nodes.len() {
            if self.is_running[id] {
                let messages = self.nodes[id].tick();
                self.send(messages);
            }
        }
    }

    fn send(&mut self, messages: Vec<Message>) {
        for message in messages {
            let delay = self.delay + self.random.below(self.delay.max(1));
            self.travels.push(Travel {
                message,
                sent: self.now,
                arrives: self.now + u64::from(delay.max(1)),
                is_lost: self.random.unit() < self.loss,
            });
        }
    }

    /// Gives a value to the leader with the highest term, and returns its number. Returns `None` if
    /// there is no leader.
    pub fn propose(&mut self, value: u32) -> Option<usize> {
        let leader = self.leader()?;
        self.propose_to(leader, value).then_some(leader)
    }

    /// Gives a value to one computer, and returns whether it took it. Only a running leader does.
    pub fn propose_to(&mut self, id: usize, value: u32) -> bool {
        let messages = if self.is_running[id] {
            self.nodes[id].propose(value)
        } else {
            None
        };
        let took_it = messages.is_some();
        self.send(messages.unwrap_or_default());
        took_it
    }

    /// The running leader with the highest term. An old one may not know yet that it was replaced.
    #[must_use]
    pub fn leader(&self) -> Option<usize> {
        let leaders = (0..self.nodes.len())
            .filter(|&id| self.is_running[id] && self.nodes[id].role() == Role::Leader);
        leaders.max_by_key(|&id| self.nodes[id].term())
    }

    /// Stops a computer, or starts it again with what it has on its disk.
    pub fn set_running(&mut self, id: usize, is_running: bool) {
        if is_running && !self.is_running[id] {
            self.nodes[id].restart();
        }
        self.is_running[id] = is_running;
    }

    /// Whether a computer runs.
    #[must_use]
    pub fn is_running(&self, id: usize) -> bool {
        self.is_running[id]
    }

    /// Cuts the network. Only computers with the same number can reach each other.
    ///
    /// # Panics
    ///
    /// If there is not one number for each computer.
    pub fn split(&mut self, side: &[u32]) {
        self.side.copy_from_slice(side);
    }

    /// The computers.
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The messages that are on their way.
    #[must_use]
    pub fn travels(&self) -> &[Travel] {
        &self.travels
    }

    /// Milliseconds since the start.
    #[must_use]
    pub const fn now(&self) -> u64 {
        self.now
    }
}
