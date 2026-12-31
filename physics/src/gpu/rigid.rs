//! Balls and boxes on the graphics card: what is in the memory, and what happens in a step.

use super::grid::GridSort;
use super::plan::{Pass, Passes, Plan, Role, Work, Write};
use super::{RIGID_COLORS, RIGID_CONTACTS, RIGID_PAIRS, RIGID_SOLVE};
use crate::rigid_solver::{CONTACT_DAMPING_RATIO, CONTACT_HERTZ, MAX_PUSH_SPEED, Softness};
use crate::{CollisionShape, PhysicsConfig, RigidBody};

/// Colors that a contact can have.
const COLORS: usize = 32;
/// Words of a body and of a contact.
const BODY: usize = 16;
const CONTACT: usize = 56;
/// Room for pairs that are close and for contacts, for each body.
const PAIRS_EACH: usize = 16;
const CONTACTS_EACH: usize = 8;
/// Rounds in which contacts look for a color. At the start all contacts are new, later only a few.
const FIRST_ROUNDS: usize = 40;
const LATER_ROUNDS: usize = 10;
const FIRST_STEPS: usize = 3;
/// Places in the buffer `calls`.
const EVERY_PAIR: Work = Work::Call(0);
const EVERY_CONTACT: Work = Work::Call(1);

/// The rules of a [`GpuRigid`] world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuRules {
    /// In m/s².
    pub gravity: [f32; 3],
    /// Seconds of a step. Bodies look for new contacts once in it.
    pub step: f32,
    /// Parts of a step in which the contacts push.
    pub substeps: u32,
    /// Largest friction, as a share of the push.
    pub friction: f32,
    /// Bodies do not get faster than this, in m/s.
    pub fastest: f32,
    /// Share of the spin that is lost per second.
    pub drag: f32,
    /// Contacts are found this far before the touch, in meters.
    pub margin: f32,
}

impl Default for GpuRules {
    fn default() -> Self {
        Self {
            gravity: PhysicsConfig::default().gravity,
            step: 1.0 / 60.0,
            substeps: 6,
            friction: 0.6,
            fastest: 20.0,
            drag: 0.3,
            margin: 0.02,
        }
    }
}

/// What the card found in a step, see [`GpuRigid::learn`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GpuFound {
    /// Pairs of bodies that are close.
    pub pairs: u32,
    /// Pairs that touch, or will soon.
    pub contacts: u32,
    /// Deepest overlap in meters.
    pub depth: f32,
    /// Contacts that got no color, so that nobody solved them.
    pub waiting: u32,
    /// Colors in use.
    pub colors: u32,
}

/// Many balls and boxes that a graphics card moves.
///
/// It takes the bodies of the other solvers of this crate, but only their place, motion, mass and
/// shape. Friction is the same everywhere, nothing bounces, and there are no joints.
///
/// ```
/// use physics::gpu::{GpuRigid, GpuRules};
/// use physics::{CollisionShape, RigidBody};
///
/// let floor = CollisionShape::Box { half_extents: [50.0, 1.0, 50.0] };
/// let ball = CollisionShape::Sphere { radius: 0.5 };
/// let bodies = [
///     RigidBody::kinematic([0.0, -1.0, 0.0], floor),
///     RigidBody::new([0.0, 5.0, 0.0], 1.0, ball),
/// ];
/// // The first body is too large for the grid.
/// let mut world = GpuRigid::new(&bodies, 1, GpuRules::default()).unwrap();
/// // Create everything in `world.plan()` on the card. Then run this list for each step:
/// let passes = world.step();
/// assert!(!passes.is_empty());
/// ```
#[derive(Debug, Clone)]
pub struct GpuRigid {
    rules: GpuRules,
    plan: Plan,
    sort: GridSort,
    kernels: Kernels,
    /// All bodies, and the ones at the start of the list that are too large for the grid.
    count: usize,
    big: usize,
    cell: f32,
    buckets: usize,
    table: usize,
    world: usize,
    bodies: usize,
    shapes: usize,
    found: usize,
    steps: usize,
    /// Colors in use after the step `counted`.
    colors: usize,
    counted: usize,
}

#[derive(Debug, Clone)]
struct Kernels {
    pairs: [usize; 2],
    contacts: [usize; 3],
    colors: [usize; 9],
    solve: [usize; 5],
}

impl Kernels {
    fn new(plan: &mut Plan) -> Self {
        let colors = [
            "reset",
            "call_pairs",
            "call_contacts",
            "keep",
            "bid",
            "settle",
            "count_colors",
            "sum_colors",
            "sort_colors",
        ];
        let solve = ["fall", "repeat_pushes", "press", "travel", "calm"];
        Self {
            pairs: plan.kernels(RIGID_PAIRS, ["enter", "find_pairs"]),
            contacts: plan.kernels(RIGID_CONTACTS, ["forget", "find_contacts", "remember"]),
            colors: plan.kernels(RIGID_COLORS, colors),
            solve: plan.kernels(RIGID_SOLVE, solve),
        }
    }
}

