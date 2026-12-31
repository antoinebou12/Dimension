//! Jelly, snow, sand, mud, paste and water with one method: particles and a grid (MPM).
//!
//! The particles are pieces of material. Each one knows its place, its speed and how much it is
//! stretched. But they do not know their neighbors. So in each step, they write their mass, their
//! momentum and their forces onto a grid, the grid moves for a moment, and the particles read their
//! new speed from it. Then the grid is wiped clean, so it never gets tangled, however far the
//! material flows. Only the rule from stretch to force differs between jelly and snow.
//!
//! A step costs nine nodes of the grid for each particle, twice, and nothing depends on who touches
//! whom. The price is a short time step: news must not travel farther than one cell in one step.
//!
//! After Hu et al., "A Moving Least Squares Material Point Method" (2018), with snow after
//! Stomakhin et al. (2013) and sand after Klar et al. (2016).

use super::mud::Mud;

/// How a material answers when it is stretched, squeezed or sheared.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Law {
    /// Always goes back to its first shape.
    Jelly,
    /// Springs back from tiny changes and keeps the rest. Pressed snow gets harder by `hardening`.
    Snow {
        /// How fast it gets harder when it is pressed, and softer when it falls apart.
        hardening: f32,
    },
    /// Holds only as long as it is pressed together.
    Sand {
        /// The steepest slope that stays at rest, in radians.
        friction: f32,
    },
    /// Solid up to a limit, and thick liquid above it, like toothpaste.
    Paste {
        /// Shear stress in pascals at which it starts to flow.
        yield_stress: f32,
        /// How strongly it resists when it flows, in pascal seconds.
        viscosity: f32,
    },
    /// Sand and paste in one: solid up to a limit that grows with the pressure, and thick liquid
    /// above it.
    Mud {
        /// Shear stress in pascals that it bears without any pressure. It tears at the same pull.
        cohesion: f32,
        /// Angle of the friction between its grains, in radians.
        friction: f32,
        /// Stress above the limit for a shear rate of one per second, in pascals.
        viscosity: f32,
        /// 1 for a Bingham fluid. Below 1, it gets thinner the faster it is sheared.
        index: f32,
    },
    /// Resists squeezing and quick shearing, and remembers no shape.
    Liquid {
        /// Water has 0.001 pascal seconds, and honey about 10.
        viscosity: f32,
    },
}

/// A material with its mass and its stiffness.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// Kilograms per cubic meter at rest.
    pub density: f32,
    /// How strongly it resists shearing, in pascals (Lamé's μ).
    pub shear: f32,
    /// How strongly it resists a change of volume, in pascals (Lamé's λ).
    pub bulk: f32,
    /// What happens beyond small changes.
    pub law: Law,
}

/// Pressed snow gets at most this many times harder, so that the time step stays useful.
const HARDEST: f32 = 3.0;

impl Material {
    /// A solid from Young's modulus and Poisson's ratio, the numbers in tables of materials.
    #[must_use]
    pub fn solid(density: f32, young: f32, poisson: f32, law: Law) -> Self {
        let shear = young / (2.0 * (1.0 + poisson));
        let bulk = young * poisson / ((1.0 + poisson) * (1.0 - 2.0 * poisson));
        Self {
            density,
            shear,
            bulk,
            law,
        }
    }

    /// Soft jelly.
    #[must_use]
    pub fn jelly() -> Self {
        Self::solid(1000.0, 40_000.0, 0.3, Law::Jelly)
    }

    /// Fresh, slightly wet snow.
    #[must_use]
    pub fn snow() -> Self {
        Self::solid(400.0, 25_000.0, 0.2, Law::Snow { hardening: 10.0 })
    }

    /// Dry sand that stays at rest up to 35 degrees. Its grains are much softer than quartz here.
    #[must_use]
    pub fn sand() -> Self {
        let friction = 35_f32.to_radians();
        Self::solid(1600.0, 120_000.0, 0.2, Law::Sand { friction })
    }

