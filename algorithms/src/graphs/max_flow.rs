//! How much fits through a net of pipes, and which pipes are the bottleneck.
//!
//! The search sends water along a way that still has room, again and again. The trick is that it
//! may also send water *back* through a pipe, which means that less goes forward there. So an early
//! mistake is never final. When no way is left, the pipes that are full between the reached and the
//! other places form the *smallest cut*: nobody can send more than what fits through these.
//!
//! The same cut takes an object out of a picture, see [`cut_out`]. Neighbors with a similar color
//! are connected by a wide pipe, so the cheapest cut runs along an edge of the picture.
//!
//! Sources: L. R. Ford and D. R. Fulkerson, *Maximal Flow through a Network*, 1956; E. A. Dinic,
//! *Algorithm for Solution of a Problem of Maximum Flow in Networks with Power Estimation*, 1970;
//! Y. Boykov and M.-P. Jolly, *Interactive Graph Cuts*, 2001.

use std::collections::VecDeque;

/// One direction of a pipe. The other direction has the number with the last bit turned around.
#[derive(Debug, Clone, Copy)]
struct Way {
    to: usize,
    room: f64,
}

/// Pipes between places.
#[derive(Debug, Clone, Default)]
pub struct Net {
    ways: Vec<Way>,
    at_place: Vec<Vec<usize>>,
    widest: f64,
}

/// Some water on its way through the net.
#[derive(Debug, Clone, PartialEq)]
pub struct Push {
    /// The pipes on the way, and whether it goes through them forward.
    pub pipes: Vec<(usize, bool)>,
    /// How much it is.
    pub amount: f64,
}

/// What [`Net::flow`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    /// How much goes from the source to the drain.
    pub total: f64,
    /// How much goes through each pipe. If it goes backward, the number is negative.
    pub amounts: Vec<f64>,
    /// How the search got there.
    pub pushes: Vec<Push>,
    /// Whether a place is on the side of the source. The full pipes from this side to the other one
    /// are the smallest cut.
    pub near_source: Vec<bool>,
}

impl Net {
    /// Places without any pipe.
    #[must_use]
    pub fn new(places: usize) -> Self {
        Self {
            ways: Vec::new(),
            at_place: vec![Vec::new(); places],
            widest: 0.0,
        }
    }

    /// Adds a pipe and returns its number.
    ///
    /// # Panics
    ///
    /// If one of the places does not exist, or if the width is negative, infinite or not a number.
    pub fn pipe(&mut self, from: usize, to: usize, width: f64) -> usize {
        self.pipe_both(from, to, [width, 0.0])
    }

    /// Adds a pipe that has a width for each direction, and returns its number. See [`Net::pipe`].
    pub fn pipe_both(&mut self, from: usize, to: usize, widths: [f64; 2]) -> usize {
        assert!(from.max(to) < self.at_place.len(), "both places must exist");
        assert!(
            widths.iter().all(|w| w.is_finite() && *w >= 0.0),
            "the width of a pipe must be a positive number"
        );
        let number = self.ways.len();
        for (place, to, room) in [(from, to, widths[0]), (to, from, widths[1])] {
            self.at_place[place].push(self.ways.len());
            self.ways.push(Way { to, room });
            self.widest = self.widest.max(room);
        }
        number / 2
    }

    /// Sends as much as possible from one place to another, with Dinic's algorithm.
    ///
    /// ```
    /// use algorithms::graphs::max_flow::Net;
    ///
    /// let mut net = Net::new(4);
    /// net.pipe(0, 1, 3.0);
    /// net.pipe(0, 2, 2.0);
    /// net.pipe(1, 2, 5.0);
    /// net.pipe(1, 3, 1.0);
    /// net.pipe(2, 3, 9.0);
    /// let flow = net.flow(0, 3);
    /// assert_eq!(flow.total, 5.0);
    /// // The pipes at the source are the bottleneck.
    /// assert_eq!(flow.near_source, [true, false, false, false]);
    /// ```
    ///
    /// # Panics
    ///
    /// If the source and the drain are the same place, or if one of them does not exist.
    #[must_use]
    pub fn flow(&self, source: usize, drain: usize) -> Flow {
        assert!(source != drain, "source and drain must be different");
        assert!(
            source.max(drain) < self.at_place.len(),
            "both places must exist"
        );
        let mut ways = self.ways.clone();
        // Rounding may leave a tiny bit of room in a pipe that is really full.
        let least = 1e-12 * self.widest;
        let mut pushes = Vec::new();
        loop {
            let steps = self.steps_from(&ways, source, least);
            if steps[drain] == usize::MAX {
                let amounts = pushes.iter().map(|push: &Push| push.amount);
                return Flow {
                    total: amounts.sum(),
                    amounts: (0..ways.len() / 2)
                        .map(|pipe| self.ways[2 * pipe].room - ways[2 * pipe].room)
                        .collect(),
                    near_source: steps.iter().map(|&s| s != usize::MAX).collect(),
                    pushes,
                };
            }
            // Only go to places that are one step farther. Ways that ended nowhere are not tried
            // again in this round.
            let mut tried = vec![0; steps.len()];
            let mut path: Vec<usize> = Vec::new();
            loop {
                let at = path.last().map_or(source, |&way| ways[way].to);
                if at == drain {
                    let amount = path
                        .iter()
                        .fold(f64::INFINITY, |least, &w| least.min(ways[w].room));
                    for &way in &path {
                        ways[way].room -= amount;
                        ways[way ^ 1].room += amount;
                    }
                    pushes.push(Push {
                        pipes: path.iter().map(|&way| (way / 2, way % 2 == 0)).collect(),
                        amount,
                    });
                    // Go back to the first pipe that is full now.
                    let full = path.iter().position(|&way| ways[way].room <= least);
                    path.truncate(full.unwrap_or(0));
                } else if let Some(&way) = self.at_place[at].get(tried[at]) {
                    if ways[way].room > least && steps[ways[way].to] == steps[at] + 1 {
                        path.push(way);
                    } else {
                        tried[at] += 1;
                    }
                } else if let Some(way) = path.pop() {
                    tried[ways[way ^ 1].to] += 1;
                } else {
                    break;
                }
            }
        }
    }

