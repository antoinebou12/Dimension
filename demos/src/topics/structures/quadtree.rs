//! A quadtree with points to add and to look for, and a crowd of discs that bump into each other.

use super::{unknown, within};
use algorithms::statistic::Pcg32;
use algorithms::structures::quadtree::{Cell, Quadtree, Rect, Step, overlap};
use wasm_bindgen::prelude::*;

/// Steps for JavaScript, two numbers each: what happened, and the cell or the item.
fn flat(steps: &[Step]) -> Vec<u32> {
    let pair = |step: &Step| match *step {
        Step::Skip(cell) => [0, cell as u32],
        Step::Enter(cell) => [1, cell as u32],
        Step::Take(cell) => [2, cell as u32],
        Step::Test(item) => [3, item as u32],
        Step::Split(cell, _) => [4, cell as u32],
    };
    steps.iter().flat_map(pair).collect()
}

/// Points in a square from 0 to 1, and the cells around them.
#[wasm_bindgen]
pub struct QuadtreeLab {
    tree: Quadtree,
    points: Vec<[f32; 2]>,
}

#[wasm_bindgen]
impl QuadtreeLab {
    /// An empty square. A cell splits when it has more points than `capacity`, but at most
    /// `deepest` times.
    #[wasm_bindgen(constructor)]
    pub fn new(capacity: u32, deepest: u32) -> Result<Self, String> {
        let capacity = within("capacity", capacity, 1..=64)?;
        let deepest = within("depth", deepest, 0..=12)? as u8;
        Ok(Self {
            tree: Quadtree::with([0.0; 2], 1.0, capacity, deepest, 1.0),
            points: Vec::new(),
        })
    }

    /// Builds the tree again with other rules and the same points.
    #[wasm_bindgen(js_name = setRules)]
    pub fn set_rules(&mut self, capacity: u32, deepest: u32) -> Result<(), String> {
        let points = std::mem::take(&mut self.points);
        *self = Self::new(capacity, deepest)?;
        for [x, y] in points {
            self.add(x, y);
        }
        Ok(())
    }

    /// Removes all points.
    pub fn clear(&mut self) {
        self.tree.clear();
        self.points.clear();
    }

    /// Adds a point, and returns the cells that it passed and the ones that split.
    pub fn add(&mut self, x: f32, y: f32) -> Vec<u32> {
        let [x, y] = [x, y].map(|v| v.clamp(0.0, 1.0));
        let mut steps = Vec::new();
        self.tree
            .insert_watched([x, y, x, y], |step| steps.push(step));
        self.points.push([x, y]);
        flat(&steps)
    }

    /// All points as x and y.
    pub fn points(&self) -> Vec<f32> {
        self.points.concat()
    }

    /// Nine numbers for each cell: its number, left, bottom, right, top, depth, points right here,
    /// points inside, and if it was split.
    pub fn cells(&self) -> Vec<f32> {
        let numbers = |cell: Cell| {
            let [a, b, c, d] = cell.area;
            let counts = [
                cell.number,
                cell.depth,
                cell.own,
                cell.total,
                usize::from(cell.split),
            ];
            let [number, depth, own, total, split] = counts.map(|v| v as f32);
            [number, a, b, c, d, depth, own, total, split]
        };
        self.tree.cells().into_iter().flat_map(numbers).collect()
    }

