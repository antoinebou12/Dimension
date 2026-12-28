//! Wave function collapse: fills a grid with tiles, so that all neighbors fit together.
//!
//! At the start, every place of the grid may become any tile. The method picks the place that has
//! the least choice left, draws one of its tiles by chance, and removes from the neighbors what no
//! longer fits, then from their neighbors, and so on. If a place has no tile left, the last choice
//! was wrong, and the method takes it back. The name comes from quantum physics, but there is
//! nothing quantum in it: it is a search with constraints, like filling in a Sudoku.
//!
//! The rules can come from tiles with labeled edges, or from a small picture ([`Patterns`]). Then
//! each small square of the large picture also exists somewhere in the small one.
//!
//! Sources:
//! - M. Gumin, "WaveFunctionCollapse", 2016, <https://github.com/mxgmn/WaveFunctionCollapse>, for
//!   the choice by entropy and for learning from a picture. His version starts again after a dead
//!   end. This one takes back single choices.
//! - A. Mackworth, "Consistency in Networks of Relations", Artificial Intelligence 8, 1977, for the
//!   removal of what no longer fits (his algorithm AC-3).
//! - I. Karth and A. Smith, "WaveFunctionCollapse is constraint solving in the wild", 2017, for the
//!   view as a search, and for why taking back helps.

use crate::more_statistic::Pcg32;
use std::collections::VecDeque;

/// The four sides of a place, in the order of all lists here: right, below, left, above.
///
/// The opposite side is always two further.
const SIDES: usize = 4;

/// A square tile with a label on each edge. Two tiles fit if their common edge has the same label.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    /// Labels of the right, lower, left and upper edge.
    pub edges: [u8; SIDES],
    /// How often the tile should come up, compared to the others.
    pub weight: f64,
}

/// Which options may lie next to each other, and how common each of them is.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    weights: Vec<f64>,
    /// 64 options fit into one word, with one bit for each.
    words: usize,
    /// For each option and side, the set of all options that may lie there.
    allowed: Vec<u64>,
}

impl Rules {
    /// Rules for options with these weights. `fits(a, b, 0)` says whether `b` may lie to the right
    /// of `a`, and `fits(a, b, 1)` whether `b` may lie below `a`.
    ///
    /// # Panics
    ///
    /// If there is no option, or if a weight is not positive.
    #[must_use]
    pub fn new(weights: Vec<f64>, fits: impl Fn(usize, usize, usize) -> bool) -> Self {
        assert!(!weights.is_empty(), "there must be at least one option");
        assert!(
            weights.iter().all(|w| *w > 0.0 && w.is_finite()),
            "weights must be positive"
        );
        let count = weights.len();
        let words = count.div_ceil(64);
        let mut rules = Self {
            weights,
            words,
            allowed: vec![0; count * SIDES * words],
        };
        for a in 0..count {
            for b in 0..count {
                for side in 0..2 {
                    if fits(a, b, side) {
                        rules.allow(a, side, b);
                        rules.allow(b, side + 2, a);
                    }
                }
            }
        }
        rules
    }

    /// Rules for tiles: common edges have the same label.
    #[must_use]
    pub fn of_tiles(tiles: &[Tile]) -> Self {
        let weights = tiles.iter().map(|tile| tile.weight).collect();
        Self::new(weights, |a, b, side| {
            tiles[a].edges[side] == tiles[b].edges[side + 2]
        })
    }

    fn allow(&mut self, option: usize, side: usize, there: usize) {
        self.allowed[(option * SIDES + side) * self.words + there / 64] |= 1 << (there % 64);
    }

    /// The set of all options that may lie on one side of an option.
    fn partners(&self, option: usize, side: usize) -> &[u64] {
        &self.allowed[(option * SIDES + side) * self.words..][..self.words]
    }

    /// Whether `there` may lie on this side of `option`: 0 is right, 1 below, 2 left and 3 above.
    #[must_use]
    pub fn fit(&self, option: usize, there: usize, side: usize) -> bool {
        self.partners(option, side)[there / 64] >> (there % 64) & 1 == 1
    }

