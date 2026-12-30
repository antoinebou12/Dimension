//! Groups of friends in a network, without knowing how many there are: the Louvain method.
//!
//! In a good group, there are more links than chance would give. The *modularity* measures that:
//! the share of all links that stay inside of a group, minus the share that would stay inside if
//! the same links were thrown in at random.
//!
//! At first, everybody is alone. Then each place moves to the neighbor group that raises the
//! modularity most, until nobody wants to move. Now each group becomes a single place, and it all
//! starts again. This is fast even for millions of places, but it finds a good answer and not
//! always the best one.
//!
//! Source: V. D. Blondel, J.-L. Guillaume, R. Lambiotte and E. Lefebvre, *Fast Unfolding of
//! Communities in Large Networks*, 2008.

use super::{Graph, Link};
use crate::statistic::Pcg32;
use std::collections::BTreeMap;

/// How much better the groups are than chance. It is at most 1, and 0 for one large group.
///
/// Each link has to be there in both directions. `sharpness` is usually 1. More gives smaller
/// groups.
///
/// ```
/// use algorithms::graphs::{Graph, communities::modularity};
///
/// // Two pairs of friends who do not know each other.
/// let mut graph = Graph::new(4);
/// graph.add_both(0, 1, 1.0);
/// graph.add_both(2, 3, 1.0);
/// assert_eq!(modularity(&graph, &[0, 0, 1, 1], 1.0), 0.5);
/// assert_eq!(modularity(&graph, &[0, 0, 0, 0], 1.0), 0.0);
/// ```
///
/// # Panics
///
/// If not every place has a group.
#[must_use]
pub fn modularity(graph: &Graph, groups: &[usize], sharpness: f64) -> f64 {
    assert_eq!(graph.len(), groups.len(), "each place needs a group");
    let mut inside = 0.0;
    let mut all = 0.0;
    let mut total = BTreeMap::<usize, f64>::new();
    for place in 0..graph.len() {
        for link in graph.links(place) {
            all += link.weight;
            *total.entry(groups[place]).or_default() += link.weight;
            if groups[place] == groups[link.to] {
                inside += link.weight;
            }
        }
    }
    if all == 0.0 {
        return 0.0;
    }
    let chance: f64 = total.values().map(|t| (t / all).powi(2)).sum();
    inside / all - sharpness * chance
}

/// Finds groups. Returns the group of each place, counted from 0. See [`modularity`].
#[must_use]
pub fn louvain(graph: &Graph, sharpness: f64) -> Vec<usize> {
    louvain_watched(graph, sharpness, |_| {})
}

/// Like [`louvain`], and shows the groups of all places after each move.
pub fn louvain_watched(
    graph: &Graph,
    sharpness: f64,
    mut watch: impl FnMut(&[usize]),
) -> Vec<usize> {
    let mut groups: Vec<usize> = (0..graph.len()).collect();
    let mut small = graph.clone();
    loop {
        // `groups` leads to a place of the small graph, and `moved` from there to its new group.
        let before = groups.clone();
        let moved = move_all(&small, sharpness, |moved| {
            let now: Vec<_> = before.iter().map(|&place| moved[place]).collect();
            watch(&now);
        });
        let (moved, count) = count_up(&moved);
        for group in &mut groups {
            *group = moved[*group];
        }
        if count == small.len() {
            return groups;
        }
        small = fold(&small, &moved, count);
    }
}

/// Lets each place move to the best group around it, until nobody moves.
fn move_all(graph: &Graph, sharpness: f64, mut watch: impl FnMut(&[usize])) -> Vec<usize> {
    let strength = |place: usize| graph.links(place).iter().map(|l| l.weight).sum::<f64>();
    let strengths: Vec<f64> = (0..graph.len()).map(strength).collect();
    let all: f64 = strengths.iter().sum();
    let mut groups: Vec<usize> = (0..graph.len()).collect();
    let mut totals = strengths.clone();
    loop {
        let mut changed = false;
        for place in 0..graph.len() {
            let old = groups[place];
            let mut links = BTreeMap::from([(old, 0.0)]);
            for link in graph.links(place).iter().filter(|link| link.to != place) {
                *links.entry(groups[link.to]).or_default() += link.weight;
            }
            totals[old] -= strengths[place];
            let gain =
                |group: usize| links[&group] - sharpness * totals[group] * strengths[place] / all;
            let mut best = old;
            for &group in links.keys() {
                // Only a real gain counts. Rounding could let places move in circles.
                if gain(group) > gain(best) + 1e-12 * all {
                    best = group;
                }
            }
            totals[best] += strengths[place];
            if best != old {
                groups[place] = best;
                changed = true;
                watch(&groups);
            }
        }
        if !changed {
            return groups;
        }
    }
}

