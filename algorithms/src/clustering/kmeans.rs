//! K-means: k centers that stand for all points, so that the squared distances are small.
//!
//! Two steps take turns. Every point joins its nearest center, and then every center moves to the
//! average of its points. Each step makes the sum of the squared distances smaller or leaves it as
//! it is, so the rounds come to an end. One round of the plain version computes the distance from
//! every point to every center. [`Rounds`] gives the same answer to the last bit, but it remembers
//! how far away the centers are at least, and skips most of that work.
//!
//! Points and centers are flat slices: all coordinates of the first one, then of the second one.

use crate::more_statistic::Pcg32;
use std::fmt;

/// [`kmeans`] stops after this many rounds. Most data needs fewer than 50.
pub const MAX_ROUNDS: usize = 300;

/// Larger coordinates are an error, because their squares would not fit into an `f64`.
pub const LARGEST: f64 = 1e100;

/// Finds `k` groups of points that are close together.
///
/// The centers start at points that [`plus_plus`] picks, and [`Rounds`] moves them until they rest.
/// The result is good, but it is not always the best one. If it matters, call the function a few
/// times with the same generator and keep the result with the smallest spread.
///
/// # Errors
///
/// [`BadInput`] if `k` is 0 or larger than the number of points, if a point is incomplete, or if a
/// coordinate is not a number.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::Pcg32;
/// use algorithms::clustering::kmeans::kmeans;
///
/// // Four points in 2D: two near (0, 0) and two near (9, 9).
/// let points = [0.0, 1.0, 9.0, 8.0, 0.0, -1.0, 9.0, 10.0];
/// let found = kmeans(&points, 2, 2, &mut Pcg32::new(1))?;
/// assert_eq!(found.labels[0], found.labels[2]);
/// assert_eq!(found.labels[1], found.labels[3]);
/// assert_ne!(found.labels[0], found.labels[1]);
/// assert_eq!(found.spread, 4.0); // each point is 1 away from its center
/// # Ok::<(), algorithms::clustering::kmeans::BadInput>(())
/// ```
pub fn kmeans(
    points: &[f64],
    dimensions: usize,
    k: usize,
    random: &mut Pcg32,
) -> Result<Clusters, BadInput> {
    let start = plus_plus(points, dimensions, k, random)?;
    let mut run = Rounds::new(points, dimensions, start)?;
    let mut rounds = 0;
    loop {
        run.assign();
        rounds += 1;
        if !run.move_centers() || rounds == MAX_ROUNDS {
            return Ok(run.finish(rounds));
        }
    }
}

/// The groups that k-means found.
#[derive(Debug, Clone, PartialEq)]
pub struct Clusters {
    /// The group of each point, from 0 to k − 1.
    pub labels: Vec<u32>,
    /// The centers of the groups, one after the other.
    pub centers: Vec<f64>,
    /// The sum of the squared distances from the points to their centers. K-means makes it small.
    pub spread: f64,
    /// How often the points looked for their nearest center.
    pub rounds: usize,
    /// How many distances the rounds computed. The plain version needs points × k in each round.
    pub distances: u64,
}

/// Why there are no groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadInput {
    /// There must be at least one group.
    NoGroups,
    /// There are more groups than points.
    TooManyGroups {
        /// Number of groups.
        k: usize,
        /// Number of points.
        points: usize,
    },
    /// The numbers do not divide into points with this many coordinates.
    Incomplete {
        /// How many numbers there are.
        values: usize,
        /// Coordinates of each point.
        dimensions: usize,
    },
    /// This value is not a number, or it is larger than [`LARGEST`].
    BadValue {
        /// Its place in the slice.
        index: usize,
    },
}

impl fmt::Display for BadInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoGroups => write!(f, "there must be at least one group"),
            Self::TooManyGroups { k, points } => {
                write!(f, "{points} points cannot fill {k} groups")
            }
            Self::Incomplete { values, dimensions } => {
                write!(
                    f,
                    "{values} values are not points with {dimensions} coordinates"
                )
            }
            Self::BadValue { index } => write!(f, "value {index} is not a usable number"),
        }
    }
}

impl std::error::Error for BadInput {}

/// Checks a list of points and returns their number.
pub(super) fn check(points: &[f64], dimensions: usize, k: usize) -> Result<usize, BadInput> {
    if dimensions == 0 || !points.len().is_multiple_of(dimensions) {
        return Err(BadInput::Incomplete {
            values: points.len(),
            dimensions,
        });
    }
    // The comparison is also false for NaN.
    let usable = |v: &f64| v.abs() <= LARGEST;
    if let Some(index) = points.iter().position(|v| !usable(v)) {
        return Err(BadInput::BadValue { index });
    }
    let count = points.len() / dimensions;
    match k {
        0 => Err(BadInput::NoGroups),
        k if k > count => Err(BadInput::TooManyGroups { k, points: count }),
        _ => Ok(count),
    }
}

