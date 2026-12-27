//! Bindings of `algorithms::graphs::communities` and `layout`.

use algorithms::graphs::Graph;
use algorithms::graphs::communities::{karate_club, louvain_watched, modularity};
use algorithms::graphs::layout::Layout;
use algorithms::more_statistic::random::Pcg32;
use wasm_bindgen::prelude::*;

/// People who know each other, and where to draw them.
#[wasm_bindgen]
pub struct FriendNet {
    graph: Graph,
    layout: Layout,
}

impl FriendNet {
    fn from(graph: Graph, seed: u32) -> Self {
        Self {
            layout: Layout::new(graph.len(), &mut Pcg32::new(seed.into())),
            graph,
        }
    }
}

#[wasm_bindgen]
impl FriendNet {
    /// The karate club of Zachary.
    pub fn karate(seed: u32) -> Self {
        Self::from(karate_club(), seed)
    }

    /// Groups of the same size. Everybody has about `friends` friends, and `outside` is the share of
    /// them in other groups.
    pub fn groups(
        groups: u32,
        size: u32,
        friends: f64,
        outside: f64,
        seed: u32,
    ) -> Result<Self, String> {
        let known = f64::from(size) - 1.0;
        if !(2..=20).contains(&groups) || !(3..=50).contains(&size) {
            return Err("this many people are not possible".to_string());
        }
        if !(0.0..=known).contains(&friends) || !(0.0..=1.0).contains(&outside) {
            return Err("this many friends are not possible".to_string());
        }
        let people = (groups * size) as usize;
        let strangers = f64::from((groups - 1) * size);
        let chance = [
            friends * (1.0 - outside) / known,
            friends * outside / strangers,
        ];
        let mut random = Pcg32::new(seed.into());
        let mut graph = Graph::new(people);
        for a in 0..people {
            for b in a + 1..people {
                let same = a / size as usize == b / size as usize;
                if random.unit() < chance[usize::from(!same)] {
                    graph.add_both(a, b, 1.0);
                }
            }
        }
        Ok(Self::from(graph, seed))
    }

    /// Both ends of each link.
    pub fn links(&self) -> Vec<u32> {
        let links = (0..self.graph.len()).flat_map(|a| {
            let links = self.graph.links(a).iter();
            links
                .filter(move |link| a < link.to)
                .flat_map(move |link| [a, link.to])
        });
        super::small(links)
    }

    /// Moves all people closer to their friends.
    pub fn step(&mut self) {
        self.layout.step(&self.graph);
    }

    /// Longest move in the next step.
    #[wasm_bindgen(getter)]
    pub fn heat(&self) -> f64 {
        self.layout.heat
    }

    pub fn spots(&self) -> Vec<f64> {
        self.layout.spots.as_flattened().to_vec()
    }

    /// The group of each person, first when all are alone, and then after each move.
    pub fn moves(&self, sharpness: f64) -> Result<Vec<u32>, String> {
        if !(0.0..=10.0).contains(&sharpness) {
            return Err("this is not possible".to_string());
        }
        let mut all = super::small(0..self.graph.len());
        louvain_watched(&self.graph, sharpness, |groups| {
            all.extend(groups.iter().map(|&group| group as u32));
        });
        Ok(all)
    }

    /// How much better these groups are than chance.
    pub fn modularity(&self, groups: &[u32]) -> Result<f64, String> {
        if groups.len() != self.graph.len() {
            return Err("each person needs a group".to_string());
        }
        let groups: Vec<_> = groups.iter().map(|&group| group as usize).collect();
        Ok(modularity(&self.graph, &groups, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_groups_are_found() {
        let net = FriendNet::groups(5, 16, 8.0, 0.1, 2).unwrap();
        let moves = net.moves(1.0).unwrap();
        let last = &moves[moves.len() - 80..];
        assert!((0..80).all(|i| last[i] == last[i / 16 * 16]), "{last:?}");
        assert!(net.modularity(last).unwrap() > 0.6);
    }

    #[test]
    fn the_club_gets_a_picture() {
        let mut net = FriendNet::karate(1);
        assert_eq!(net.links().len(), 2 * 78);
        let before = net.spots();
        net.step();
        assert!(net.heat() < 0.2 && net.spots() != before);
        assert!(net.modularity(&[0]).is_err() && net.moves(-1.0).is_err());
        assert!(FriendNet::groups(1, 5, 1.0, 0.0, 1).is_err());
        assert!(FriendNet::groups(2, 5, 1.0, 2.0, 1).is_err());
    }
}