    /// The points in a box.
    pub fn find(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<u32> {
        let found = self.tree.query(&[x0, y0, x1, y1]);
        found.into_iter().map(|i| i as u32).collect()
    }

    /// What the search in a box does: 0 leaves a cell out, 1 looks into it, 2 takes everything in
    /// it, and 3 tests a point.
    #[wasm_bindgen(js_name = traceFind)]
    pub fn trace_find(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<u32> {
        let mut steps = Vec::new();
        self.tree
            .visit(&[x0, y0, x1, y1], |_| {}, |step| steps.push(step));
        flat(&steps)
    }

    /// The same for the point that is closest to a place. The first number is that point.
    #[wasm_bindgen(js_name = traceNearest)]
    pub fn trace_nearest(&self, x: f32, y: f32) -> Vec<u32> {
        let mut steps = Vec::new();
        let nearest = self.tree.nearest_watched([x, y], |step| steps.push(step));
        let mut out: Vec<u32> = nearest.iter().map(|&i| i as u32).collect();
        if nearest.is_some() {
            out.extend(flat(&steps));
        }
        out
    }
}

/// How the crowd looks for discs that touch.
#[derive(Clone, Copy, PartialEq)]
enum Search {
    All,
    Tree,
    Loose,
}

/// Discs in a square from 0 to 1 that bounce off each other.
#[wasm_bindgen]
pub struct QuadtreeCrowd {
    places: Vec<[f32; 2]>,
    speeds: Vec<[f32; 2]>,
    radii: Vec<f32>,
    touches: Vec<bool>,
    search: Search,
    tree: Quadtree,
    tests: usize,
    pairs: Vec<(usize, usize)>,
    jumps: usize,
}

/// Meters per second, if the square is one meter wide.
const PACE: f32 = 0.09;
/// How far the hand reaches.
const HAND: f32 = 0.12;

#[wasm_bindgen]
impl QuadtreeCrowd {
    /// Discs of different sizes at random places. All of them together always cover about the same
    /// area.
    #[wasm_bindgen(constructor)]
    pub fn new(count: u32, search: &str) -> Result<Self, String> {
        let count = within("count", count, 2..=20_000)?;
        let mut random = Pcg32::new(11);
        let size = 0.36 / (count as f32).sqrt();
        let mut crowd = Self {
            places: Vec::new(),
            speeds: Vec::new(),
            radii: Vec::new(),
            touches: vec![false; count],
            search: Search::All,
            tree: Quadtree::new([0.0; 2], 1.0),
            tests: 0,
            pairs: Vec::new(),
            jumps: 0,
        };
        for _ in 0..count {
            // Many small ones and a few large ones.
            let radius = size * (0.6 + 1.6 * random.unit_f32().powi(6));
            crowd.radii.push(radius);
            let place = [0; 2].map(|_| radius + (1.0 - 2.0 * radius) * random.unit_f32());
            crowd.places.push(place);
            let angle = std::f32::consts::TAU * random.unit_f32();
            crowd.speeds.push([PACE * angle.cos(), PACE * angle.sin()]);
        }
        crowd.set_search(search)?;
        Ok(crowd)
    }

    /// `all` compares all pairs, `tree` asks a quadtree, and `loose` one with loose cells.
    #[wasm_bindgen(js_name = setSearch)]
    pub fn set_search(&mut self, search: &str) -> Result<(), String> {
        self.search = match search {
            "all" => Search::All,
            "tree" => Search::Tree,
            "loose" => Search::Loose,
            _ => return unknown("search", search),
        };
        let loose = if self.search == Search::Loose {
            2.0
        } else {
            1.0
        };
        self.tree = Quadtree::with([0.0; 2], 1.0, 8, 9, loose);
        for i in 0..self.places.len() {
            self.tree.insert(self.rect(i));
        }
        self.meet();
        Ok(())
    }

    fn rect(&self, i: usize) -> Rect {
        let ([x, y], r) = (self.places[i], self.radii[i]);
        [x - r, y - r, x + r, y + r]
    }

    /// Finds the pairs of boxes that touch.
    fn meet(&mut self) {
        let mut pairs = std::mem::take(&mut self.pairs);
        pairs.clear();
        let count = self.places.len();
        if self.search == Search::All {
            let rects: Vec<Rect> = (0..count).map(|i| self.rect(i)).collect();
            for a in 0..count {
                for b in a + 1..count {
                    if overlap(&rects[a], &rects[b]) {
                        pairs.push((a, b));
                    }
                }
            }
            self.tests = count * (count - 1) / 2;
        } else {
            self.tests = self.tree.pairs(|a, b| pairs.push((a, b)));
        }
        self.pairs = pairs;
    }

    /// Moves everything for a moment. A hand at `x` and `y` pushes the discs away. Outside of the
    /// square, there is none.
    pub fn advance(&mut self, time: f32, x: f32, y: f32) {
        let inside = (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y);
        self.jumps = 0;
        for i in 0..self.places.len() {
            let r = self.radii[i];
            let (place, speed) = (&mut self.places[i], &mut self.speeds[i]);
            if inside {
                let away = [place[0] - x, place[1] - y];
                let far = away[0].hypot(away[1]).max(1e-4);
                let push = 4.0 * time * (1.0 - far / HAND).max(0.0) / far;
                *speed = [speed[0] + push * away[0], speed[1] + push * away[1]];
            }
            // Fast discs calm down, and slow ones speed up, so the picture never stops.
            let fast = speed[0].hypot(speed[1]).max(1e-4);
            let keep = 1.0 + 0.8 * time * (PACE / fast - 1.0).clamp(-1.0, 1.0);
            for k in 0..2 {
                speed[k] *= keep;
                place[k] += time * speed[k];
                if place[k] < r || place[k] > 1.0 - r {
                    speed[k] = speed[k].abs() * if place[k] < r { 1.0 } else { -1.0 };
                    place[k] = place[k].clamp(r, 1.0 - r);
                }
            }
            if self.search != Search::All {
                let rect = self.rect(i);
                self.jumps += usize::from(self.tree.update(i, rect));
            }
        }
        self.meet();
        self.bounce();
    }

    fn bounce(&mut self) {
        self.touches.fill(false);
        for &(a, b) in &self.pairs {
            let ([ax, ay], [bx, by]) = (self.places[a], self.places[b]);
            let way = [bx - ax, by - ay];
            let (far, reach) = (way[0].hypot(way[1]), self.radii[a] + self.radii[b]);
            if far >= reach || far < 1e-7 {
                continue;
            }
            self.touches[a] = true;
            self.touches[b] = true;
            let normal = way.map(|w| w / far);
            let mass = [a, b].map(|i| self.radii[i] * self.radii[i]);
            let share = [mass[1], mass[0]].map(|m| m / (mass[0] + mass[1]));
            let (va, vb) = (self.speeds[a], self.speeds[b]);
            let closing = (vb[0] - va[0]) * normal[0] + (vb[1] - va[1]) * normal[1];
            for k in 0..2 {
                let apart = 0.5 * (reach - far) * normal[k];
                self.places[a][k] -= share[0] * apart;
                self.places[b][k] += share[1] * apart;
                if closing < 0.0 {
                    self.speeds[a][k] += 2.0 * share[0] * closing * normal[k];
                    self.speeds[b][k] -= 2.0 * share[1] * closing * normal[k];
                }
            }
        }
    }

    /// Four numbers for each disc: x, y, radius, and if it touches another one.
    pub fn discs(&self) -> Vec<f32> {
        let disc = |i: usize| {
            let [x, y] = self.places[i];
            [x, y, self.radii[i], f32::from(u8::from(self.touches[i]))]
        };
        (0..self.places.len()).flat_map(disc).collect()
    }

    /// Left, bottom, right and top of each cell that is not split.
    pub fn cells(&self) -> Vec<f32> {
        if self.search == Search::All {
            return Vec::new();
        }
        let leaves = self.tree.cells().into_iter().filter(|c| !c.split);
        leaves.flat_map(|c| c.area).collect()
    }

    /// How many times two boxes were compared.
    #[wasm_bindgen(getter)]
    pub fn tests(&self) -> u32 {
        self.tests as u32
    }

    /// Pairs of boxes that touch.
    #[wasm_bindgen(getter)]
    pub fn pairs(&self) -> u32 {
        self.pairs.len() as u32
    }

    /// Discs that went to another cell in the last step.
    #[wasm_bindgen(getter)]
    pub fn jumps(&self) -> u32 {
        self.jumps as u32
    }
}