    /// Something like toothpaste.
    #[must_use]
    pub const fn paste() -> Self {
        let law = Law::Paste {
            yield_stress: 400.0,
            viscosity: 20.0,
        };
        Self {
            density: 1000.0,
            shear: 20_000.0,
            bulk: 60_000.0,
            law,
        }
    }

    /// Mud with any amount of water. It is much softer than real mud as long as it does not flow.
    #[must_use]
    pub const fn mud(mud: &Mud) -> Self {
        let law = Law::Mud {
            cohesion: mud.cohesion as f32,
            friction: mud.friction as f32,
            viscosity: mud.viscosity as f32,
            index: mud.index as f32,
        };
        Self {
            density: mud.density as f32,
            shear: 50_000.0,
            bulk: 100_000.0,
            law,
        }
    }

    /// Water, but much easier to squeeze.
    #[must_use]
    pub const fn water() -> Self {
        let law = Law::Liquid { viscosity: 0.001 };
        Self {
            density: 1000.0,
            shear: 0.0,
            bulk: 100_000.0,
            law,
        }
    }

    /// Speed of sound in meters per second. News in the material travels this fast.
    #[must_use]
    pub fn sound(&self) -> f32 {
        let harder = if matches!(self.law, Law::Snow { .. }) {
            HARDEST
        } else {
            1.0
        };
        ((self.bulk + 2.0 * self.shear) * harder / self.density).sqrt()
    }

    /// How much softer or harder snow is than at the start.
    fn hardness(hardening: f32, memory: f32) -> f32 {
        (hardening * (1.0 - memory)).exp().clamp(0.05, HARDEST)
    }

    /// The stress in a particle: `[xx, xy, yy]` in pascals for its volume at rest. Positive numbers
    /// pull together, and negative ones push apart.
    #[must_use]
    pub fn stress(&self, particle: &Particle) -> [f32; 3] {
        let Self { shear, bulk, .. } = *self;
        let [xx, xy, yy] = particle.shape;
        match self.law {
            // Neo-Hookean: the volume enters with its logarithm, so nothing can shrink to a point.
            Law::Jelly => {
                let volume = (xx * yy - xy * xy).max(1e-4).ln() / 2.0;
                [
                    shear * (xx - 1.0) + bulk * volume,
                    shear * xy,
                    shear * (yy - 1.0) + bulk * volume,
                ]
            }
            Law::Snow { hardening } => {
                let ([a, b], direction) = stretches(particle.shape);
                let hard = Self::hardness(hardening, particle.memory);
                let pressure = bulk * (a * b - 1.0) * a * b;
                let along = |s: f32| hard * (2.0 * shear * (s - 1.0) * s + pressure);
                compose([along(a), along(b)], direction)
            }
            // Both use the logarithm of the stretch, because it treats half and double alike.
            Law::Sand { .. } | Law::Paste { .. } | Law::Mud { .. } => {
                let ([a, b], direction) = stretches(particle.shape);
                let (a, b) = (a.ln(), b.ln());
                let along = |e: f32| 2.0 * shear * e + bulk * (a + b);
                compose([along(a), along(b)], direction)
            }
            // The stress in the liquid itself, times its volume now compared to the one at rest.
            Law::Liquid { viscosity } => {
                let fullness = particle.memory.max(0.5);
                let pressure = bulk * (particle.memory - 1.0).max(0.0);
                let [a, b, c, d] = particle.change;
                [
                    (2.0 * viscosity * a - pressure) / fullness,
                    viscosity * (b + c) / fullness,
                    (2.0 * viscosity * d - pressure) / fullness,
                ]
            }
        }
    }