    /// The number of options.
    #[must_use]
    pub fn count(&self) -> usize {
        self.weights.len()
    }
}

/// The numbers of all options in a set.
fn members(set: &[u64]) -> impl Iterator<Item = usize> + '_ {
    set.iter().enumerate().flat_map(|(word, bits)| {
        let mut rest = *bits;
        std::iter::from_fn(move || {
            let next = (rest != 0).then(|| word * 64 + rest.trailing_zeros() as usize);
            rest &= rest.wrapping_sub(1);
            next
        })
    })
}

/// Which place gets its option next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// The place with the least choice left, measured by Shannon's entropy.
    #[default]
    LeastChoice,
    /// Any place that still has a choice. This is here to compare: it runs into dead ends much more
    /// often, and on large grids it may never finish.
    Any,
}

/// What one [`Wave::step`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// It chose an option for a place, and removed what no longer fits elsewhere.
    Chose {
        /// Number of the place, row by row from the top.
        place: usize,
        /// The option that it took.
        option: usize,
    },
    /// There was a dead end, so it took the last choice back, and forbade it.
    TookBack {
        /// Where the wrong choice was.
        place: usize,
        /// The option that did not work out.
        option: usize,
    },
    /// Too many dead ends. It forgot all choices to try its luck again.
    StartedAgain,
    /// Every place has exactly one option left.
    Done,
    /// There is no way to fill the grid with these rules.
    Impossible,
}

/// A choice that can be taken back.
#[derive(Debug, Clone, Copy)]
struct Choice {
    place: usize,
    option: usize,
    /// Length of the list of changes before this choice.
    changes: usize,
}

/// A grid where each place still has a set of options.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::Pcg32;
/// use algorithms::images::tiles::{Rules, Step, Wave, roads};
///
/// let rules = Rules::of_tiles(&roads());
/// let mut random = Pcg32::new(7);
/// let mut wave = Wave::new(&rules, 12, 8, &mut random);
/// while wave.step(&rules, &mut random) != Step::Done {}
/// // Every road goes on at the next tile.
/// let map = wave.finished().unwrap();
/// assert!((0..11).all(|x| rules.fit(map[x], map[x + 1], 0)));
/// ```
#[derive(Debug, Clone)]
pub struct Wave {
    columns: usize,
    rows: usize,
    words: usize,
    /// A set of options for each place.
    options: Vec<u64>,
    /// Every word that changed, with what it was before. Going back through this list restores the
    /// grid, which is much cheaper than a copy of the grid for each choice.
    changes: Vec<(u32, u64)>,
    choices: Vec<Choice>,
    /// How open each place still is. Not a number if the place has changed since.
    entropy: Vec<f64>,
    /// A tiny random number for each place, which decides between places that are equally open.
    nudge: Vec<f64>,
    /// Places that have changed and whose neighbors must be checked.
    queue: VecDeque<usize>,
    waiting: Vec<bool>,
    dead_end: Option<usize>,
    taken_back: usize,
    /// Dead ends until it starts again. Doubles each time.
    patience: usize,
    /// How to pick the next place. You can change it at any time.
    pub order: Order,
}

impl Wave {
    /// Dead ends before the first new start.
    const PATIENCE: usize = 1000;

    /// A grid where everything is still possible, except what never fits anywhere.
    ///
    /// # Panics
    ///
    /// If the grid has no places.
    #[must_use]
    pub fn new(rules: &Rules, columns: usize, rows: usize, random: &mut Pcg32) -> Self {
        let places = columns * rows;
        assert!(places > 0, "the grid must have at least one place");
        let mut wave = Self {
            columns,
            rows,
            words: rules.words,
            options: Vec::new(),
            changes: Vec::new(),
            choices: Vec::new(),
            entropy: vec![f64::NAN; places],
            nudge: (0..places).map(|_| 1e-6 * random.unit()).collect(),
            queue: VecDeque::new(),
            waiting: vec![false; places],
            dead_end: None,
            taken_back: 0,
            patience: Self::PATIENCE,
            order: Order::default(),
        };
        wave.open(rules);
        wave
    }

