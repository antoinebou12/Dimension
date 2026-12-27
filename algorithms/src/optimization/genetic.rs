//! A genetic algorithm: good answers have children, and children are mixed and slightly changed.
//!
//! An answer is a row of yes and no, one bit for each question. A group of answers is the first
//! generation. For each child, two parents are chosen in small contests, so better answers have more
//! children. The child takes some bits from one parent and the rest from the other, and a few bits
//! flip by chance. The best answer moves on unchanged.
//!
//! Up to 64 bits fit into one `u64`, so mixing two parents takes three operations:
//! `(a & mask) | (b & !mask)`.
//!
//! The example is a backpack: which things do you take, if you cannot carry all of them?
//! [`Backpack::best`] knows the exact answer, to compare with.
//!
//! Sources:
//! - J. Holland, "Adaptation in Natural and Artificial Systems", 1975, for the method.
//! - D. Goldberg and K. Deb, "A Comparative Analysis of Selection Schemes Used in Genetic
//!   Algorithms", 1991, for contests.
//! - G. Dantzig, "Discrete-Variable Extremum Problems", 1957, for the backpack.

use crate::more_statistic::Pcg32;

/// Something that could go into the backpack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    /// Its weight, in whole numbers.
    pub weight: u32,
    /// What it is worth.
    pub value: u32,
}

/// Things to choose from, and how much the backpack can hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backpack {
    items: Vec<Item>,
    limit: u32,
}

impl Backpack {
    /// Takes at most 64 items, one for each bit. `None` if there are more.
    #[must_use]
    pub fn new(items: &[Item], limit: u32) -> Option<Self> {
        (items.len() <= 64).then(|| Self {
            items: items.to_vec(),
            limit,
        })
    }

    /// Weight and value of a choice. Bit `i` says whether item `i` is in.
    #[must_use]
    pub fn sums(&self, choice: u64) -> (u64, u64) {
        let taken = self.items.iter().enumerate();
        taken
            .filter(|(i, _)| choice >> i & 1 == 1)
            .fold((0, 0), |(weight, value), (_, item)| {
                (
                    weight + u64::from(item.weight),
                    value + u64::from(item.value),
                )
            })
    }

    /// The value of a choice that fits. A choice that is too heavy gets a negative number, and the
    /// heavier it is, the worse. So the search finds its way back from there.
    #[must_use]
    pub fn score(&self, choice: u64) -> f64 {
        let (weight, value) = self.sums(choice);
        let limit = u64::from(self.limit);
        if weight <= limit {
            value as f64
        } else {
            -((weight - limit) as f64)
        }
    }

    /// The best choice of all.
    ///
    /// For each weight, it keeps the best choice among the first items. One more item either stays
    /// out, or it goes in on top of the best choice for the weight that is left. This takes
    /// O(items · limit) steps instead of trying all 2ⁿ choices.
    #[must_use]
    pub fn best(&self) -> u64 {
        // More than everything together is never needed.
        let whole: u64 = self.items.iter().map(|item| u64::from(item.weight)).sum();
        let limit = whole.min(u64::from(self.limit)) as usize;
        let mut best = vec![(0_u64, 0_u64); limit + 1];
        for (i, item) in self.items.iter().enumerate() {
            let weight = item.weight as usize;
            // From the top, so that no item goes in twice.
            for room in (weight..=limit).rev() {
                let (value, choice) = best[room - weight];
                let value = value + u64::from(item.value);
                if value > best[room].0 {
                    best[room] = (value, choice | 1 << i);
                }
            }
        }
        best[limit].1
    }
}

/// How two parents share the bits of a child.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mixing {
    /// The bits before a random place come from one parent, the bits after it from the other. Good
    /// if neighbors belong together.
    OneCut,
    /// The bits between two random places come from one parent.
    TwoCuts,
    /// Each bit comes from either parent, as if by a coin. Good if the order means nothing, as in a
    /// backpack.
    Coins,
}

impl Mixing {
    /// Draws which bits come from the first parent.
    fn mask(self, bits: u32, random: &mut Pcg32) -> u64 {
        // All bits below a place between the first and the last one.
        let mut below = || (1_u64 << (1 + random.below(bits.max(2) - 1))) - 1;
        match self {
            Self::OneCut => below(),
            Self::TwoCuts => below() ^ below(),
            Self::Coins => random.next_u64(),
        }
    }
}

/// How a generation follows from the one before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rules {
    /// How parents share the bits of a child.
    pub mixing: Mixing,
    /// The chance that a child has two parents. Otherwise it starts as a copy of one.
    pub mixed: f64,
    /// The chance of each bit to flip.
    pub mutation: f64,
    /// How many random answers compete to become a parent. With 1, everybody has the same chance.
    pub rivals: u32,
    /// How many of the best answers move on unchanged.
    pub keep: usize,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            mixing: Mixing::Coins,
            mixed: 0.9,
            mutation: 0.02,
            rivals: 3,
            keep: 1,
        }
    }
}