    /// Stretches a particle by its `change` for a while, and lets go of what the material does not hold.
    pub fn deform(&self, particle: &mut Particle, time: f32) {
        let [a, b, c, d] = particle.change;
        let [a, b, c, d] = [1.0 + time * a, time * b, time * c, 1.0 + time * d];
        if let Law::Liquid { .. } = self.law {
            particle.memory /= (a * d - b * c).max(0.1);
            return;
        }
        // The new shape is the change, times the old shape, times the turned change.
        let [xx, xy, yy] = particle.shape;
        let (left, right) = (
            [a * xx + b * xy, a * xy + b * yy],
            [c * xx + d * xy, c * xy + d * yy],
        );
        particle.shape = [
            left[0] * a + left[1] * b,
            left[0] * c + left[1] * d,
            right[0] * c + right[1] * d,
        ];
        if self.law != Law::Jelly {
            self.flow(particle, time);
        }
    }

    /// The part that stays: the particle forgets stretch that would need too much force.
    fn flow(&self, particle: &mut Particle, time: f32) {
        let ([a, b], direction) = stretches(particle.shape);
        let new = match self.law {
            Law::Jelly | Law::Liquid { .. } => return,
            Law::Snow { .. } => {
                // Snow springs back from 2.5 percent of pressing and 0.75 percent of pulling.
                let keep = |s: f32| s.clamp(1.0 - 0.025, 1.0 + 0.0075);
                particle.memory = (particle.memory * a * b / (keep(a) * keep(b))).clamp(0.6, 20.0);
                [keep(a), keep(b)]
            }
            Law::Sand { friction } => {
                // Room that opened between the grains has to close first, before they press again.
                let (a, b) = (
                    a.ln() + particle.memory / 2.0,
                    b.ln() + particle.memory / 2.0,
                );
                let volume = a + b;
                particle.memory = volume.max(0.0);
                if volume >= 0.0 {
                    [1.0, 1.0]
                } else {
                    // Mohr and Coulomb: shear is at most the pressure times the sine of the angle. On a
                    // slope, that holds up to this angle. What slides already has less friction.
                    let shear = (a - b) / 2.0;
                    let most =
                        -friction.sin() * (self.bulk + self.shear) * volume / (2.0 * self.shear);
                    let shear = shear.clamp(-most, most);
                    [(volume / 2.0 + shear).exp(), (volume / 2.0 - shear).exp()]
                }
            }
            Law::Paste {
                yield_stress,
                viscosity,
            } => {
                let (a, b) = (a.ln(), b.ln());
                let stress = self.shear * (a - b);
                let limit = if stress > yield_stress {
                    // What is above the limit fades. A large viscosity makes that slow.
                    let k = self.shear * time / viscosity.max(1e-6);
                    (stress + k * yield_stress) / (1.0 + k) / stress
                } else {
                    1.0
                };
                let (middle, shear) = (f32::midpoint(a, b), limit * (a - b) / 2.0);
                [(middle + shear).exp(), (middle - shear).exp()]
            }
            Law::Mud {
                cohesion,
                friction,
                viscosity,
                index,
            } => {
                let shift = particle.memory / 2.0;
                let (a, b) = (a.ln() + shift, b.ln() + shift);
                // Pulled apart by more than its cohesion, it tears, and the gap has to close first.
                let stiff = self.bulk + self.shear;
                let volume = (a + b).min(cohesion / stiff);
                particle.memory = a + b - volume;
                let stress = self.shear * (a - b);
                let limit = cohesion * friction.cos() - stiff * volume * friction.sin();
                let share = if stress > limit {
                    (limit + creep(stress - limit, self.shear * time, viscosity, index)) / stress
                } else {
                    1.0
                };
                let shear = share * (a - b) / 2.0;
                [(volume / 2.0 + shear).exp(), (volume / 2.0 - shear).exp()]
            }
        };
        particle.shape = compose([new[0] * new[0], new[1] * new[1]], direction);
    }
}

