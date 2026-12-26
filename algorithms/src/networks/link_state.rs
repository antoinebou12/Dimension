//! Link state routing: every router gets a map of the whole network and finds the ways by itself.
//!
//! A router only says something when one of its own links changes. The announcement floods the
//! network: everyone who sees it for the first time passes it on. So after a few rounds all routers
//! have the same map, and each one runs the algorithm of Dijkstra on it. This needs more memory and
//! more work per router than [distance vectors](super::distance_vector), but bad news travels as
//! fast as good news. OSPF works this way.
//!
//! Moy, *OSPF Version 2*, RFC 2328, 1998.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::rc::Rc;

/// What a router says about its own links.
#[derive(Debug)]
struct Announcement {
    origin: usize,
    /// Goes up with every change, so that old news never replaces new news.
    sequence: u32,
    /// Neighbor and cost.
    links: Vec<(usize, u32)>,
}

/// An announcement on its way over one link.
#[derive(Debug, Clone)]
struct Message {
    from: usize,
    to: usize,
    announcement: Rc<Announcement>,
}

/// A network of routers that flood announcements in rounds.
///
/// # Examples
///
/// ```
/// use algorithms::networks::link_state::LinkState;
///
/// // Three routers in a line: 0 – 1 – 2.
/// let mut network = LinkState::new(3);
/// network.set_link(0, 1, 1);
/// network.set_link(1, 2, 1);
/// while !network.is_settled() {
///     network.round();
/// }
/// // From 0 to 2, the distance is 2 and the next hop is 1.
/// assert_eq!(network.routes(0)[2], Some((2, 1)));
/// ```
#[derive(Debug, Clone)]
pub struct LinkState {
    routers: usize,
    /// The real links of each router, which only the router itself can see.
    links: Vec<Vec<(usize, u32)>>,
    /// The map of each router: the newest announcement of every router. One row per router.
    maps: Vec<Option<Rc<Announcement>>>,
    /// Messages that arrive in the next round.
    waiting: Vec<Message>,
}

impl LinkState {
    /// Routers without links.
    #[must_use]
    pub fn new(routers: usize) -> Self {
        Self {
            routers,
            links: vec![Vec::new(); routers],
            maps: vec![None; routers * routers],
            waiting: Vec::new(),
        }
    }

    /// Builds, changes or cuts the link between two routers. A cost of 0 cuts it.
    ///
    /// # Panics
    ///
    /// If a router does not exist.
    pub fn set_link(&mut self, a: usize, b: usize, cost: u32) {
        let was_linked = self.links[a].iter().any(|&(neighbor, _)| neighbor == b);
        for (router, neighbor) in [(a, b), (b, a)] {
            self.links[router].retain(|&(other, _)| other != neighbor);
            if cost > 0 {
                self.links[router].push((neighbor, cost));
            }
        }
        if cost > 0 && !was_linked {
            // The two sides may come from different networks, so each one sends its whole map.
            self.send_map(a, b);
            self.send_map(b, a);
        }
        self.announce(a);
        self.announce(b);
    }

    fn send_map(&mut self, from: usize, to: usize) {
        for announcement in self.maps[from * self.routers..][..self.routers]
            .iter()
            .flatten()
        {
            self.waiting.push(Message {
                from,
                to,
                announcement: Rc::clone(announcement),
            });
        }
    }

    fn announce(&mut self, router: usize) {
        let own = &self.maps[router * self.routers + router];
        let announcement = Rc::new(Announcement {
            origin: router,
            sequence: own.as_ref().map_or(0, |old| old.sequence + 1),
            links: self.links[router].clone(),
        });
        self.learn(router, router, announcement);
    }

    /// Puts an announcement on the map of a router. If it is new, it goes on to all neighbors
    /// except the one that it came from.
    fn learn(&mut self, router: usize, from: usize, announcement: Rc<Announcement>) {
        let known = &mut self.maps[router * self.routers + announcement.origin];
        if matches!(known, Some(old) if old.sequence >= announcement.sequence) {
            return;
        }
        for &(neighbor, _) in &self.links[router] {
            if neighbor != from {
                self.waiting.push(Message {
                    from: router,
                    to: neighbor,
                    announcement: Rc::clone(&announcement),
                });
            }
        }
        *known = Some(announcement);
    }

    /// Whether no message is on its way, so that all routers that can reach each other agree.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.waiting.is_empty()
    }

    /// Delivers all messages that are on their way, and returns how many there were.
    pub fn round(&mut self) -> usize {
        let messages = std::mem::take(&mut self.waiting);
        let count = messages.len();
        for message in messages {
            let mut links = self.links[message.from].iter();
            // A message on a link that was cut is lost.
            if links.any(|&(neighbor, _)| neighbor == message.to) {
                self.learn(message.to, message.from, message.announcement);
            }
        }
        count
    }

    /// Distance and next hop to every router, computed with the map of `from`. The entry is `None`
    /// if there is no way on this map.
    ///
    /// This is the algorithm of Dijkstra: always go on from the closest router that is not finished
    /// yet. With m links it takes O(m log m).
    ///
    /// # Panics
    ///
    /// If the router does not exist.
    #[must_use]
    pub fn routes(&self, from: usize) -> Vec<Option<(u32, usize)>> {
        let map = &self.maps[from * self.routers..][..self.routers];
        let links_of = |router: usize| map[router].as_ref().map_or(&[][..], |a| &a.links);
        let mut routes = vec![None; self.routers];
        // Distance, router, and the first hop on the way to it.
        let mut waiting = BinaryHeap::from([Reverse((0, from, from))]);
        while let Some(Reverse((distance, router, first_hop))) = waiting.pop() {
            if routes[router].is_some() {
                continue;
            }
            routes[router] = Some((distance, first_hop));
            for &(neighbor, cost) in links_of(router) {
                // Both ends have to know the link. A router that lost its power cannot tell.
                let both_ways = links_of(neighbor).iter().any(|&(other, _)| other == router);
                if both_ways && routes[neighbor].is_none() {
                    let hop = if router == from { neighbor } else { first_hop };
                    waiting.push(Reverse((distance + cost, neighbor, hop)));
                }
            }
        }
        routes
    }
}