/// A simple start: `k` different points of the list, all equally likely.
///
/// Two of them often land in the same group of points, and then another group has none.
///
/// # Errors
///
/// [`BadInput`], as for [`kmeans`].
pub fn random_points(
    points: &[f64],
    dimensions: usize,
    k: usize,
    random: &mut Pcg32,
) -> Result<Vec<f64>, BadInput> {
    let count = check(points, dimensions, k)?;
    // Floyd's trick picks k different numbers below `count` without a list of all numbers.
    let mut chosen: Vec<usize> = Vec::with_capacity(k);
    for last in count - k..count {
        let pick = below(last + 1, random);
        chosen.push(if chosen.contains(&pick) { last } else { pick });
    }
    let coordinates = |&i: &usize| &points[i * dimensions..][..dimensions];
    Ok(chosen.iter().flat_map(coordinates).copied().collect())
}

/// A better start: each new center is a point that is probably far away from the centers so far.
///
/// The chance of a point is proportional to its squared distance to the nearest center. After this
/// start alone, the spread is on average at most 8 (ln k + 2) times as large as the best one.
/// Arthur and Vassilvitskii, *k-means++: The Advantages of Careful Seeding*, 2007.
///
/// # Errors
///
/// [`BadInput`], as for [`kmeans`].
pub fn plus_plus(
    points: &[f64],
    dimensions: usize,
    k: usize,
    random: &mut Pcg32,
) -> Result<Vec<f64>, BadInput> {
    let count = check(points, dimensions, k)?;
    let mut centers = Vec::with_capacity(k * dimensions);
    let mut nearest = vec![f64::INFINITY; count];
    let mut next = below(count, random);
    loop {
        let center = &points[next * dimensions..][..dimensions];
        centers.extend_from_slice(center);
        if centers.len() == k * dimensions {
            return Ok(centers);
        }
        let mut total = 0.0;
        for (point, nearest) in points.chunks_exact(dimensions).zip(&mut nearest) {
            *nearest = nearest.min(squared_distance(point, center));
            total += *nearest;
        }
        next = pick_by_weight(&nearest, total, random);
    }
}

/// The place of one weight. The chance of each is its part of the total.
fn pick_by_weight(weights: &[f64], total: f64, random: &mut Pcg32) -> usize {
    let mut left = total * random.unit();
    let mut last = None;
    for (i, &weight) in weights.iter().enumerate() {
        if weight > 0.0 {
            last = Some(i);
            left -= weight;
            if left < 0.0 {
                break;
            }
        }
    }
    // If every weight is 0, all points lie on centers, and one is as good as the other.
    last.unwrap_or_else(|| below(weights.len(), random))
}

/// A whole number below `limit`, which may need more than 32 bits.
fn below(limit: usize, random: &mut Pcg32) -> usize {
    match u32::try_from(limit) {
        Ok(limit) => random.below(limit) as usize,
        Err(_) => (random.unit() * limit as f64) as usize,
    }
}

/// The plain version from given centers: every point asks every center in every round.
///
/// It is here to read and to compare. [`Rounds`] does the same with less work. Lloyd, *Least
/// Squares Quantization in PCM*, written in 1957 and printed in 1982.
///
/// # Errors
///
/// [`BadInput`], as for [`kmeans`]. The centers follow the same rules as the points.
pub fn lloyd(
    points: &[f64],
    dimensions: usize,
    mut centers: Vec<f64>,
    max_rounds: usize,
) -> Result<Clusters, BadInput> {
    let k = check(&centers, dimensions, 1)?;
    let count = check(points, dimensions, k)?;
    let mut labels = vec![0; count];
    let mut search = Search::new(k, dimensions);
    let mut before = centers.clone();
    let mut members = vec![0; k];
    let mut rounds = 0;
    while rounds < max_rounds {
        search.load(&centers, dimensions);
        for (point, label) in points.chunks_exact(dimensions).zip(&mut labels) {
            *label = search.nearest_two(point).0 as u32;
        }
        rounds += 1;
        before.copy_from_slice(&centers);
        move_to_averages(
            points,
            dimensions,
            &mut labels,
            &before,
            &mut centers,
            &mut members,
        );
        if centers == before {
            break;
        }
    }
    Ok(Clusters {
        spread: spread(points, dimensions, &centers, &labels),
        labels,
        centers,
        rounds,
        distances: (rounds * count * k) as u64,
    })
}