fn bits(numbers: &[f32]) -> Vec<u32> {
    numbers.iter().map(|x| x.to_bits()).collect()
}

/// The structs `Body` of the shaders, and the shapes. Nothing for a shape that they do not know.
fn pack(bodies: &[RigidBody]) -> Option<[Vec<u32>; 2]> {
    let mut states = Vec::with_capacity(BODY * bodies.len());
    let mut shapes = Vec::with_capacity(4 * bodies.len());
    for body in bodies {
        let ([x, y, z], [w, i, j, k]) = (body.x, body.q);
        let ([u, v, s], [p, q, r]) = (body.v, body.omega);
        states.extend([
            x,
            y,
            z,
            body.inv_mass,
            i,
            j,
            k,
            w,
            u,
            v,
            s,
            0.0,
            p,
            q,
            r,
            0.0,
        ]);
        shapes.extend(match body.shape {
            CollisionShape::Box {
                half_extents: [x, y, z],
            } => [x, y, z, 1.0],
            CollisionShape::Sphere { radius: r } => [r, r, r, 0.0],
            _ => return None,
        });
    }
    Some([bits(&states), bits(&shapes)])
}

impl GpuRigid {
    /// The first `big` bodies may be much larger than the others. Everybody is compared with them.
    ///
    /// Returns `None` if a body is neither a ball nor a box.
    #[must_use]
    pub fn new(bodies: &[RigidBody], big: usize, rules: GpuRules) -> Option<Self> {
        let count = bodies.len();
        let [states, forms] = pack(bodies)?;
        let small = bodies.iter().skip(big);
        let widest = small.map(|b| 2.0 * b.shape.bounding_radius());
        let most = CONTACTS_EACH * count;
        let table = 4 * most + 1;
        // Cells that are far apart can share a bucket. With so many of them, that is rare.
        let buckets = (2 * count).next_power_of_two();

        let mut plan = Plan::default();
        let storage = Role::Storage;
        let bodies = plan.filled("bodies", storage, states);
        let shapes = plan.filled("shapes", storage, forms);
        let world = plan.buffer("world", Role::Uniform, 20);
        let found = plan.buffer("found", storage, 8);
        plan.buffer("calls", Role::Calls, 6);
        plan.buffer("cells", storage, count);
        plan.buffer("reach", storage, 4 * count);
        plan.buffer("pairs", storage, 2 * PAIRS_EACH * count);
        let [new, old] = [(); 2].map(|()| plan.buffer("contacts", storage, CONTACT * most));
        plan.also("before", &[old, new]);
        plan.buffer("table", storage, table);
        plan.buffer("taken", storage, count);
        plan.buffer("claims", storage, count);
        plan.buffer("firsts", storage, COLORS + 2);
        plan.buffer("turns", storage, most);
        let numbers: Vec<_> = (0..FIRST_ROUNDS as u32)
            .map(|i| plan.filled("round", Role::Uniform, vec![i, 0, 0, 0]))
            .collect();
        plan.also("color", &numbers[..COLORS]);
        let mut rigid = Self {
            rules,
            sort: GridSort::new(&mut plan, count, buckets),
            kernels: Kernels::new(&mut plan),
            plan,
            count,
            big,
            cell: widest.fold(0.0, f32::max) + 0.05,
            buckets,
            table,
            world,
            bodies,
            shapes,
            found,
            steps: 0,
            colors: COLORS,
            counted: 0,
        };
        rigid.plan.buffers[world].content = rigid.uniform();
        Some(rigid)
    }

    /// Everything that the card needs before the first step.
    #[must_use]
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// Gives the plan away, which has a copy of everything that the card starts with. Afterwards,
    /// [`plan`](Self::plan) is empty.
    #[must_use]
    pub fn take_plan(&mut self) -> Plan {
        std::mem::take(&mut self.plan)
    }

    /// The rules.
    #[must_use]
    pub fn rules(&self) -> &GpuRules {
        &self.rules
    }

    /// Steps so far.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// Numbers of the buffers with the bodies, with their shapes, and with what a step found.
    #[must_use]
    pub fn results(&self) -> [usize; 3] {
        [self.bodies, self.shapes, self.found]
    }

    /// Changes the rules. The card has to do the write before the next step.
    #[must_use]
    pub fn set_rules(&mut self, rules: GpuRules) -> Write {
        self.rules = rules;
        Write {
            buffer: self.world,
            at: 0,
            words: self.uniform(),
        }
    }