    /// Allows everything again.
    fn open(&mut self, rules: &Rules) {
        let mut all = vec![u64::MAX; self.words];
        let used = rules.count() - 64 * (self.words - 1);
        all[self.words - 1] >>= 64 - used;
        self.options = all.repeat(self.columns * self.rows);
        self.changes.clear();
        self.choices.clear();
        self.entropy.fill(f64::NAN);
        self.dead_end = None;
        self.taken_back = 0;
        (0..self.columns * self.rows).for_each(|place| self.enqueue(place));
        self.propagate(rules);
    }

    fn set(&self, place: usize) -> &[u64] {
        &self.options[place * self.words..][..self.words]
    }

    /// The options that a place still has.
    pub fn options(&self, place: usize) -> impl Iterator<Item = usize> + '_ {
        members(self.set(place))
    }

    /// The place without any option, if the last choice has led to one.
    #[must_use]
    pub fn dead_end(&self) -> Option<usize> {
        self.dead_end
    }

    /// The option of each place, row by row, if all of them have exactly one left.
    #[must_use]
    pub fn finished(&self) -> Option<Vec<usize>> {
        let single = |place| {
            let mut left = self.options(place);
            left.next().filter(|_| left.next().is_none())
        };
        (0..self.columns * self.rows).map(single).collect()
    }

    /// Shannon's entropy of the options that a place has left: 0 for a single one, and large if
    /// there are many that are equally common.
    fn measure(&self, rules: &Rules, place: usize) -> f64 {
        let (mut sum, mut logs, mut count) = (0.0, 0.0, 0);
        for option in self.options(place) {
            let weight = rules.weights[option];
            sum += weight;
            logs += weight * weight.ln();
            count += 1;
        }
        if count < 2 {
            return 0.0;
        }
        sum.ln() - logs / sum + self.nudge[place]
    }

    /// The place with the least choice, among all that still have a choice.
    fn least_choice(&mut self, rules: &Rules) -> Option<usize> {
        let mut best = None;
        let mut lowest = f64::INFINITY;
        for place in 0..self.entropy.len() {
            if self.entropy[place].is_nan() {
                self.entropy[place] = self.measure(rules, place);
            }
            let entropy = self.entropy[place];
            if entropy > 0.0 && entropy < lowest {
                (best, lowest) = (Some(place), entropy);
            }
        }
        best
    }

    /// One of the places that still have a choice, all equally likely.
    fn any_place(&self, random: &mut Pcg32) -> Option<usize> {
        let mut picked = None;
        let mut seen = 0;
        for place in 0..self.waiting.len() {
            if self.options(place).nth(1).is_some() {
                seen += 1;
                // The second place replaces the first one in half of the cases, the third one in a
                // third of them, and so on.
                if random.below(seen) == 0 {
                    picked = Some(place);
                }
            }
        }
        picked
    }

    /// Draws one of the options of a place, by their weights.
    fn draw(&self, rules: &Rules, place: usize, random: &mut Pcg32) -> usize {
        let total: f64 = self.options(place).map(|o| rules.weights[o]).sum();
        let mut at = random.unit() * total;
        let mut last = 0;
        for option in self.options(place) {
            last = option;
            at -= rules.weights[option];
            if at < 0.0 {
                break;
            }
        }
        last
    }

    /// Does the next thing: chooses an option for one place, or takes back a wrong choice.
    ///
    /// Repeat it until it says [`Step::Done`] or [`Step::Impossible`].
    pub fn step(&mut self, rules: &Rules, random: &mut Pcg32) -> Step {
        if self.dead_end.is_some() {
            return self.take_back(rules);
        }
        let next = match self.order {
            Order::LeastChoice => self.least_choice(rules),
            Order::Any => self.any_place(random),
        };
        let Some(place) = next else {
            return Step::Done;
        };
        let option = self.draw(rules, place, random);
        self.choose(rules, place, option);
        Step::Chose { place, option }
    }

    /// Chooses an option for a place and removes everything that no longer fits.
    ///
    /// Returns `false` and changes nothing if the place does not have this option, or if there is
    /// a dead end that must be solved first. It may turn out later that the choice was wrong. Then
    /// [`step`](Self::step) takes it back.
    pub fn choose(&mut self, rules: &Rules, place: usize, option: usize) -> bool {
        if self.dead_end.is_some() || !self.options(place).any(|o| o == option) {
            return false;
        }
        self.choices.push(Choice {
            place,
            option,
            changes: self.changes.len(),
        });
        for word in 0..self.words {
            let only = if word == option / 64 {
                1 << (option % 64)
            } else {
                0
            };
            self.keep(place, word, only);
        }
        self.propagate(rules);
        true
    }

    /// Undoes the last choice and forbids it. All other choices still stand, so if this leads to a
    /// dead end as well, an earlier choice was wrong.
    fn take_back(&mut self, rules: &Rules) -> Step {
        let Some(Choice {
            place,
            option,
            changes,
        }) = self.choices.pop()
        else {
            return Step::Impossible;
        };
        self.taken_back += 1;
        if self.taken_back > self.patience {
            // Sometimes one of the first choices is wrong, and all combinations after it would have
            // to be tried. Then it is faster to begin with other choices.
            self.patience *= 2;
            self.open(rules);
            return Step::StartedAgain;
        }
        for (word, before) in self.changes.drain(changes..).rev() {
            self.options[word as usize] = before;
            self.entropy[word as usize / self.words] = f64::NAN;
        }
        self.dead_end = None;
        self.keep(place, option / 64, !(1 << (option % 64)));
        self.propagate(rules);
        Step::TookBack { place, option }
    }

    fn enqueue(&mut self, place: usize) {
        if !std::mem::replace(&mut self.waiting[place], true) {
            self.queue.push_back(place);
        }
    }

    /// Removes all options from one word of a place that are not in `allowed`.
    fn keep(&mut self, place: usize, word: usize, allowed: u64) {
        let at = place * self.words + word;
        let before = self.options[at];
        if before & !allowed == 0 {
            return;
        }
        self.changes.push((at as u32, before));
        self.options[at] = before & allowed;
        self.entropy[place] = f64::NAN;
        self.enqueue(place);
        if self.set(place).iter().all(|bits| *bits == 0) {
            self.dead_end = Some(place);
        }
    }

    fn neighbor(&self, place: usize, side: usize) -> Option<usize> {
        let (x, y) = (place % self.columns, place / self.columns);
        match side {
            0 => (x + 1 < self.columns).then(|| place + 1),
            1 => (y + 1 < self.rows).then(|| place + self.columns),
            2 => (x > 0).then(|| place - 1),
            _ => (y > 0).then(|| place - self.columns),
        }
    }

    /// Removes options that have no partner on some side, until nothing changes any more or a
    /// place is empty.
    fn propagate(&mut self, rules: &Rules) {
        let mut partners = vec![0; self.words];
        while let Some(place) = self.queue.pop_front() {
            self.waiting[place] = false;
            for side in 0..SIDES {
                // After a dead end, the rest of the queue only has to be emptied.
                let Some(there) = self
                    .neighbor(place, side)
                    .filter(|_| self.dead_end.is_none())
                else {
                    continue;
                };
                partners.fill(0);
                for option in members(&self.options[place * self.words..][..self.words]) {
                    for (all, more) in partners.iter_mut().zip(rules.partners(option, side)) {
                        *all |= more;
                    }
                }
                for (word, allowed) in partners.iter().enumerate() {
                    self.keep(there, word, *allowed);
                }
            }
        }
    }
}