/// Where an answer comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Birth {
    /// Places of its parents in the generation before.
    pub parents: [usize; 2],
    /// The bits that it has from the first parent.
    pub from_first: u64,
    /// The bits that flipped.
    pub flipped: u64,
}

/// One answer with its score.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Member {
    /// The answer, one bit for each question.
    pub bits: u64,
    /// How good it is.
    pub score: f64,
    /// Where it comes from. The first generation has no parents.
    pub birth: Option<Birth>,
}

/// A generation of answers, sorted from the best to the worst.
#[derive(Debug, Clone)]
pub struct Population {
    members: Vec<Member>,
    children: Vec<Member>,
    bits: u32,
    random: Pcg32,
}

impl Population {
    /// Starts with random answers of `bits` bits.
    ///
    /// # Panics
    /// If there are more than 64 bits, or nobody in the population.
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::genetic::{Population, Rules};
    ///
    /// // The more bits are set, the better.
    /// let score = |bits: u64| f64::from(bits.count_ones());
    /// let mut population = Population::new(40, 20, 1, score);
    /// for _ in 0..60 {
    ///     population.next(&Rules::default(), score);
    /// }
    /// assert_eq!(population.best().bits, (1 << 20) - 1);
    /// ```
    #[must_use]
    pub fn new(count: usize, bits: u32, seed: u64, score: impl Fn(u64) -> f64) -> Self {
        assert!(bits <= 64, "an answer has at most 64 bits");
        assert!(count > 0, "somebody has to be there");
        let mut random = Pcg32::new(seed);
        let used = used(bits);
        let members = (0..count).map(|_| {
            let bits = random.next_u64() & used;
            Member {
                bits,
                score: score(bits),
                birth: None,
            }
        });
        let mut members: Vec<_> = members.collect();
        sort(&mut members);
        Self {
            members,
            children: Vec::with_capacity(count),
            bits,
            random,
        }
    }

    /// Replaces the generation by the next one.
    pub fn next(&mut self, rules: &Rules, score: impl Fn(u64) -> f64) {
        let count = self.members.len();
        self.children.clear();
        for (i, &member) in self.members.iter().take(rules.keep).enumerate() {
            let birth = Birth {
                parents: [i; 2],
                from_first: u64::MAX,
                flipped: 0,
            };
            self.children.push(Member {
                birth: Some(birth),
                ..member
            });
        }
        while self.children.len() < count {
            let birth = self.breed(rules);
            let [a, b] = birth.parents.map(|parent| self.members[parent].bits);
            let bits = ((a & birth.from_first) | (b & !birth.from_first)) ^ birth.flipped;
            self.children.push(Member {
                bits,
                score: score(bits),
                birth: Some(birth),
            });
        }
        std::mem::swap(&mut self.members, &mut self.children);
        sort(&mut self.members);
    }

    /// Draws the parents of a child, which bits it gets from whom, and which bits flip.
    fn breed(&mut self, rules: &Rules) -> Birth {
        let count = self.members.len() as u32;
        // The members are sorted, so the winner of a contest is the one with the lowest place.
        let mut contest = || {
            let rivals = (0..rules.rivals.max(1)).map(|_| self.random.below(count));
            rivals.min().unwrap_or(0) as usize
        };
        let mut parents = [contest(), contest()];
        let from_first = if self.random.unit() < rules.mixed {
            rules.mixing.mask(self.bits, &mut self.random)
        } else {
            parents[1] = parents[0];
            u64::MAX
        };
        let flips = (0..self.bits).filter(|_| self.random.unit() < rules.mutation);
        Birth {
            parents,
            from_first,
            flipped: flips.fold(0, |all, bit| all | 1 << bit),
        }
    }

    /// The best answer.
    #[must_use]
    pub fn best(&self) -> &Member {
        &self.members[0]
    }

    /// All answers, from the best to the worst.
    #[must_use]
    pub fn members(&self) -> &[Member] {
        &self.members
    }

    /// The share of answers that have a bit set. At 0 or 1, everybody agrees, and only a mutation
    /// can bring back the other choice.
    #[must_use]
    pub fn share(&self, bit: u32) -> f64 {
        let set = self.members.iter().filter(|m| m.bits >> bit & 1 == 1);
        set.count() as f64 / self.members.len() as f64
    }
}

/// The lowest `bits` bits.
fn used(bits: u32) -> u64 {
    u64::MAX.checked_shr(64 - bits).unwrap_or(0)
}

fn sort(members: &mut [Member]) {
    members.sort_by(|a, b| b.score.total_cmp(&a.score));
}