/// The rounds of k-means one step at a time, with bounds that make most distances unnecessary.
///
/// Every point keeps two numbers. Its own center is not farther away than the upper bound, and no
/// other center is closer than the lower bound. If the centers move a little, the bounds move by
/// the same length (this is the triangle inequality). As long as the upper bound is smaller, the
/// point stays where it is, and nobody has to look at the centers.
///
/// Hamerly, *Making k-means Even Faster*, 2010. The paper keeps the sums of the groups and changes
/// them when a point moves. Here, each round adds them up again, so the centers are the same as in
/// [`lloyd`] to the last bit.
///
/// # Examples
///
/// ```
/// use algorithms::clustering::kmeans::Rounds;
///
/// let points = [0.0, 1.0, 10.0, 11.0];
/// let mut run = Rounds::new(&points, 1, vec![0.0, 1.0])?;
/// run.assign();
/// assert_eq!(run.labels(), [0, 1, 1, 1]);
/// while run.move_centers() {
///     run.assign();
/// }
/// assert_eq!(run.labels(), [0, 0, 1, 1]);
/// assert_eq!(run.centers(), [0.5, 10.5]);
/// # Ok::<(), algorithms::clustering::kmeans::BadInput>(())
/// ```
#[derive(Debug, Clone)]
pub struct Rounds<'a> {
    points: &'a [f64],
    dimensions: usize,
    centers: Vec<f64>,
    labels: Vec<u32>,
    upper: Vec<f64>,
    lower: Vec<f64>,
    /// Half of the distance from each center to the nearest other center.
    half_gaps: Vec<f64>,
    distances: u64,
    // Space that every round uses again.
    search: Search,
    before: Vec<f64>,
    members: Vec<usize>,
    moves: Vec<f64>,
}

/// Distances are rounded in the 16th digit. This part of a bound is more than all these errors
/// together, so a point is never skipped by mistake.
const SLACK: f64 = 1e-9;

impl<'a> Rounds<'a> {
    /// Starts from given centers. No point has a group yet.
    ///
    /// # Errors
    ///
    /// [`BadInput`], as for [`kmeans`]. The centers follow the same rules as the points.
    pub fn new(points: &'a [f64], dimensions: usize, centers: Vec<f64>) -> Result<Self, BadInput> {
        let k = check(&centers, dimensions, 1)?;
        let count = check(points, dimensions, k)?;
        let mut new = Self {
            points,
            dimensions,
            labels: vec![0; count],
            upper: vec![f64::INFINITY; count],
            lower: vec![0.0; count],
            half_gaps: vec![0.0; k],
            distances: 0,
            search: Search::new(k, dimensions),
            before: centers.clone(),
            members: vec![0; k],
            moves: vec![0.0; k],
            centers,
        };
        new.measure_gaps();
        Ok(new)
    }

    /// The first step of a round: every point joins its nearest center. If two are equally near,
    /// it takes the first one.
    pub fn assign(&mut self) {
        self.search.load(&self.centers, self.dimensions);
        let k = self.half_gaps.len() as u64;
        for (i, point) in self.points.chunks_exact(self.dimensions).enumerate() {
            if self.is_settled(i) {
                continue;
            }
            // The upper bound may just be too careful. One distance makes it exact.
            let own = self.labels[i] as usize;
            let center = &self.centers[own * self.dimensions..][..self.dimensions];
            self.upper[i] = squared_distance(point, center).sqrt() * (1.0 + SLACK);
            self.distances += 1;
            if self.is_settled(i) {
                continue;
            }
            let (nearest, first, second) = self.search.nearest_two(point);
            self.distances += k;
            self.labels[i] = nearest as u32;
            self.upper[i] = first.sqrt() * (1.0 + SLACK);
            self.lower[i] = second.sqrt() * (1.0 - SLACK);
        }
    }

    /// Whether the bounds prove that no center is closer to this point than its own one.
    ///
    /// Either all others are farther away than the lower bound says. Or the point is closer to its
    /// center than half of the way to the next center, and then it is on this side of the border.
    #[inline]
    #[must_use]
    pub fn is_settled(&self, point: usize) -> bool {
        let gap = self.half_gaps[self.labels[point] as usize];
        self.upper[point] < self.lower[point].max(gap)
    }