/// Fills a grid and returns the option of each place, or `None` if no way exists.
///
/// The search always ends, but for difficult rules and large grids it can take very long. Finding
/// out whether a filled grid exists is NP-hard.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::Pcg32;
/// use algorithms::images::tiles::{Rules, fill};
///
/// // A chessboard: the same color never lies next to itself.
/// let rules = Rules::new(vec![1.0, 1.0], |a, b, _side| a != b);
/// let board = fill(&rules, 3, 2, &mut Pcg32::new(1)).unwrap();
/// assert!(board == [0, 1, 0, 1, 0, 1] || board == [1, 0, 1, 0, 1, 0]);
/// ```
#[must_use]
pub fn fill(rules: &Rules, columns: usize, rows: usize, random: &mut Pcg32) -> Option<Vec<usize>> {
    let mut wave = Wave::new(rules, columns, rows, random);
    loop {
        match wave.step(rules, random) {
            Step::Done => return wave.finished(),
            Step::Impossible => return None,
            _ => {}
        }
    }
}

/// Roads on grass: all tiles with a straight road, a bend, a junction or no road, but no road that
/// ends. An edge with a road has the label 1, and the others have 0.
#[must_use]
pub fn roads() -> Vec<Tile> {
    let edges = (0..16_u8).map(|bits| [0, 1, 2, 3].map(|side| bits >> side & 1));
    let tile = |edges: [u8; SIDES]| {
        let weight = match edges.iter().sum() {
            0_u8 => 3.0,
            1 => return None,
            2 if edges[0] == edges[2] => 1.5,
            2 => 1.0,
            _ => 0.3,
        };
        Some(Tile { edges, weight })
    };
    edges.filter_map(tile).collect()
}

