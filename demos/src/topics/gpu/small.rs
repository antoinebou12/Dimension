//! The ideas behind the solvers in a tiny form that runs on the processor.

use algorithms::simulation::mpm::weights;
use wasm_bindgen::prelude::*;

/// Things sorted by cell, with every number on the way.
#[wasm_bindgen]
pub struct CellSort {
    counts: Vec<u32>,
    rounds: Vec<Vec<u32>>,
    order: Vec<u32>,
}

#[wasm_bindgen]
impl CellSort {
    /// `cells` has the cell of each thing.
    #[wasm_bindgen(constructor)]
    pub fn new(cells: &[u32], count: usize) -> Result<Self, String> {
        if count == 0 || count > 1 << 12 || cells.iter().any(|&c| c as usize >= count) {
            return Err(format!("not every thing is in one of {count} cells"));
        }
        let mut counts = vec![0; count];
        for &c in cells {
            counts[c as usize] += 1;
        }
        let mut rounds = vec![counts.clone()];
        let mut reach = 1;
        while reach < count {
            let old = &rounds[rounds.len() - 1];
            let next = (0..count)
                .map(|i| old[i] + if i >= reach { old[i - reach] } else { 0 })
                .collect();
            rounds.push(next);
            reach *= 2;
        }
        let mut sort = Self {
            counts,
            rounds,
            order: vec![0; cells.len()],
        };
        let mut next = sort.starts();
        for (i, &c) in cells.iter().enumerate() {
            sort.order[next[c as usize] as usize] = i as u32;
            next[c as usize] += 1;
        }
        Ok(sort)
    }

    /// How many rounds it takes to sum up.
    #[wasm_bindgen(getter)]
    pub fn rounds(&self) -> usize {
        self.rounds.len() - 1
    }

    /// The list of all cells after a round. Round 0 has the counts.
    pub fn round(&self, round: usize) -> Vec<u32> {
        self.rounds[round.min(self.rounds.len() - 1)].clone()
    }

    /// First place of each cell in the order.
    pub fn starts(&self) -> Vec<u32> {
        let ends = &self.rounds[self.rounds.len() - 1];
        ends.iter().zip(&self.counts).map(|(e, c)| e - c).collect()
    }

    /// The things, cell by cell.
    pub fn order(&self) -> Vec<u32> {
        self.order.clone()
    }
}

/// How the workers of [`BallPile`] share a ball that several of them want to push.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// Everybody gives the full push at the same time.
    Full,
    /// Everybody acts as if it only had its share of the ball, one part for each contact.
    Shares,
    /// One color after the other. Inside of a color, nobody shares a ball.
    Colors,
}

struct Touch {
    ball: usize,
    /// The other ball, or nothing for the floor and the walls.
    other: Option<usize>,
    /// Points at `ball`.
    way: [f64; 2],
    push: f64,
}

/// Balls that touch but do not overlap, in a triangle between two walls. All of them have just
/// begun to fall. One worker per contact looks for the push that stops them.
#[wasm_bindgen]
pub struct BallPile {
    places: Vec<[f64; 2]>,
    speeds: Vec<[f64; 2]>,
    contacts: Vec<Touch>,
    colors: Vec<usize>,
    way: Way,
}

#[wasm_bindgen]
impl BallPile {
    /// A triangle of balls with radius 1. `way` is `full`, `shares` or `colors`.
    #[wasm_bindgen(constructor)]
    pub fn new(rows: usize, way: &str) -> Result<Self, String> {
        let way = match way {
            "full" => Way::Full,
            "shares" => Way::Shares,
            "colors" => Way::Colors,
            _ => return Err(format!("no way {way}")),
        };
        if !(1..=12).contains(&rows) {
            return Err(format!("no pile of {rows} rows"));
        }
        let high = 3_f64.sqrt();
        let mut places = Vec::new();
        let mut contacts = Vec::new();
        for row in 0..rows {
            let (start, width) = (places.len(), rows - row);
            for i in 0..width {
                let ball = start + i;
                let x = 2.0 * i as f64 - (width - 1) as f64;
                places.push([x, 1.0 + high * row as f64]);
                let mut touch = |other, way| {
                    contacts.push(Touch {
                        ball,
                        other,
                        way,
                        push: 0.0,
                    });
                };
                if row > 0 {
                    touch(Some(ball - width - 1), [0.5, 0.5 * high]);
                    touch(Some(ball - width), [-0.5, 0.5 * high]);
                } else {
                    touch(None, [0.0, 1.0]);
                    if i == 0 {
                        touch(None, [1.0, 0.0]);
                    }
                    if i == rows - 1 {
                        touch(None, [-1.0, 0.0]);
                    }
                }
                if i > 0 {
                    touch(Some(ball - 1), [1.0, 0.0]);
                }
            }
        }
        Ok(Self {
            speeds: vec![[0.0, -1.0]; places.len()],
            colors: color(&contacts, places.len()),
            places,
            contacts,
            way,
        })
    }

    /// Every contact pushes once.
    pub fn round(&mut self) {
        if self.way != Way::Colors {
            self.push(None);
            return;
        }
        for color in 0..self.colors() {
            self.push(Some(color));
        }
    }

