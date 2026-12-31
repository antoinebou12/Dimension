//! Finds all boxes that overlap by sorting their starts along one line.
//!
//! Comparing each box with each other one takes `n (n − 1) / 2` checks. But two boxes can only
//! overlap if their shadows on the x axis do. So a line sweeps from left to right over the starts of
//! the boxes and keeps a list of those that are still open. Each new box is only compared with them.
//!
//! Between two pictures the boxes hardly move. [`SweepPrune`] keeps its order, which is then almost
//! right already, and insertion sort repairs it with a few swaps.
//!
//! Sources: D. Baraff, *Dynamic Simulation of Non-Penetrating Rigid Bodies*, 1992; J. Cohen and
//! others, *I-COLLIDE: An Interactive and Exact Collision Detection System*, 1995.

/// A box with sides along both axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Lower left corner.
    pub low: [f64; 2],
    /// Upper right corner.
    pub high: [f64; 2],
}

impl Rect {
    /// Whether the shadows of both boxes on an axis share a place.
    #[must_use]
    pub fn meets(&self, other: &Self, axis: usize) -> bool {
        self.low[axis] <= other.high[axis] && other.low[axis] <= self.high[axis]
    }

    /// Whether both boxes share a place.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.meets(other, 0) && self.meets(other, 1)
    }
}

/// What happens when the line reaches the start of a box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    /// The box that starts here.
    pub start: usize,
    /// Boxes that are still open. Only they are compared with the new one.
    pub open: Vec<usize>,
    /// Those of them that overlap the new box.
    pub found: Vec<usize>,
}

/// The order of the boxes along the x axis, from one picture to the next.
#[derive(Debug, Clone, Default)]
pub struct SweepPrune {
    /// Numbers of the boxes, sorted by their starts.
    pub order: Vec<usize>,
    /// Swaps that the last sorting needed.
    pub swaps: usize,
}

impl SweepPrune {
    /// Sorts the boxes again, and sweeps over them. There is one stop for each box.
    pub fn sweep(&mut self, boxes: &[Rect]) -> Vec<Stop> {
        self.sort(boxes);
        let mut open: Vec<usize> = Vec::new();
        let stops = self.order.iter().map(|&start| {
            let new = &boxes[start];
            open.retain(|&i| boxes[i].high[0] >= new.low[0]);
            let high = |i: &usize| boxes[*i].meets(new, 1);
            let stop = Stop {
                start,
                found: open.iter().copied().filter(high).collect(),
                open: open.clone(),
            };
            open.push(start);
            stop
        });
        stops.collect()
    }

    /// Insertion sort: each box goes to the left until its neighbor starts earlier.
    fn sort(&mut self, boxes: &[Rect]) {
        if self.order.len() != boxes.len() {
            self.order = (0..boxes.len()).collect();
        }
        self.swaps = 0;
        let start = |i: usize| boxes[i].low[0];
        for i in 1..self.order.len() {
            let mut k = i;
            while k > 0 && start(self.order[k]) < start(self.order[k - 1]) {
                self.order.swap(k, k - 1);
                self.swaps += 1;
                k -= 1;
            }
        }
    }
}