/// What is left of a stress above the limit after a moment. The flow lets go of `fade` pascals for
/// each unit of shear, and the viscosity holds against it.
///
/// The rate r solves viscosity·rⁿ + fade·r = above.
pub(super) fn creep(above: f32, fade: f32, viscosity: f32, index: f32) -> f32 {
    let viscosity = viscosity.max(1e-6);
    if index == 1.0 {
        return above * viscosity / (viscosity + fade);
    }
    let half = 0.5 * above;
    let mut rate = (half / fade.max(1e-9)).min((half / viscosity).powf(1.0 / index));
    rate = rate.max(1e-9);
    for _ in 0..6 {
        let thick = viscosity * rate.powf(index);
        let slope = index * thick / rate + fade;
        rate = (rate + (above - thick - fade * rate) / slope).max(0.1 * rate);
    }
    (above - fade * rate).clamp(0.0, above)
}

/// The largest and the smallest stretch of a shape, and where the largest one points. The direction
/// is given with twice its angle, because a stretch to the left is also one to the right.
fn stretches([xx, xy, yy]: [f32; 3]) -> ([f32; 2], [f32; 2]) {
    let (middle, half) = (f32::midpoint(xx, yy), (xx - yy) / 2.0);
    let reach = (half * half + xy * xy).sqrt();
    let direction = if reach > 1e-12 {
        [half / reach, xy / reach]
    } else {
        [1.0, 0.0]
    };
    (
        [
            (middle + reach).max(1e-6).sqrt(),
            (middle - reach).max(1e-6).sqrt(),
        ],
        direction,
    )
}

/// The opposite of [`stretches`]: a symmetric matrix from its two values and the direction.
fn compose([a, b]: [f32; 2], [cos, sin]: [f32; 2]) -> [f32; 3] {
    let (middle, half) = (f32::midpoint(a, b), (a - b) / 2.0);
    [middle + half * cos, half * sin, middle - half * cos]
}

/// A piece of material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    /// Place in meters from the lower left corner of the box.
    pub place: [f32; 2],
    /// Speed in meters per second.
    pub speed: [f32; 2],
    /// How the speed changes around the particle: `[x along x, x along y, y along x, y along y]`.
    pub change: [f32; 4],
    /// Remembered stretch as `F·Fᵀ`: `[xx, xy, yy]`, with `[1, 0, 1]` at rest. It has no rotation,
    /// because turning costs no force.
    pub shape: [f32; 3],
    /// Snow: volume that it lost for good, compared to 1. Sand and mud: room between the grains.
    /// Liquid: how full its surroundings are, with 1 at rest.
    pub memory: f32,
    /// Number of the material.
    pub material: usize,
}

impl Particle {
    /// A particle at rest that is not stretched.
    #[must_use]
    pub const fn new(place: [f32; 2], speed: [f32; 2], material: usize, law: Law) -> Self {
        let memory = if matches!(law, Law::Sand { .. } | Law::Mud { .. }) {
            0.0
        } else {
            1.0
        };
        Self {
            place,
            speed,
            change: [0.0; 4],
            shape: [1.0, 0.0, 1.0],
            memory,
            material,
        }
    }
}

/// One piece of a material that gets pulled and pushed by its sides, with nothing around it.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::mpm::{Material, StretchTest};
///
/// let [mut jelly, mut snow] = [Material::jelly(), Material::snow()].map(StretchTest::new);
/// for test in [&mut jelly, &mut snow] {
///     assert!(test.pull_to([0.9, 1.0])[0] < 0.0, "it pushes back");
/// }
/// // Jelly is as before when the sides come back. Snow stays flat, so it pulls at them.
/// assert!(jelly.pull_to([1.0, 1.0])[0].abs() < 100.0);
/// assert!(snow.pull_to([1.0, 1.0])[0] > 100.0);
/// ```
#[derive(Debug, Clone)]
pub struct StretchTest {
    /// The material and how it is stretched.
    pub particle: Particle,
    material: Material,
    size: [f32; 2],
}

impl StretchTest {
    /// A square at rest.
    #[must_use]
    pub fn new(material: Material) -> Self {
        Self {
            particle: Particle::new([0.0; 2], [0.0; 2], 0, material.law),
            material,
            size: [1.0; 2],
        }
    }