    /// The struct `World` of the shaders.
    fn uniform(&self) -> Vec<u32> {
        let rules = &self.rules;
        let time = rules.step / rules.substeps.max(1) as f32;
        // The springs of the solver on the processor. Fixed things hold twice as hard.
        let [soft, hard] = [CONTACT_HERTZ, 2.0 * CONTACT_HERTZ]
            .map(|hertz| Softness::new(hertz, CONTACT_DAMPING_RATIO, time));
        let [x, y, z] = rules.gravity;
        let mut words = Vec::with_capacity(20);
        words.extend(bits(&[x, y, z, time]));
        words.extend(bits(&[soft.bias_rate, soft.mass_scale, soft.impulse_scale]));
        words.extend(bits(&[rules.friction]));
        words.extend(bits(&[hard.bias_rate, hard.mass_scale, hard.impulse_scale]));
        words.extend(bits(&[self.cell]));
        words.extend([self.big as u32, self.buckets as u32]);
        words.extend(bits(&[rules.margin, rules.step, rules.fastest, rules.drag]));
        words.extend(bits(&[MAX_PUSH_SPEED, 0.0]));
        words
    }

    /// Changes some bodies, for example to throw one or to turn a fixed thing.
    ///
    /// Returns `None` if one is neither a ball nor a box, or if there are not so many bodies.
    #[must_use]
    pub fn replace(&self, first: usize, bodies: &[RigidBody]) -> Option<[Write; 2]> {
        if first + bodies.len() > self.count {
            return None;
        }
        let [states, shapes] = pack(bodies)?;
        Some([
            Write {
                buffer: self.bodies,
                at: BODY * first,
                words: states,
            },
            Write {
                buffer: self.shapes,
                at: 4 * first,
                words: shapes,
            },
        ])
    }

    /// Reads what the card found in the step number `steps`, from the last buffer of
    /// [`results`](Self::results). The next steps then know how many colors they need.
    pub fn learn(&mut self, words: &[u32], steps: usize) -> GpuFound {
        let word = |i: usize| words.get(i).copied().unwrap_or_default();
        let found = GpuFound {
            pairs: word(0),
            contacts: word(1),
            depth: word(2) as f32 * 1e-6,
            waiting: word(3),
            colors: word(4),
        };
        if steps >= self.counted {
            self.counted = steps;
            self.colors = found.colors as usize;
        }
        found
    }

    /// Colors to solve. The numbers of the card come back some steps late, and the older they are,
    /// the more colors are added. A color without contacts costs little, but without its color, a
    /// contact would let bodies fall through each other.
    #[must_use]
    pub fn likely_colors(&self) -> usize {
        let age = self.steps.saturating_sub(self.counted);
        (self.colors + 3 + age).min(COLORS)
    }

    /// Everything that the card has to do in the next step.
    #[must_use]
    pub fn step(&mut self) -> Vec<Pass> {
        let mut todo = Passes::new(self.steps % 2);
        self.find(&mut todo);
        self.color(&mut todo);
        self.solve(&mut todo);
        let [forget, _, remember] = self.kernels.contacts;
        todo.run(forget, self.table);
        todo.add(remember, EVERY_CONTACT, 0);
        self.steps += 1;
        todo.list
    }

    /// Finds pairs in the grid, and then where they touch.
    fn find(&self, todo: &mut Passes) {
        let [enter, find_pairs] = self.kernels.pairs;
        let [_, find_contacts, _] = self.kernels.contacts;
        let [reset, call_pairs, call_contacts, ..] = self.kernels.colors;
        todo.run(reset, self.count);
        todo.run(enter, self.count);
        self.sort.sort(todo);
        todo.run(find_pairs, self.count);
        todo.run(call_pairs, 1);
        todo.add(find_contacts, EVERY_PAIR, 0);
        todo.run(call_contacts, 1);
    }

    /// Gives each contact a color, and sorts the contacts by it.
    fn color(&self, todo: &mut Passes) {
        let [_, _, _, keep, bid, settle, count, sum, sort] = self.kernels.colors;
        let rounds = if self.steps < FIRST_STEPS {
            FIRST_ROUNDS
        } else {
            LATER_ROUNDS
        };
        todo.add(keep, EVERY_CONTACT, 0);
        for round in 0..rounds {
            todo.add(bid, EVERY_CONTACT, round);
            todo.add(settle, EVERY_CONTACT, round);
        }
        todo.add(count, EVERY_CONTACT, 0);
        todo.run(sum, 1);
        todo.add(sort, EVERY_CONTACT, 0);
    }

    fn solve(&self, todo: &mut Passes) {
        let [fall, repeat_pushes, press, travel, calm] = self.kernels.solve;
        let (count, colors) = (self.count, self.likely_colors());
        // No color has more contacts than there are bodies. Too many workers cost less than a call
        // whose size the card counts, because browsers check each of those.
        let color_by_color = |todo: &mut Passes, kernel| {
            for color in 0..colors {
                todo.run_round(kernel, count, color);
            }
        };
        for _ in 0..self.rules.substeps.max(1) {
            todo.run(fall, count);
            color_by_color(todo, repeat_pushes);
            color_by_color(todo, press);
            todo.run(travel, count);
            color_by_color(todo, calm);
        }
    }
}
