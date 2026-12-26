//! Distance vector routing: every router tells its neighbors how far it is to everywhere.
//!
//! A router believes its neighbors, adds the cost of the link, and takes the shortest offer. This
//! is the algorithm of Bellman and Ford, spread over many computers, and nobody ever sees the whole
//! network. Good news travels one link per round. Bad news can travel slowly: after a cut, two
//! routers may believe each other's old routes and count up, step by step, until they reach a
//! number that means “too far”. RIP works this way and gives up at 16.
//!
//! Hedrick, *Routing Information Protocol*, RFC 1058, 1988.

/// No next hop.
const NONE: usize = usize::MAX;

/// A network of routers that exchange their distances in rounds.
///
/// # Examples
///
/// ```
/// use algorithms::networks::distance_vector::DistanceVector;
///
/// // Three routers in a line: 0 – 1 – 2.
/// let mut network = DistanceVector::new(3, 16, false);
/// network.set_link(0, 1, 1);
/// network.set_link(1, 2, 1);
/// while !network.is_settled() {
///     network.round();
/// }
/// // From 0 to 2, the distance is 2 and the next hop is 1.
/// assert_eq!(network.route(0, 2), Some((2, 1)));
/// ```
#[derive(Debug, Clone)]
pub struct DistanceVector {
    routers: usize,
    infinity: u32,
    poisoned_reverse: bool,
    /// Cost of the link between two routers, or 0 if there is none. One row per router.
    links: Vec<u32>,
    /// Distance and next hop to each destination. One row per router, as in the vectors that the
    /// routers send.
    table: Vec<(u32, usize)>,
    /// The table of the round before.
    before: Vec<(u32, usize)>,
    /// Which routers have news for their neighbors.
    has_news: Vec<bool>,
    settled: bool,
}

impl DistanceVector {
    /// Routers without links. A distance of `infinity` or more means that there is no way.
    ///
    /// With `poisoned_reverse`, a router tells the neighbor that it uses for a destination that the
    /// destination is out of reach. So two neighbors never send a packet back and forth, but a
    /// circle of three routers can still fool itself.
    #[must_use]
    pub fn new(routers: usize, infinity: u32, poisoned_reverse: bool) -> Self {
        let mut table = vec![(infinity, NONE); routers * routers];
        for router in 0..routers {
            table[router * routers + router] = (0, router);
        }
        Self {
            routers,
            infinity,
            poisoned_reverse,
            links: vec![0; routers * routers],
            before: table.clone(),
            table,
            has_news: vec![false; routers],
            settled: true,
        }
    }

    /// Builds, changes or cuts the link between two routers. A cost of 0 cuts it.
    ///
    /// # Panics
    ///
    /// If a router does not exist.
    pub fn set_link(&mut self, a: usize, b: usize, cost: u32) {
        assert!(a < self.routers && b < self.routers, "no such router");
        self.links[a * self.routers + b] = cost;
        self.links[b * self.routers + a] = cost;
        if cost > 0 {
            // The new neighbor does not know anything yet.
            self.has_news[a] = true;
            self.has_news[b] = true;
        }
        self.settled = false;
    }

    /// Whether no table changed in the last round, so that all routers agree.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.settled
    }

    /// One round: routers with news send their table to all neighbors, and then every router picks
    /// its best routes again. Returns the number of messages. The work is one step for each link
    /// and destination.
    pub fn round(&mut self) -> usize {
        let n = self.routers;
        let degree = |router: usize| {
            let row = &self.links[router * n..][..n];
            row.iter().filter(|&&cost| cost > 0).count()
        };
        let messages = (0..n).filter(|&r| self.has_news[r]).map(degree).sum();

        std::mem::swap(&mut self.table, &mut self.before);
        self.settled = true;
        for router in 0..n {
            self.has_news[router] = false;
            for destination in 0..n {
                let at = router * n + destination;
                self.table[at] = self.best_offer(router, destination);
                if self.table[at] != self.before[at] {
                    self.has_news[router] = true;
                    self.settled = false;
                }
            }
        }
        messages
    }

    /// Compares what the neighbors said in the round before.
    fn best_offer(&self, router: usize, destination: usize) -> (u32, usize) {
        let n = self.routers;
        if router == destination {
            return (0, router);
        }
        let (_, current) = self.before[router * n + destination];
        let mut best = (self.infinity, NONE);
        for neighbor in 0..n {
            let cost = self.links[router * n + neighbor];
            if cost == 0 {
                continue;
            }
            let (distance, next_hop) = self.before[neighbor * n + destination];
            if self.poisoned_reverse && next_hop == router {
                continue;
            }
            let through = cost.saturating_add(distance);
            // If two ways are equal, stay with the one in use.
            let is_better = through < best.0 || (through == best.0 && neighbor == current);
            if is_better && through < self.infinity {
                best = (through, neighbor);
            }
        }
        best
    }

    /// Distance and next hop from one router to another, or `None` if it does not know a way.
    ///
    /// # Panics
    ///
    /// If a router does not exist.
    #[must_use]
    pub fn route(&self, from: usize, to: usize) -> Option<(u32, usize)> {
        assert!(to < self.routers, "no such router");
        let (distance, next_hop) = self.table[from * self.routers + to];
        (next_hop != NONE).then_some((distance, next_hop))
    }
}