    /// Pulls or pushes the sides to a new width and height, compared to 1, in small steps. Returns
    /// the stress in x and y in pascals. Negative numbers push outward.
    ///
    /// Both sizes must be more than 0.
    pub fn pull_to(&mut self, size: [f32; 2]) -> [f32; 2] {
        let ratio = [0, 1].map(|k| size[k] / self.size[k]);
        let far = ratio[0].ln().abs().max(ratio[1].ln().abs());
        let steps = (far / 5e-4).ceil().max(1.0);
        // One unit of stretch takes one second.
        let time = (far / steps).max(1e-6);
        let factor = ratio.map(|ratio| ratio.powf(1.0 / steps));
        for _ in 0..steps as usize {
            self.particle.change = [(factor[0] - 1.0) / time, 0.0, 0.0, (factor[1] - 1.0) / time];
            self.material.deform(&mut self.particle, time);
        }
        self.size = size;
        // From the volume at rest to the volume now.
        let volume = size[0] * size[1];
        let [xx, _, yy] = self.material.stress(&self.particle);
        [xx / volume, yy / volume]
    }

    /// Width and height that the material remembers. At `[1, 1]`, it is content with its size.
    /// A liquid has no such memory.
    #[must_use]
    pub fn remembered(&self) -> [f32; 2] {
        [self.particle.shape[0].sqrt(), self.particle.shape[2].sqrt()]
    }
}

/// A hard disc that pushes the material away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Disc {
    /// Center in meters.
    pub center: [f32; 2],
    /// Radius in meters.
    pub radius: f32,
    /// How fast it moves. The caller moves the center.
    pub speed: [f32; 2],
}

/// Nodes of the grid beyond each wall.
const BORDER: usize = 2;
/// Particles along each side of a cell in a new block.
const PER_SIDE: f32 = 2.0;

/// One place of the grid: speed in x and y, mass, and how full its surroundings are. While the
/// particles write, the first two are momentum and the last one is volume.
pub type Node = [f32; 4];

/// A box with materials inside.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::mpm::{Material, Mpm};
///
/// // A block of sand falls apart into a heap. The same block of jelly keeps its shape.
/// let height = |material| {
///     let mut world = Mpm::new(64, 24, 0.025);
///     let material = world.add_material(material);
///     world.add_block(material, [0.6, 0.0], [1.0, 0.4]);
///     for _ in 0..80 {
///         world.advance(1.0 / 60.0);
///     }
///     world.particles.iter().fold(0.0_f32, |top, p| top.max(p.place[1]))
/// };
/// assert!(height(Material::sand()) < 0.3);
/// assert!(height(Material::jelly()) > 0.33);
/// ```
#[derive(Debug, Clone)]
pub struct Mpm {
    columns: usize,
    rows: usize,
    cell: f32,
    materials: Vec<Material>,
    /// All pieces of material.
    pub particles: Vec<Particle>,
    /// Hard discs in the box.
    pub discs: Vec<Disc>,
    /// Pulls at everything, in meters per second squared.
    pub gravity: [f32; 2],
    /// How strongly walls and discs hold what slides along them. 0 is ice.
    pub friction: f32,
    /// If the material sticks to the walls, as liquids do.
    pub sticky: bool,
    /// Nodes row by row from below. The first node is [`Mpm::BORDER`] cells left of and below the corner.
    pub nodes: Vec<Node>,
    /// The part of the surroundings of each node that is inside of the box, in x and in y.
    room: [Vec<f32>; 2],
}

/// Two numbers between -0.5 and 0.5 that look random but fill the square evenly. They are the last
/// digits of the multiples of two numbers that no fraction comes close to.
fn scatter(number: usize) -> [f32; 2] {
    [0.754_877_7, 0.569_840_3].map(|x| (number as f32 * x).fract() - 0.5)
}

/// The weights of three nodes in a row, for a particle that is `at` cells away from the first one.
/// This is the quadratic B-spline: smooth, never negative, and with the sum 1.
#[must_use]
pub fn weights(at: f32) -> [f32; 3] {
    let (a, b, c) = (1.5 - at, at - 1.0, at - 0.5);
    [0.5 * a * a, 0.75 - b * b, 0.5 * c * c]
}