    /// The second step of a round: every center moves to the average of its points. Returns
    /// whether any center moved. If none did, k-means is ready.
    ///
    /// A center without points jumps to the point that is farthest from its own center.
    pub fn move_centers(&mut self) -> bool {
        self.before.copy_from_slice(&self.centers);
        let jumped = move_to_averages(
            self.points,
            self.dimensions,
            &mut self.labels,
            &self.before,
            &mut self.centers,
            &mut self.members,
        );
        if self.centers == self.before {
            return false;
        }
        self.measure_gaps();
        if jumped {
            // This is rare. The next step starts without knowledge.
            self.upper.fill(f64::INFINITY);
            self.lower.fill(0.0);
            return true;
        }
        self.move_bounds();
        true
    }

    /// Makes the bounds wider, because the centers have moved.
    fn move_bounds(&mut self) {
        let old = self.before.chunks_exact(self.dimensions);
        let new = self.centers.chunks_exact(self.dimensions);
        // The two longest moves. A point does not care about the move of its own center here.
        let (mut far, mut longest, mut second) = (0, 0.0, 0.0);
        for (j, (old, new)) in old.zip(new).enumerate() {
            let length = squared_distance(old, new).sqrt() * (1.0 + SLACK);
            self.moves[j] = length;
            if length > longest {
                (far, longest, second) = (j as u32, length, longest);
            } else if length > second {
                second = length;
            }
        }
        let bounds = self.upper.iter_mut().zip(&mut self.lower);
        for ((upper, lower), &label) in bounds.zip(&self.labels) {
            *upper += self.moves[label as usize];
            *lower -= if label == far { second } else { longest };
        }
    }

    fn measure_gaps(&mut self) {
        let k = self.half_gaps.len();
        self.half_gaps.fill(f64::INFINITY);
        for (a, first) in self.centers.chunks_exact(self.dimensions).enumerate() {
            let others = self.centers.chunks_exact(self.dimensions).enumerate();
            for (b, second) in others.skip(a + 1) {
                let half = 0.5 * squared_distance(first, second).sqrt() * (1.0 - SLACK);
                self.half_gaps[a] = self.half_gaps[a].min(half);
                self.half_gaps[b] = self.half_gaps[b].min(half);
            }
        }
        self.distances += (k * (k - 1) / 2) as u64;
    }

    /// The upper and the lower bound of a point.
    #[must_use]
    pub fn bounds(&self, point: usize) -> (f64, f64) {
        (self.upper[point], self.lower[point])
    }

    /// The group of each point.
    #[must_use]
    pub fn labels(&self) -> &[u32] {
        &self.labels
    }

    /// The centers, one after the other.
    #[must_use]
    pub fn centers(&self) -> &[f64] {
        &self.centers
    }

    /// How many distances were necessary so far, also those between two centers.
    #[must_use]
    pub fn distances(&self) -> u64 {
        self.distances
    }

    /// The sum of the squared distances from the points to their centers.
    #[must_use]
    pub fn spread(&self) -> f64 {
        spread(self.points, self.dimensions, &self.centers, &self.labels)
    }

    fn finish(self, rounds: usize) -> Clusters {
        Clusters {
            spread: self.spread(),
            labels: self.labels,
            centers: self.centers,
            rounds,
            distances: self.distances,
        }
    }
}

/// How many centers the search handles at the same time.
const LANES: usize = 8;

/// Finds the nearest center of a point.
///
/// The centers lie side by side in blocks of eight: first the eight x, then the eight y, and so on.
/// So the compiler can use instructions that work on several numbers at once. Centers that are
/// infinitely far away fill the last block.
#[derive(Debug, Clone)]
struct Search {
    blocks: Vec<[f64; LANES]>,
}

impl Search {
    fn new(k: usize, dimensions: usize) -> Self {
        Self {
            blocks: vec![[f64::INFINITY; LANES]; k.div_ceil(LANES) * dimensions],
        }
    }

    fn load(&mut self, centers: &[f64], dimensions: usize) {
        for (j, center) in centers.chunks_exact(dimensions).enumerate() {
            let block = &mut self.blocks[j / LANES * dimensions..];
            for (row, &x) in block.iter_mut().zip(center) {
                row[j % LANES] = x;
            }
        }
    }

    /// The nearest center with its squared distance, and the squared distance of the second one.
    #[inline]
    fn nearest_two(&self, point: &[f64]) -> (usize, f64, f64) {
        let (mut nearest, mut first, mut second) = (0, f64::INFINITY, f64::INFINITY);
        for (number, block) in self.blocks.chunks_exact(point.len()).enumerate() {
            let mut squared = [0.0; LANES];
            for (x, row) in point.iter().zip(block) {
                for (sum, center) in squared.iter_mut().zip(row) {
                    let difference = x - center;
                    *sum += difference * difference;
                }
            }
            // Without branches, because no computer can guess which center is the nearest.
            for (lane, squared) in squared.into_iter().enumerate() {
                let closer = squared < first;
                let other = if closer { first } else { squared };
                second = if other < second { other } else { second };
                first = if closer { squared } else { first };
                nearest = if closer {
                    LANES * number + lane
                } else {
                    nearest
                };
            }
        }
        (nearest, first, second)
    }
}

