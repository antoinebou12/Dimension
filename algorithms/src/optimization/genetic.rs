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

use crate::statistic::Pcg32;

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

/// One circular obstacle in the [`SteeringGa`] arena.
#[derive(Debug, Clone, Copy)]
pub struct Obstacle {
    /// Center `[x, y]` inside `[0, 1]^2`.
    pub pos: [f64; 2],
    /// Radius.
    pub radius: f64,
}

/// One steering agent carrying a 20-step angle genome.
#[derive(Debug, Clone)]
pub struct SteeringAgent {
    /// Heading delta angle per step (radians).
    pub genes: Vec<f64>,
    /// Simulated polyline trajectory points `[x, y]`.
    pub path: Vec<[f64; 2]>,
    /// Scalar fitness score (higher is better).
    pub fitness: f64,
    /// True if the agent reached the target circle.
    pub reached: bool,
    /// True if the agent struck an obstacle or arena wall.
    pub crashed: bool,
}

/// Interactive genetic algorithm evolving 48 agents around two obstacles to a target.
#[derive(Debug, Clone)]
pub struct SteeringGa {
    /// Current generation number.
    pub generation: u32,
    /// Spawn coordinate `[x, y]`.
    pub start: [f64; 2],
    /// Target coordinate `[x, y]`.
    pub target: [f64; 2],
    /// Two circular obstacles blocking the direct line.
    pub obstacles: Vec<Obstacle>,
    /// Population sorted best-first.
    pub agents: Vec<SteeringAgent>,
    /// Mutation rate in `[0, 1]`.
    pub mutation_rate: f64,
    /// History of best fitness per generation.
    pub best_history: Vec<f64>,
    rng: Pcg32,
}

impl SteeringGa {
    /// Creates a new steering arena populated with 48 random agents.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut rng = Pcg32::new(seed);
        let gene_len = 22usize;
        let agents: Vec<SteeringAgent> = (0..48)
            .map(|_| SteeringAgent {
                genes: (0..gene_len)
                    .map(|_| (rng.unit() * 2.0 - 1.0) * 0.65)
                    .collect(),
                path: Vec::new(),
                fitness: 0.0,
                reached: false,
                crashed: false,
            })
            .collect();
        let mut ga = Self {
            generation: 0,
            start: [0.12, 0.50],
            target: [0.88, 0.50],
            obstacles: vec![
                Obstacle {
                    pos: [0.42, 0.44],
                    radius: 0.11,
                },
                Obstacle {
                    pos: [0.64, 0.60],
                    radius: 0.10,
                },
            ],
            agents,
            mutation_rate: 0.14,
            best_history: Vec::new(),
            rng,
        };
        ga.evaluate_all();
        ga
    }

    /// Moves the target circle to `(x, y)` and re-evaluates fitness immediately.
    pub fn set_target(&mut self, x: f64, y: f64) {
        self.target = [x.clamp(0.18, 0.94), y.clamp(0.12, 0.88)];
        self.evaluate_all();
    }

    /// Re-evaluates all agent trajectories and sorts best-first.
    pub fn evaluate_all(&mut self) {
        let step_len = 0.052;
        for agent in &mut self.agents {
            let mut pos = self.start;
            let mut heading = 0.0_f64;
            agent.path.clear();
            agent.path.push(pos);
            agent.reached = false;
            agent.crashed = false;
            let mut min_dist = (pos[0] - self.target[0]).hypot(pos[1] - self.target[1]);
            let mut steps_taken = agent.genes.len();

            for (idx, &delta) in agent.genes.iter().enumerate() {
                heading += delta;
                pos[0] += heading.cos() * step_len;
                pos[1] += heading.sin() * step_len;
                agent.path.push(pos);

                let d_target = (pos[0] - self.target[0]).hypot(pos[1] - self.target[1]);
                min_dist = min_dist.min(d_target);
                if d_target < 0.06 {
                    agent.reached = true;
                    steps_taken = idx + 1;
                    break;
                }
                if pos[0] < 0.02
                    || pos[0] > 0.98
                    || pos[1] < 0.02
                    || pos[1] > 0.98
                    || self
                        .obstacles
                        .iter()
                        .any(|o| (pos[0] - o.pos[0]).hypot(pos[1] - o.pos[1]) < o.radius)
                {
                    agent.crashed = true;
                    steps_taken = idx + 1;
                    break;
                }
            }

            let base = 1.0 / (min_dist + 0.04);
            agent.fitness = if agent.reached {
                base + 22.0 + (agent.genes.len() - steps_taken) as f64 * 0.45
            } else if agent.crashed {
                base * 0.35
            } else {
                base
            };
        }
        self.agents.sort_by(|a, b| b.fitness.total_cmp(&a.fitness));
    }

    /// Runs one evolutionary generation (elitism + tournament selection + crossover + mutation).
    pub fn step_generation(&mut self) {
        self.generation += 1;
        let pop = self.agents.len();
        let gene_len = self.agents[0].genes.len();
        let mut next: Vec<SteeringAgent> = Vec::with_capacity(pop);

        // Keep top 4 elites unchanged.
        for elite in self.agents.iter().take(4) {
            next.push(elite.clone());
        }

        let pick_parent = |rng: &mut Pcg32| -> usize {
            let mut best = rng.below(pop as u32) as usize;
            for _ in 0..3 {
                let c = rng.below(pop as u32) as usize;
                if c < best {
                    best = c;
                }
            }
            best
        };

        while next.len() < pop {
            let pa = pick_parent(&mut self.rng);
            let pb = pick_parent(&mut self.rng);
            let cut = 1 + self.rng.below((gene_len - 1) as u32) as usize;
            let mut genes = Vec::with_capacity(gene_len);
            for g in 0..gene_len {
                let mut val = if g < cut {
                    self.agents[pa].genes[g]
                } else {
                    self.agents[pb].genes[g]
                };
                if self.rng.unit() < self.mutation_rate {
                    val += (self.rng.unit() * 2.0 - 1.0) * 0.48;
                }
                genes.push(val.clamp(-0.95, 0.95));
            }
            next.push(SteeringAgent {
                genes,
                path: Vec::new(),
                fitness: 0.0,
                reached: false,
                crashed: false,
            });
        }
        self.agents = next;
        self.evaluate_all();
        if self.best_history.len() >= 120 {
            self.best_history.remove(0);
        }
        self.best_history.push(self.agents[0].fitness);
    }

    /// Number of agents currently reaching the target.
    #[must_use]
    pub fn reached_count(&self) -> usize {
        self.agents.iter().filter(|a| a.reached).count()
    }

    /// Average fitness across the population.
    #[must_use]
    pub fn mean_fitness(&self) -> f64 {
        self.agents.iter().map(|a| a.fitness).sum::<f64>() / self.agents.len().max(1) as f64
    }
}