impl Mpm {
    /// Nodes of the grid beyond each wall.
    pub const BORDER: usize = BORDER;

    /// An empty box with cells of the same size, in meters.
    #[must_use]
    pub fn new(columns: usize, rows: usize, cell: f32) -> Self {
        // A node on a wall has half of its surroundings in the box, and its neighbors nearly
        // everything or nothing. The numbers are areas under the B-spline.
        let room = |cells: usize| {
            let mut room = vec![1.0; cells + 1 + 2 * BORDER];
            let last = room.len() - 1;
            for (k, share) in [
                (0, 1.0),
                (BORDER - 1, 1.0 / 48.0),
                (BORDER, 0.5),
                (BORDER + 1, 47.0 / 48.0),
            ] {
                room[k] = share;
                room[last - k] = share;
            }
            room
        };
        Self {
            columns,
            rows,
            cell,
            materials: Vec::new(),
            particles: Vec::new(),
            discs: Vec::new(),
            gravity: [0.0, -9.81],
            friction: 0.5,
            sticky: false,
            nodes: vec![[0.0; 4]; (columns + 1 + 2 * BORDER) * (rows + 1 + 2 * BORDER)],
            room: [room(columns), room(rows)],
        }
    }

    /// Width and height of the box in meters.
    #[must_use]
    pub fn size(&self) -> [f32; 2] {
        [
            self.columns as f32 * self.cell,
            self.rows as f32 * self.cell,
        ]
    }

    /// Nodes in a row of the grid, with the ones beyond the walls.
    #[must_use]
    pub const fn stride(&self) -> usize {
        self.columns + 1 + 2 * BORDER
    }

    /// Adds a material and returns its number.
    pub fn add_material(&mut self, material: Material) -> usize {
        self.materials.push(material);
        self.materials.len() - 1
    }

    /// The materials, by their numbers.
    #[must_use]
    pub fn materials(&self) -> &[Material] {
        &self.materials
    }

    /// Changes a material. What the particles remember stays.
    pub fn set_material(&mut self, number: usize, material: Material) {
        self.materials[number] = material;
    }

    /// Fills a rectangle with particles, four for each cell.
    pub fn add_block(&mut self, material: usize, min: [f32; 2], max: [f32; 2]) {
        self.add(material, min, max, [0.0; 2], |_| true);
    }

    /// Fills a disc with particles that start with a speed.
    pub fn add_ball(&mut self, material: usize, center: [f32; 2], radius: f32, speed: [f32; 2]) {
        let [low, high] = [-radius, radius].map(|r| [center[0] + r, center[1] + r]);
        self.add(material, low, high, speed, |[x, y]| {
            (x - center[0]).hypot(y - center[1]) <= radius
        });
    }

    fn add(
        &mut self,
        material: usize,
        min: [f32; 2],
        max: [f32; 2],
        speed: [f32; 2],
        inside: impl Fn([f32; 2]) -> bool,
    ) {
        let law = self.materials[material].law;
        let gap = self.cell / PER_SIDE;
        let count = |k: usize| ((max[k] - min[k]) / gap).round().max(0.0) as usize;
        // Rows in line with the grid cross its lines together, and when sand and paste spread, gaps
        // open between the rows. So they start a little out of line. Water has to start evenly,
        // because it presses where its points are close together.
        let shift = match law {
            Law::Sand { .. } | Law::Paste { .. } | Law::Mud { .. } => 0.5,
            Law::Jelly | Law::Snow { .. } | Law::Liquid { .. } => 0.0,
        };
        for j in 0..count(1) {
            for i in 0..count(0) {
                let [a, b] = scatter(self.particles.len()).map(|x| 0.5 + shift * x);
                let place = [min[0] + (i as f32 + a) * gap, min[1] + (j as f32 + b) * gap];
                if inside(place) {
                    self.particles
                        .push(Particle::new(place, speed, material, law));
                }
            }
        }
    }