/// Moves every center from `before` to the average of its points. Returns whether an empty group
/// took a point.
fn move_to_averages(
    points: &[f64],
    dimensions: usize,
    labels: &mut [u32],
    before: &[f64],
    centers: &mut [f64],
    members: &mut [usize],
) -> bool {
    members.fill(0);
    centers.fill(0.0);
    for (point, &label) in points.chunks_exact(dimensions).zip(&*labels) {
        members[label as usize] += 1;
        let sums = &mut centers[label as usize * dimensions..][..dimensions];
        for (sum, x) in sums.iter_mut().zip(point) {
            *sum += x;
        }
    }
    let places = centers
        .chunks_exact_mut(dimensions)
        .zip(before.chunks_exact(dimensions));
    for ((center, before), &count) in places.zip(&*members) {
        if count == 0 {
            center.copy_from_slice(before);
        }
        for sum in center {
            *sum /= count.max(1) as f64;
        }
    }
    let mut jumped = false;
    for (group, _) in members.iter().enumerate().filter(|&(_, &count)| count == 0) {
        let (mut farthest, mut distance) = (0, 0.0);
        for (i, point) in points.chunks_exact(dimensions).enumerate() {
            let own = &centers[labels[i] as usize * dimensions..][..dimensions];
            let squared = squared_distance(point, own);
            if squared > distance {
                (farthest, distance) = (i, squared);
            }
        }
        // If every point lies on its center, the empty group cannot help anybody.
        if distance > 0.0 {
            labels[farthest] = group as u32;
            let point = &points[farthest * dimensions..][..dimensions];
            centers[group * dimensions..][..dimensions].copy_from_slice(point);
            jumped = true;
        }
    }
    jumped
}

/// The sum of the squared distances from the points to the centers of their groups.
fn spread(points: &[f64], dimensions: usize, centers: &[f64], labels: &[u32]) -> f64 {
    let own = |&label: &u32| &centers[label as usize * dimensions..][..dimensions];
    let pairs = points.chunks_exact(dimensions).zip(labels);
    pairs
        .map(|(p, label)| squared_distance(p, own(label)))
        .sum()
}

#[inline]
fn squared_distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

/// The corners of the area in 2D that is nearer to one center than to all others.
///
/// The area is cut out of a rectangle from `low` to `high`. All cells together are the Voronoi
/// diagram of the centers. Each other center cuts off one side of the polygon, so a cell costs k
/// cuts. If two centers are in the same place, both get the same cell.
///
/// # Panics
///
/// If there is no center with this number.
///
/// # Examples
///
/// ```
/// use algorithms::clustering::kmeans::cell_2d;
///
/// let left = cell_2d(&[1.0, 1.0, 3.0, 1.0], 0, [0.0, 0.0], [4.0, 2.0]);
/// assert_eq!(left, [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);
/// ```
#[must_use]
pub fn cell_2d(centers: &[f64], group: usize, low: [f64; 2], high: [f64; 2]) -> Vec<[f64; 2]> {
    let (centers, _) = centers.as_chunks::<2>();
    let own = centers[group];
    let mut cell = vec![low, [high[0], low[1]], high, [low[0], high[1]]];
    let mut cut = Vec::new();
    for other in centers {
        let normal = [other[0] - own[0], other[1] - own[1]];
        let middle = [0.5 * (other[0] + own[0]), 0.5 * (other[1] + own[1])];
        // Negative on the side of the own center.
        let side = |p: [f64; 2]| normal[0] * (p[0] - middle[0]) + normal[1] * (p[1] - middle[1]);
        cut.clear();
        for (i, &to) in cell.iter().enumerate() {
            let from = cell[(i + cell.len() - 1) % cell.len()];
            let (a, b) = (side(from), side(to));
            if (a <= 0.0) != (b <= 0.0) {
                let t = a / (a - b);
                cut.push([0, 1].map(|axis| from[axis] + t * (to[axis] - from[axis])));
            }
            if b <= 0.0 {
                cut.push(to);
            }
        }
        std::mem::swap(&mut cell, &mut cut);
    }
    cell
}