/// Roads with the label 1 and rivers with the label 2. Nothing splits, and they only cross on a
/// bridge.
#[must_use]
pub fn roads_and_rivers() -> Vec<Tile> {
    let mut tiles = roads();
    // The empty tile, and all that have two ends.
    tiles.retain(|tile| tile.edges.iter().sum::<u8>() <= 2);
    let river = |tile: &Tile| Tile {
        edges: tile.edges.map(|label| 2 * label),
        weight: tile.weight,
    };
    let rivers: Vec<_> = tiles[1..].iter().map(river).collect();
    tiles.extend(rivers);
    let bridge = |edges| Tile { edges, weight: 0.5 };
    tiles.extend([bridge([1, 2, 1, 2]), bridge([2, 1, 2, 1])]);
    tiles
}

/// Roads with junctions, rivers, bridges, and houses that cover four places each.
///
/// The edges inside a house have the labels 3 to 6, which no other tile has. So the four parts can
/// only come together. The lower right part has a road to its door.
#[must_use]
pub fn village() -> Vec<Tile> {
    let junctions = |tile: &Tile| tile.edges.iter().sum::<u8>() > 2;
    let mut tiles: Vec<_> = roads().into_iter().filter(junctions).collect();
    tiles.extend(roads_and_rivers());
    let house = [[3, 4, 0, 0], [0, 5, 3, 0], [6, 0, 0, 4], [0, 1, 6, 5]];
    tiles.extend(house.map(|edges| Tile { edges, weight: 1.0 }));
    tiles
}

/// A landscape in steps, for example water, sand, grass and forest.
///
/// Each corner of a tile has a level, and the corners of one tile differ by at most one level. So
/// there is always sand between water and grass. The label of an edge is the pair of its corners,
/// `levels` times the left or upper one plus the other one. `calm` is the weight of tiles with four
/// equal corners, compared to the ones with a border. Large numbers give large areas.
///
/// # Panics
///
/// If there are more than 16 levels.
#[must_use]
pub fn land(levels: u8, calm: f64) -> Vec<Tile> {
    assert!(levels <= 16, "the labels of the edges must fit into 8 bits");
    let mut tiles = Vec::new();
    for low in 0..levels {
        for bits in 0..16_u8 {
            // The upper level appears first as the one above `low`, and never twice.
            if bits == 15 || (bits > 0 && low + 1 == levels) {
                continue;
            }
            let [top_left, top_right, low_left, low_right] =
                [0, 1, 2, 3].map(|corner| low + (bits >> corner & 1));
            let label = |a: u8, b: u8| a * levels + b;
            tiles.push(Tile {
                edges: [
                    label(top_right, low_right),
                    label(low_left, low_right),
                    label(top_left, low_left),
                    label(top_left, top_right),
                ],
                weight: match bits {
                    0 => calm,
                    // Two areas that only touch at a point look strange, so they are rare.
                    0b0110 | 0b1001 => 0.1,
                    _ => 1.0,
                },
            });
        }
    }
    tiles
}