    /// Area of a particle at rest in square meters.
    #[must_use]
    pub fn area(&self) -> f32 {
        (self.cell / PER_SIDE).powi(2)
    }

    /// The longest step that is safe. Sound may cross 0.45 cells in it.
    #[must_use]
    pub fn longest_step(&self) -> f32 {
        let mut longest = f32::INFINITY;
        for material in &self.materials {
            longest = longest.min(0.45 * self.cell / material.sound());
            // Thick liquids also spread their speed from cell to cell.
            if let Law::Liquid { viscosity } = material.law {
                longest = longest
                    .min(material.density * self.cell * self.cell / (8.0 * viscosity.max(1e-6)));
            }
        }
        longest
    }

    /// Moves everything by `time` seconds in as many safe steps as needed, and returns their number.
    pub fn advance(&mut self, time: f32) -> usize {
        let steps = (time / self.longest_step()).ceil().max(1.0);
        for _ in 0..steps as usize {
            self.step(time / steps);
        }
        steps as usize
    }

    /// One step: write, move the grid, read.
    pub fn step(&mut self, time: f32) {
        self.write_grid(time);
        self.move_grid(time);
        self.read_grid(time);
    }

    /// The first of the nine nodes around a particle, and the weights in x and y.
    fn around(&self, place: [f32; 2]) -> (usize, [f32; 2], [[f32; 3]; 2]) {
        let at = place.map(|x| x / self.cell + BORDER as f32);
        let first = at.map(|x| (x - 0.5).floor());
        let from = [at[0] - first[0], at[1] - first[1]];
        (
            first[1] as usize * self.stride() + first[0] as usize,
            from,
            from.map(weights),
        )
    }

    /// The particles write their mass, their momentum and their forces onto the empty grid.
    pub fn write_grid(&mut self, time: f32) {
        self.nodes.fill([0.0; 4]);
        let stride = self.stride();
        let area = self.area();
        // For these weights, a force between a particle and a node grows with the distance in cells.
        let pull = -time * area * 4.0 / self.cell;
        for p in &self.particles {
            let material = &self.materials[p.material];
            let mass = material.density * area;
            let [xx, xy, yy] = material.stress(p);
            // Speed changes around the particle, and so does the force. Both are linear, so one
            // matrix holds them together.
            let turn = p.change.map(|c| c * mass * self.cell);
            let matrix = [
                turn[0] + pull * xx,
                turn[1] + pull * xy,
                turn[2] + pull * xy,
                turn[3] + pull * yy,
            ];
            let momentum = [mass * p.speed[0], mass * p.speed[1]];
            let (first, from, [wx, wy]) = self.around(p.place);
            for (j, wy) in wy.iter().enumerate() {
                let dy = j as f32 - from[1];
                let row = &mut self.nodes[first + j * stride..][..3];
                for (i, (node, wx)) in row.iter_mut().zip(&wx).enumerate() {
                    let dx = i as f32 - from[0];
                    let given = [
                        momentum[0] + matrix[0] * dx + matrix[1] * dy,
                        momentum[1] + matrix[2] * dx + matrix[3] * dy,
                        mass,
                        area,
                    ];
                    for (n, g) in node.iter_mut().zip(given) {
                        *n += wx * wy * g;
                    }
                }
            }
        }
    }

