//! Bindings of `algorithms::graphs::spanning_tree`.

use algorithms::graphs::Graph;
use algorithms::graphs::road_maps::dijkstra;
use algorithms::graphs::spanning_tree::{
    Edge, clusters, kruskal, kruskal_watched, prim, random_grid,
};
use algorithms::more_statistic::random::Pcg32;
use wasm_bindgen::prelude::*;

/// Places, and all links between them.
#[wasm_bindgen]
pub struct CheapestNet {
    places: usize,
    edges: Vec<Edge>,
}

#[wasm_bindgen]
impl CheapestNet {
    /// Links between all pairs of points. A link costs as much as it is long.
    #[wasm_bindgen(constructor)]
    pub fn new(points: &[f64]) -> Result<Self, String> {
        let (points, rest) = points.as_chunks::<2>();
        if !rest.is_empty() || points.len() > 300 || !points.iter().flatten().all(|x| x.is_finite())
        {
            return Err("a net needs at most 300 points in the plane".to_string());
        }
        let mut edges = Vec::new();
        for (a, p) in points.iter().enumerate() {
            for (b, q) in points.iter().enumerate().skip(a + 1) {
                edges.push(Edge {
                    ends: [a, b],
                    weight: (p[0] - q[0]).hypot(p[1] - q[1]),
                });
            }
        }
        Ok(Self {
            places: points.len(),
            edges,
        })
    }

    /// Four numbers for each link that Kruskal looks at: both ends, its cost, and 1 if it is
    /// taken. The list stops when the net is complete.
    pub fn kruskal(&self) -> Vec<f64> {
        let mut steps = Vec::new();
        let mut taken = 0;
        kruskal_watched(self.places, &self.edges, |edge, takes| {
            if taken + 1 < self.places {
                steps.extend(self.step(edge, takes));
                taken += usize::from(takes);
            }
        });
        steps
    }

    /// The same for Prim, but only with the links that are taken.
    pub fn prim(&self, start: usize) -> Result<Vec<f64>, String> {
        if start >= self.places {
            return Err("this place does not exist".to_string());
        }
        let net = prim(self.places, &self.edges, start);
        Ok(net
            .into_iter()
            .flat_map(|edge| self.step(edge, true))
            .collect())
    }

    fn step(&self, edge: usize, takes: bool) -> [f64; 4] {
        let Edge {
            ends: [a, b],
            weight,
        } = self.edges[edge];
        [a as f64, b as f64, weight, f64::from(u8::from(takes))]
    }

    /// The group of each place, if the longest links of the net are left out.
    pub fn clusters(&self, count: usize) -> Vec<u32> {
        super::small(clusters(self.places, &self.edges, count))
    }
}

/// A maze: a grid of cells, with an open side wherever the cheapest net has a link.
#[wasm_bindgen]
pub struct Maze {
    width: usize,
    height: usize,
    links: Vec<[usize; 2]>,
}

#[wasm_bindgen]
impl Maze {
    /// `method` is `kruskal` or `prim`. The maze is the same, but it grows in another order.
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize, seed: u32, method: &str) -> Result<Self, String> {
        if width.min(height) < 2 || width.max(height) > 200 {
            return Err("this size is not possible".to_string());
        }
        let edges = random_grid(width, height, &mut Pcg32::new(seed.into()));
        let net = match method {
            "kruskal" => kruskal(width * height, &edges),
            "prim" => prim(width * height, &edges, (height / 2) * width + width / 2),
            _ => return Err(format!("no method is called {method}")),
        };
        Ok(Self {
            width,
            height,
            links: net.into_iter().map(|edge| edges[edge].ends).collect(),
        })
    }

    /// Both cells of each open side, in the order in which the maze grows.
    pub fn links(&self) -> Vec<u32> {
        super::small(self.links.iter().flatten().copied())
    }

    /// The only way from the first to the last cell.
    pub fn solve(&self) -> Vec<u32> {
        let mut graph = Graph::new(self.width * self.height);
        for &[a, b] in &self.links {
            graph.add_both(a, b, 1.0);
        }
        super::small(dijkstra(&graph, 0, graph.len() - 1).path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kruskal_and_prim_build_the_same_net() {
        let points: Vec<f64> = (0..40)
            .map(|i| f64::from(i * i % 37) + 0.01 * f64::from(i))
            .collect();
        let net = CheapestNet::new(&points).unwrap();
        let cost = |steps: &[f64]| -> f64 { steps.chunks(4).map(|s| s[2] * s[3]).sum() };
        let (a, b) = (net.kruskal(), net.prim(3).unwrap());
        assert_eq!(b.len(), 4 * 19);
        assert!((cost(&a) - cost(&b)).abs() < 1e-9);
        assert_eq!(net.clusters(4).iter().max(), Some(&3));
    }

    #[test]
    fn a_maze_has_a_way_out() {
        for method in ["kruskal", "prim"] {
            let maze = Maze::new(12, 8, 3, method).unwrap();
            assert_eq!(maze.links().len(), 2 * 95);
            let way = maze.solve();
            assert_eq!((way[0], way[way.len() - 1]), (0, 95));
        }
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(CheapestNet::new(&[1.0]).is_err() && CheapestNet::new(&[f64::NAN; 2]).is_err());
        assert!(CheapestNet::new(&[1.0; 4]).unwrap().prim(2).is_err());
        assert!(Maze::new(1, 5, 1, "prim").is_err() && Maze::new(5, 5, 1, "luck").is_err());
    }
}