/// Gives the groups new numbers without gaps.
fn count_up(groups: &[usize]) -> (Vec<usize>, usize) {
    let mut names = BTreeMap::new();
    let numbers = groups
        .iter()
        .map(|group| {
            let next = names.len();
            *names.entry(*group).or_insert(next)
        })
        .collect();
    (numbers, names.len())
}

/// Makes a single place of each group. Links inside of a group become a link to itself.
fn fold(graph: &Graph, groups: &[usize], count: usize) -> Graph {
    let mut sums = vec![BTreeMap::<usize, f64>::new(); count];
    for place in 0..graph.len() {
        for link in graph.links(place) {
            *sums[groups[place]].entry(groups[link.to]).or_default() += link.weight;
        }
    }
    let links = sums.into_iter().map(|sums| {
        let links = sums.into_iter();
        links.map(|(to, weight)| Link { to, weight }).collect()
    });
    Graph {
        links: links.collect(),
    }
}

/// A random network with groups that are known, to check what a method finds.
///
/// Each group has `size` members, who have the numbers from `size` · group on. Everybody has about
/// `friends` friends, and `outside` is the share of them in other groups, from 0 to 1.
///
/// Source: A. Condon and R. M. Karp, *Algorithms for Graph Partitioning on the Planted Partition
/// Model*, 2001.
///
/// ```
/// use algorithms::graphs::communities::{louvain, planted_groups};
/// use algorithms::statistic::Pcg32;
///
/// let network = planted_groups(4, 20, 8.0, 0.1, &mut Pcg32::new(1));
/// let found = louvain(&network, 1.0);
/// assert!((0..80).all(|member| found[member] == found[member / 20 * 20]));
/// ```
#[must_use]
pub fn planted_groups(
    groups: u32,
    size: u32,
    friends: f64,
    outside: f64,
    random: &mut Pcg32,
) -> Graph {
    let known = f64::from(size) - 1.0;
    let strangers = f64::from(groups.saturating_sub(1) * size);
    let chance = [
        friends * (1.0 - outside) / known,
        friends * outside / strangers,
    ];
    let people = (groups * size) as usize;
    let mut graph = Graph::new(people);
    for a in 0..people {
        for b in a + 1..people {
            let same = a / size as usize == b / size as usize;
            if random.unit() < chance[usize::from(!same)] {
                graph.add_both(a, b, 1.0);
            }
        }
    }
    graph
}

/// Who met whom outside of a karate club with 34 members. Later, the club broke into two.
///
/// Source: W. W. Zachary, *An Information Flow Model for Conflict and Fission in Small Groups*,
/// 1977. Member 0 is the teacher, and member 33 is the president.
#[must_use]
pub fn karate_club() -> Graph {
    /// For each member, all friends with a larger number.
    const FRIENDS: [&[usize]; 33] = [
        &[1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 17, 19, 21, 31],
        &[2, 3, 7, 13, 17, 19, 21, 30],
        &[3, 7, 8, 9, 13, 27, 28, 32],
        &[7, 12, 13],
        &[6, 10],
        &[6, 10, 16],
        &[16],
        &[],
        &[30, 32, 33],
        &[33],
        &[],
        &[],
        &[],
        &[33],
        &[32, 33],
        &[32, 33],
        &[],
        &[],
        &[32, 33],
        &[33],
        &[32, 33],
        &[],
        &[32, 33],
        &[25, 27, 29, 32, 33],
        &[25, 27, 31],
        &[31],
        &[29, 33],
        &[33],
        &[31, 33],
        &[32, 33],
        &[32, 33],
        &[32, 33],
        &[33],
    ];
    let mut graph = Graph::new(34);
    for (member, friends) in FRIENDS.iter().enumerate() {
        for &friend in *friends {
            graph.add_both(member, friend, 1.0);
        }
    }
    graph
}