    /// How many pipes with room are between the source and each place.
    fn steps_from(&self, ways: &[Way], source: usize, least: f64) -> Vec<usize> {
        let mut steps = vec![usize::MAX; self.at_place.len()];
        steps[source] = 0;
        let mut open = VecDeque::from([source]);
        while let Some(at) = open.pop_front() {
            for &way in &self.at_place[at] {
                let to = ways[way].to;
                if ways[way].room > least && steps[to] == usize::MAX {
                    steps[to] = steps[at] + 1;
                    open.push_back(to);
                }
            }
        }
        steps
    }
}

/// What somebody painted on a picture to say what belongs to the object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    /// Nothing is known here.
    Unknown,
    /// This is a part of the object.
    Object,
    /// This is a part of the background.
    Background,
}

/// Number of steps from black to white in which [`cut_out`] counts the hints.
const LEVELS: usize = 16;

fn level(value: f64) -> usize {
    ((value.clamp(0.0, 1.0) * LEVELS as f64) as usize).min(LEVELS - 1)
}

/// How surprising each brightness would be in a part, from 0 to 1. A brightness that is common in
/// the hints is no surprise. Nothing is known without a hint.
fn surprise(picture: &[f64], hints: &[Hint], part: Hint) -> Option<[f64; LEVELS]> {
    /// Anything that is rarer than this is a full surprise.
    const RARE: f64 = 0.01;
    let mut share = [0.0; LEVELS];
    for (&value, _) in picture.iter().zip(hints).filter(|(_, hint)| **hint == part) {
        // A bit goes to the neighbors, because a few hints do not show each brightness.
        let at = level(value);
        share[at.saturating_sub(1)] += 0.25;
        share[at] += 0.5;
        share[(at + 1).min(LEVELS - 1)] += 0.25;
    }
    let sum: f64 = share.iter().sum();
    (sum > 0.0).then(|| share.map(|count| (count / sum).clamp(RARE, 1.0).ln() / RARE.ln()))
}

/// Takes an object out of a gray picture, in which 0 is black and 1 is white. Returns for each
/// pixel whether it belongs to the object.
///
/// `smooth` says how much a border costs. With 0, each pixel decides for itself.
///
/// # Panics
///
/// If the hints do not fit the picture, or if the pixels do not fill whole rows.
#[must_use]
pub fn cut_out(picture: &[f64], width: usize, hints: &[Hint], smooth: f64) -> Vec<bool> {
    assert_eq!(picture.len(), hints.len(), "each pixel needs a hint");
    assert!(
        width > 0 && picture.len().is_multiple_of(width),
        "the rows must be complete"
    );
    let (Some(object), Some(background)) = (
        surprise(picture, hints, Hint::Object),
        surprise(picture, hints, Hint::Background),
    ) else {
        return hints.iter().map(|&hint| hint == Hint::Object).collect();
    };
    // Neighbors that differ by much more than usual are on two sides of an edge.
    let neighbors = |i: usize| {
        let right = (!(i + 1).is_multiple_of(width)).then_some(i + 1);
        let below = (i + width < picture.len()).then_some(i + width);
        right.into_iter().chain(below)
    };
    let pairs: Vec<_> = (0..picture.len())
        .flat_map(|i| neighbors(i).map(move |j| (i, j)))
        .collect();
    let step = |&(i, j): &(usize, usize)| (picture[i] - picture[j]).powi(2);
    let usual = pairs.iter().map(step).sum::<f64>() / pairs.len().max(1) as f64;
    // Wider than all that a pixel could ever gain, so nobody cuts through what is painted.
    let certain = 4.0 * smooth + 2.0;
    let (source, drain) = (picture.len(), picture.len() + 1);
    let mut net = Net::new(picture.len() + 2);
    for (i, (&value, &hint)) in picture.iter().zip(hints).enumerate() {
        let (to_object, to_background) = match hint {
            Hint::Object => (certain, 0.0),
            Hint::Background => (0.0, certain),
            Hint::Unknown => (background[level(value)], object[level(value)]),
        };
        net.pipe(source, i, to_object);
        net.pipe(i, drain, to_background);
    }
    for pair in &pairs {
        let alike = smooth * (-step(pair) / (2.0 * usual).max(1e-12)).exp();
        net.pipe_both(pair.0, pair.1, [alike; 2]);
    }
    let mut side = net.flow(source, drain).near_source;
    side.truncate(picture.len());
    side
}