/// All small squares of a picture, with rules that let two of them overlap.
///
/// An option of the grid is a whole square of pixels. The square to its right is one pixel further,
/// so both share all columns but one, and they only fit if these pixels are equal.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::Pcg32;
/// use algorithms::images::tiles::{Patterns, fill};
///
/// // Stripes of two colors make a larger picture with stripes.
/// let stripes = Patterns::learn(&[0, 1, 0, 1, 0, 1, 0, 1], 4, 2, false);
/// let grid = fill(stripes.rules(), 9, 5, &mut Pcg32::new(3)).unwrap();
/// let picture = stripes.picture(&grid, 9);
/// assert_eq!(picture.len(), 10 * 6);
/// assert!((0..50).all(|i| picture[i] == picture[i + 10]));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Patterns {
    size: usize,
    /// The pixels of all squares, one square after the other.
    pixels: Vec<u8>,
    rules: Rules,
}

impl Patterns {
    /// Collects the squares of `size` × `size` pixels of a picture. Common ones get more weight.
    ///
    /// The picture goes on at the opposite edge. So there is always a solution: the picture itself,
    /// repeated. `turned` also takes each square in all eight ways to turn and mirror it.
    ///
    /// # Panics
    ///
    /// If the picture has no pixels or no full rows, or if `size` is 0.
    #[must_use]
    pub fn learn(picture: &[u8], width: usize, size: usize, turned: bool) -> Self {
        assert!(
            size > 0 && width > 0 && !picture.is_empty() && picture.len().is_multiple_of(width)
        );
        let height = picture.len() / width;
        let last = size - 1;
        let mut squares: Vec<(Vec<u8>, f64)> = Vec::new();
        for start in 0..picture.len() {
            for way in 0..if turned { 8 } else { 1 } {
                let pixel = |i: usize| {
                    let (mut x, mut y) = (i % size, i / size);
                    if way & 1 > 0 {
                        x = last - x;
                    }
                    if way & 2 > 0 {
                        y = last - y;
                    }
                    if way & 4 > 0 {
                        (x, y) = (y, x);
                    }
                    let (column, row) = (start % width + x, start / width + y);
                    picture[row % height * width + column % width]
                };
                let square: Vec<u8> = (0..size * size).map(pixel).collect();
                match squares.iter_mut().find(|(known, _)| *known == square) {
                    Some((_, count)) => *count += 1.0,
                    None => squares.push((square, 1.0)),
                }
            }
        }
        let overlap = |a: usize, b: usize, side: usize| {
            let (right, down) = if side == 0 { (1, 0) } else { (0, 1) };
            (down..size).all(|y| {
                (right..size).all(|x| {
                    squares[a].0[y * size + x] == squares[b].0[(y - down) * size + x - right]
                })
            })
        };
        let weights = squares.iter().map(|(_, count)| *count).collect();
        let rules = Rules::new(weights, overlap);
        Self {
            size,
            pixels: squares.into_iter().flat_map(|(square, _)| square).collect(),
            rules,
        }
    }

    /// Which squares may overlap.
    #[must_use]
    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// The pixels of one square, row by row.
    #[must_use]
    pub fn square(&self, option: usize) -> &[u8] {
        &self.pixels[option * self.size * self.size..][..self.size * self.size]
    }

    /// Where a pixel of the large picture comes from: a place of the grid, and the number of the
    /// pixel within the square there.
    ///
    /// The grid has fewer places than the picture has pixels, because the squares at the right and
    /// lower edge cover more than one of them.
    #[must_use]
    pub fn source(&self, x: usize, y: usize, columns: usize, rows: usize) -> (usize, usize) {
        let (column, row) = (x.min(columns - 1), y.min(rows - 1));
        (row * columns + column, (y - row) * self.size + x - column)
    }

    /// The picture of a finished grid. It is `size` − 1 pixels wider and higher than the grid.
    #[must_use]
    pub fn picture(&self, grid: &[usize], columns: usize) -> Vec<u8> {
        let rows = grid.len() / columns;
        let (width, height) = (columns + self.size - 1, rows + self.size - 1);
        let pixel = |i: usize| {
            let (place, part) = self.source(i % width, i / width, columns, rows);
            self.square(grid[place])[part]
        };
        (0..width * height).map(pixel).collect()
    }
}