    /// The grid turns momentum into speed, adds gravity, and stops at walls and discs.
    pub fn move_grid(&mut self, time: f32) {
        let stride = self.stride();
        let whole = self.cell * self.cell;
        // Nobody may cross more than half a cell in one step.
        let limit = 0.5 * self.cell / time;
        let (right, top) = (self.columns + BORDER, self.rows + BORDER);
        for (k, node) in self.nodes.iter_mut().enumerate() {
            let mass = node[2];
            if mass <= 0.0 {
                continue;
            }
            let (i, j) = (k % stride, k / stride);
            let mut speed = [
                node[0] / mass + time * self.gravity[0],
                node[1] / mass + time * self.gravity[1],
            ];
            let place = [i, j].map(|n| (n as f32 - BORDER as f32) * self.cell);
            for disc in &self.discs {
                let away = [place[0] - disc.center[0], place[1] - disc.center[1]];
                let far = away[0].hypot(away[1]);
                if far < disc.radius {
                    let normal = away.map(|a| a / far.max(1e-6));
                    let relative = [speed[0] - disc.speed[0], speed[1] - disc.speed[1]];
                    let slid = slide(relative, normal, self.friction);
                    speed = [slid[0] + disc.speed[0], slid[1] + disc.speed[1]];
                }
            }
            let walls = [
                (i <= BORDER, [1.0, 0.0]),
                (i >= right, [-1.0, 0.0]),
                (j <= BORDER, [0.0, 1.0]),
                (j >= top, [0.0, -1.0]),
            ];
            for (_, normal) in walls.into_iter().filter(|w| w.0) {
                speed = if self.sticky {
                    [0.0; 2]
                } else {
                    slide(speed, normal, self.friction)
                };
            }
            let fast = speed[0].hypot(speed[1]);
            let share = if fast > limit { limit / fast } else { 1.0 };
            let fullness = node[3] / (whole * self.room[0][i] * self.room[1][j]);
            *node = [share * speed[0], share * speed[1], mass, fullness];
        }
    }

    /// The particles read their new speed, move with it, and get stretched by it.
    pub fn read_grid(&mut self, time: f32) {
        let stride = self.stride();
        let [width, height] = self.size();
        let mut particles = std::mem::take(&mut self.particles);
        for p in &mut particles {
            let (first, from, [wx, wy]) = self.around(p.place);
            // Sums over the nine nodes: the plain one, and the ones with the distance in x and y.
            let (mut sum, mut by_x, mut by_y) = ([0.0; 4], [0.0; 4], [0.0; 4]);
            for (j, wy) in wy.iter().enumerate() {
                let dy = j as f32 - from[1];
                let row = &self.nodes[first + j * stride..][..3];
                for (i, (node, wx)) in row.iter().zip(&wx).enumerate() {
                    let (w, dx) = (wx * wy, i as f32 - from[0]);
                    for k in 0..4 {
                        sum[k] += w * node[k];
                        by_x[k] += w * dx * node[k];
                        by_y[k] += w * dy * node[k];
                    }
                }
            }
            let slope = 4.0 / self.cell;
            p.speed = [sum[0], sum[1]];
            p.change = [
                slope * by_x[0],
                slope * by_y[0],
                slope * by_x[1],
                slope * by_y[1],
            ];
            p.place = [p.place[0] + time * sum[0], p.place[1] + time * sum[1]];
            let material = &self.materials[p.material];
            if matches!(material.law, Law::Liquid { .. }) {
                p.memory = sum[3];
            }
            material.deform(p, time);
            for disc in &self.discs {
                let away = [p.place[0] - disc.center[0], p.place[1] - disc.center[1]];
                let far = away[0].hypot(away[1]).max(1e-6);
                if far < disc.radius {
                    p.place = [0, 1].map(|k| disc.center[k] + away[k] * disc.radius / far);
                }
            }
            p.place = [p.place[0].clamp(0.0, width), p.place[1].clamp(0.0, height)];
        }
        self.particles = particles;
    }
}

/// Speed along a surface. Nothing goes in, and friction slows it down.
fn slide(speed: [f32; 2], normal: [f32; 2], friction: f32) -> [f32; 2] {
    let into = speed[0] * normal[0] + speed[1] * normal[1];
    if into >= 0.0 {
        return speed;
    }
    let along = [speed[0] - into * normal[0], speed[1] - into * normal[1]];
    let fast = along[0].hypot(along[1]);
    let share = (1.0 + friction * into / fast.max(1e-9)).max(0.0);
    [share * along[0], share * along[1]]
}