    /// All workers of a color, or just all, look at the same moment. Then all of them push.
    fn push(&mut self, color: Option<usize>) {
        let before = self.speeds.clone();
        let mut parts = vec![1.0; before.len()];
        if self.way == Way::Shares {
            parts.fill(0.0);
            for touch in &self.contacts {
                parts[touch.ball] += 1.0;
                touch.other.into_iter().for_each(|i| parts[i] += 1.0);
            }
        }
        for (touch, own) in self.contacts.iter_mut().zip(&self.colors) {
            if color.is_some_and(|color| color != *own) {
                continue;
            }
            let along = |i: usize| before[i][0] * touch.way[0] + before[i][1] * touch.way[1];
            let speed = along(touch.ball) - touch.other.map_or(0.0, along);
            let light = parts[touch.ball] + touch.other.map_or(0.0, |i| parts[i]);
            let push = (touch.push - speed / light).max(0.0);
            let more = push - touch.push;
            touch.push = push;
            for axis in 0..2 {
                self.speeds[touch.ball][axis] += more * touch.way[axis];
                if let Some(i) = touch.other {
                    self.speeds[i][axis] -= more * touch.way[axis];
                }
            }
        }
    }

    /// `x, y` of each ball.
    pub fn places(&self) -> Vec<f64> {
        self.places.concat()
    }

    /// `x, y` of each ball. A ball that nobody holds has the speed 1.
    pub fn speeds(&self) -> Vec<f64> {
        self.speeds.concat()
    }

    /// `ball, x, y, push` of each contact. The direction points at the ball.
    pub fn contacts(&self) -> Vec<f64> {
        self.contacts
            .iter()
            .flat_map(|t| [t.ball as f64, t.way[0], t.way[1], t.push])
            .collect()
    }

    /// Color of each contact.
    #[wasm_bindgen(js_name = colorOf)]
    pub fn color_of(&self) -> Vec<u32> {
        self.colors.iter().map(|&c| c as u32).collect()
    }

    /// Number of colors.
    #[wasm_bindgen(getter)]
    pub fn colors(&self) -> usize {
        self.colors.iter().max().map_or(0, |c| c + 1)
    }

    /// Mean speed of the balls. In a pile at rest, it is 0.
    #[wasm_bindgen(getter)]
    pub fn error(&self) -> f64 {
        let sum: f64 = self.speeds.iter().map(|v| v[0].hypot(v[1])).sum();
        sum / self.speeds.len() as f64
    }
}

/// Every contact takes the first color that no other contact of its two balls has.
fn color(contacts: &[Touch], balls: usize) -> Vec<usize> {
    let mut taken = vec![0_u32; balls];
    contacts
        .iter()
        .map(|touch| {
            let both = [Some(touch.ball), touch.other];
            let around = both.iter().flatten().fold(0, |sum, &i| sum | taken[i]);
            let free = around.trailing_ones() as usize;
            both.iter().flatten().for_each(|&i| taken[i] |= 1 << free);
            free
        })
        .collect()
}

/// Adds shares like the graphics card does: `whole` whole numbers make a 1, and a sum that gets too
/// large starts again from the other end.
#[wasm_bindgen(js_name = addWhole)]
pub fn add_whole(shares: &[f64], whole: f64) -> i32 {
    shares.iter().fold(0_i32, |sum, share| {
        sum.wrapping_add((share * whole).round() as i64 as i32)
    })
}

/// What a node has after each group of workers added its shares without any order: all of a group
/// read the same old number, and the last one to write wins.
#[wasm_bindgen(js_name = addInARace)]
pub fn add_in_a_race(shares: &[f64], at_once: usize) -> Vec<f64> {
    let mut sum = 0.0;
    shares
        .chunks(at_once.max(1))
        .map(|group| {
            sum += group[group.len() - 1];
            sum
        })
        .collect()
}

/// Weights that each particle has at the nodes around it, `[node, weight]` nine times for each
/// particle. `places` are `x, y` in cells, and the grid has `width` nodes in a row.
#[wasm_bindgen(js_name = nodeShares)]
pub fn node_shares(places: &[f64], width: usize) -> Vec<f64> {
    let three = |x: f64| {
        let base = (x - 0.5).floor().max(0.0);
        (base as usize, weights((x - base) as f32))
    };
    let mut out = Vec::with_capacity(9 * places.len());
    for [x, y] in places.as_chunks().0 {
        let ((left, u), (low, v)) = (three(*x), three(*y));
        for (j, v) in v.iter().enumerate() {
            for (i, u) in u.iter().enumerate() {
                out.extend([(left + i + width * (low + j)) as f64, f64::from(u * v)]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_stop_a_pile_and_full_pushes_throw_it_away() {
        let after = |way: &str, rounds: usize| {
            let mut pile = BallPile::new(6, way).unwrap();
            (0..rounds).for_each(|_| pile.round());
            pile.error()
        };
        assert!(after("colors", 12) < 0.5 * after("shares", 12));
        assert!(after("colors", 300) < 1e-3 && after("shares", 3000) < 1e-3);
        assert!(after("full", 30) > 10.0);
    }

    #[test]
    fn no_ball_has_two_contacts_of_one_color() {
        let pile = BallPile::new(8, "colors").unwrap();
        let mut seen = std::collections::HashSet::new();
        for (touch, color) in pile.contacts.iter().zip(&pile.colors) {
            for ball in [Some(touch.ball), touch.other].into_iter().flatten() {
                assert!(seen.insert((ball, *color)));
            }
        }
    }

    #[test]
    fn every_thing_ends_up_in_the_range_of_its_cell() {
        let cells = [3, 0, 3, 1, 5, 3, 0];
        let sort = CellSort::new(&cells, 6).unwrap();
        assert_eq!(sort.starts(), [0, 2, 3, 3, 6, 6]);
        let sorted: Vec<_> = sort.order().iter().map(|&i| cells[i as usize]).collect();
        assert_eq!(sorted, [0, 0, 1, 3, 3, 3, 5]);
    }
}
