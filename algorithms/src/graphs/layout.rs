//! Where to draw the places of a network: links pull like springs, and all places push away.
//!
//! What belongs together ends up close together, and nobody had to say where. Each step moves all
//! places a bit, and the steps get smaller, like in metal that cools down.
//!
//! Source: T. M. J. Fruchterman and E. M. Reingold, *Graph Drawing by Force-directed Placement*,
//! 1991.

use super::Graph;
use crate::more_statistic::random::Pcg32;

/// Places on their way to a good spot.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// Where the places are now, around the origin.
    pub spots: Vec<[f64; 2]>,
    /// Longest move in the next step.
    pub heat: f64,
    /// A good length for a link.
    link: f64,
}

impl Layout {
    /// Throws all places into a square with sides of length 2.
    #[must_use]
    pub fn new(places: usize, random: &mut Pcg32) -> Self {
        Self {
            spots: (0..places)
                .map(|_| [(); 2].map(|()| 2.0 * random.unit() - 1.0))
                .collect(),
            heat: 0.2,
            link: 0.7 * (4.0 / places.max(1) as f64).sqrt(),
        }
    }

    /// Moves all places once, and cools down by 2%.
    ///
    /// # Panics
    ///
    /// If the graph has another number of places.
    pub fn step(&mut self, graph: &Graph) {
        assert_eq!(graph.len(), self.spots.len(), "each place needs a spot");
        let mut moves = vec![[0.0; 2]; self.spots.len()];
        let mut push = |a: usize, b: usize, force: &dyn Fn(f64) -> f64| {
            let away = [0, 1].map(|i| self.spots[a][i] - self.spots[b][i]);
            let distance = away[0].hypot(away[1]).max(1e-6);
            for i in 0..2 {
                let part = away[i] / distance * force(distance);
                moves[a][i] += part;
                moves[b][i] -= part;
            }
        };
        for a in 0..graph.len() {
            for b in a + 1..graph.len() {
                push(a, b, &|distance| self.link * self.link / distance);
            }
            for link in graph.links(a) {
                // Each link is there twice, once for each direction.
                push(a, link.to, &|distance| {
                    -0.5 * distance * distance / self.link
                });
            }
        }
        for (spot, [x, y]) in self.spots.iter_mut().zip(moves) {
            // A weak pull to the middle keeps parts without a link in the picture.
            let (x, y) = (x - 0.3 * spot[0], y - 0.3 * spot[1]);
            let length = x.hypot(y);
            let part = self.heat.min(length) / length.max(1e-12);
            *spot = [spot[0] + part * x, spot[1] + part * y];
        }
        self.heat *= 0.98;
    }
}
