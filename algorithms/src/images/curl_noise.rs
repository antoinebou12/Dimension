//! Curl noise: a random flow for smoke and dust that never piles up.
//!
//! Random directions at each place would push many particles into the same spots. So the noise is
//! not used as a speed. In the plane, it is the height of a landscape, and everything moves along
//! the lines of equal height. What flows into a spot has to flow out again, and the formula needs
//! only the slope of the landscape. In space, three noises make a vector instead of a height, and
//! its curl is the flow.
//!
//! Source: R. Bridson, J. Hourihan and M. Nordenstam, *Curl-Noise for Procedural Fluid Flow*, 2007.
//! The noise is the one from K. Perlin, *Improving Noise*, 2002, with its exact slope.

/// The noise repeats after so many squares in each direction. So particles that leave a picture of
/// this size on one side can come back on the other.
pub const PERIOD: u32 = 8;

/// A place or a speed in space.
pub type Vector = [f64; 3];

/// Mixes the numbers of a corner so well that neighbors have nothing in common.
#[inline]
fn hash([x, y, z]: [u32; 3], seed: u32) -> u32 {
    let mut h = x.wrapping_mul(374_761_393) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 15)).wrapping_add(y).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_add(z).wrapping_mul(3_266_489_917);
    h = (h ^ (h >> 16)).wrapping_mul(2_246_822_519);
    h ^ (h >> 15)
}

/// How high the slope at a corner leads at a place that lies `x`, `y` and `z` away from it, and the
/// slope itself. It goes from the middle of a cube to the middle of one of its 12 edges.
#[inline]
fn corner(h: u32, [x, y, z]: Vector) -> (f64, Vector) {
    let a = 1.0 - f64::from(h & 2);
    let b = 1.0 - f64::from(h >> 1 & 2);
    // The high part of a product picks one of three without a division.
    match (u64::from(h >> 3) * 3) >> 29 {
        0 => (a * x + b * y, [a, b, 0.0]),
        1 => (a * x + b * z, [a, 0.0, b]),
        _ => (a * y + b * z, [0.0, a, b]),
    }
}

/// Mixes two heights and their slopes. The share `t` of the second one changes in the direction `k`,
/// and `change` says how fast.
#[inline]
fn mix(a: (f64, Vector), b: (f64, Vector), t: f64, change: f64, k: usize) -> (f64, Vector) {
    let more = b.0 - a.0;
    let mut slope = [0, 1, 2].map(|i| a.1[i] + t * (b.1[i] - a.1[i]));
    slope[k] += change * more;
    (a.0 + t * more, slope)
}

/// Perlin noise in space that repeats after `period` cubes, and its slope in the three directions.
///
/// # Panics
///
/// Panics if the period is not a power of two.
///
/// # Examples
///
/// ```
/// use algorithms::images::curl_noise::perlin;
///
/// let (height, slope) = perlin([0.3, 0.8, 0.5], 8, 1);
/// let (next, _) = perlin([0.3001, 0.8, 0.5], 8, 1);
/// assert!(((next - height) / 0.0001 - slope[0]).abs() < 0.001);
/// ```
#[must_use]
pub fn perlin(place: Vector, period: u32, seed: u32) -> (f64, Vector) {
    assert!(period.is_power_of_two());
    let low = place.map(f64::floor);
    let [x, y, z] = [0, 1, 2].map(|k| place[k] - low[k]);
    // The low bits of a negative number are right, too: -1 is the last cube before the pattern
    // starts again.
    let wrap = |c: i64| c as u32 & (period - 1);
    let [i, j, k] = low.map(|c| [wrap(c as i64), wrap(c as i64 + 1)]);

    // The share of the upper side of the cube in each direction, and how fast it changes.
    let share = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let change = |t: f64| 30.0 * t * t * (t * (t - 2.0) + 1.0);
    let (u, du) = (share(x), change(x));
    let edge = |b: usize, c: usize| {
        let (y, z) = (y - b as f64, z - c as f64);
        let left = corner(hash([i[0], j[b], k[c]], seed), [x, y, z]);
        let right = corner(hash([i[1], j[b], k[c]], seed), [x - 1.0, y, z]);
        mix(left, right, u, du, 0)
    };
    let (v, dv) = (share(y), change(y));
    let side = |c: usize| mix(edge(0, c), edge(1, c), v, dv, 1);
    mix(side(0), side(1), share(z), change(z), 2)
}

fn cross(a: Vector, b: Vector) -> Vector {
    [0, 1, 2].map(|k| a[(k + 1) % 3] * b[(k + 2) % 3] - a[(k + 2) % 3] * b[(k + 1) % 3])
}

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A random flow with swirls of several sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flow {
    /// Another number gives another flow.
    pub seed: u32,
    /// How many sizes of swirls there are, each half as large as the one before.
    pub layers: u32,
    /// The speed of each smaller size compared to the one before.
    pub gain: f64,
}

impl Flow {
    /// The noise with all its layers and its slope.
    fn noise(&self, place: Vector, seed: u32) -> (f64, Vector) {
        let (mut height, mut slope) = (0.0, [0.0; 3]);
        let (mut detail, mut speed) = (1, 1.0);
        for layer in 0..self.layers {
            let scaled = place.map(|x| x * f64::from(detail));
            let seed = seed.wrapping_add(layer.wrapping_mul(7919));
            let (h, s) = perlin(scaled, PERIOD * detail, seed);
            height += speed / f64::from(detail) * h;
            // Half the size and half the height give the same slope.
            slope = [0, 1, 2].map(|k| slope[k] + speed * s[k]);
            detail *= 2;
            speed *= self.gain;
        }
        (height, slope)
    }

    /// The height of the landscape at a place and a time, and its slope.
    #[must_use]
    pub fn height(&self, [x, y]: [f64; 2], time: f64) -> (f64, [f64; 2]) {
        let (height, [dx, dy, _]) = self.noise([x, y, time], self.seed);
        (height, [dx, dy])
    }

    /// The flow in the plane: a quarter turn away from the steepest way, so along a line of equal
    /// height. The steeper it is, the faster it flows.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::images::curl_noise::Flow;
    ///
    /// let flow = Flow { seed: 1, layers: 2, gain: 0.7 };
    /// let (_, slope) = flow.height([2.4, 3.1], 0.0);
    /// let speed = flow.flat([2.4, 3.1], 0.0);
    /// // There is no part of the speed that goes up or down.
    /// assert!((slope[0] * speed[0] + slope[1] * speed[1]).abs() < 1e-12);
    /// ```
    #[must_use]
    pub fn flat(&self, place: [f64; 2], time: f64) -> [f64; 2] {
        let (_, [dx, dy]) = self.height(place, time);
        [dy, -dx]
    }

    /// What happens without the trick: one noise for the speed to the right and another one for the
    /// speed up. It looks similar for a moment, and then the particles pile up.
    #[must_use]
    pub fn unrelated(&self, [x, y]: [f64; 2], time: f64) -> [f64; 2] {
        // The slope of a third direction is a noise of the same strength.
        [1009, 2003].map(|way| self.noise([x, y, time], self.seed.wrapping_add(way)).1[2])
    }

    /// Three noises as a vector, and all their slopes: the vector of row k is the slope of noise k.
    fn potential(&self, place: Vector, time: f64) -> (Vector, [Vector; 3]) {
        // Each noise moves in another direction, so the swirls change and do not just move along.
        const WAYS: [Vector; 3] = [[0.6, 0.0, 0.8], [-0.8, 0.6, 0.0], [0.0, -0.8, -0.6]];
        let all = [0, 1, 2].map(|k| {
            let moved = [0, 1, 2].map(|i| place[i] + time * WAYS[k][i]);
            self.noise(moved, self.seed.wrapping_add(1009 * k as u32))
        });
        (all.map(|(height, _)| height), all.map(|(_, slope)| slope))
    }

    /// The flow in space.
    #[must_use]
    pub fn space(&self, place: Vector, time: f64) -> Vector {
        curl(&self.potential(place, time).1)
    }

    /// The flow in space around a ball. At its surface, the flow only runs along it.
    ///
    /// Close to the ball, the part of the vector that lies along the surface fades out, and only the
    /// part that points away from it is left. The curl of such a vector has no part that goes
    /// through the surface. This is equation 5 of the paper, with the derivative worked out by hand.
    #[must_use]
    pub fn around(&self, place: Vector, time: f64, ball: &Ball) -> Vector {
        let (vector, slopes) = self.potential(place, time);
        let free = curl(&slopes);
        let (away, distance) = ball.away(place);
        let t = (distance - ball.radius) / ball.near;
        if t >= 1.0 {
            return free;
        }
        let t = t.max(0.0);
        let fade = t * (15.0 - t * t * (10.0 - 3.0 * t * t)) / 8.0;
        let change = 15.0 / 8.0 * (1.0 - t * t).powi(2) / ball.near;
        // How the part that points away changes from place to place.
        let turned = [0, 1, 2].map(|i| (0..3).map(|k| away[k] * slopes[k][i]).sum::<f64>());
        let along = cross(away, vector);
        let kept = cross(turned, away);
        [0, 1, 2].map(|k| {
            fade * free[k] + change * along[k] + (1.0 - fade) * (kept[k] - along[k] / distance)
        })
    }
}

fn curl(slopes: &[Vector; 3]) -> Vector {
    [0, 1, 2].map(|k| {
        let (a, b) = ((k + 1) % 3, (k + 2) % 3);
        slopes[b][a] - slopes[a][b]
    })
}

/// A ball in the way of the flow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ball {
    /// Its middle.
    pub center: Vector,
    /// Its radius, which must be positive.
    pub radius: f64,
    /// The swirls feel the ball up to this distance from its surface.
    pub near: f64,
}

impl Ball {
    /// The direction away from the middle and the distance to it.
    fn away(&self, place: Vector) -> (Vector, f64) {
        let from = [0, 1, 2].map(|k| place[k] - self.center[k]);
        let distance = dot(from, from).sqrt().max(1e-9);
        (from.map(|x| x / distance), distance)
    }

    /// A steady wind that parts in front of the ball and closes behind it.
    ///
    /// This is the flow of a fluid without friction, as in textbooks.
    #[must_use]
    pub fn wind(&self, place: Vector, wind: Vector) -> Vector {
        let (away, distance) = self.away(place);
        let part = 0.5 * (self.radius / distance).min(1.0).powi(3);
        let through = 3.0 * dot(wind, away);
        [0, 1, 2].map(|k| wind[k] + part * (wind[k] - through * away[k]))
    }

    /// Moves a place that is inside of the ball to its surface.
    #[must_use]
    pub fn outside(&self, place: Vector) -> Vector {
        let (away, distance) = self.away(place);
        if distance >= self.radius {
            return place;
        }
        [0, 1, 2].map(|k| self.center[k] + self.radius * away[k])
    }
}

/// Moves a place with the flow for a short time. It takes the speed from the middle of the way,
/// so particles stay on their circles much longer than with the speed from the start.
#[must_use]
pub fn advance<const N: usize>(
    place: [f64; N],
    time: f64,
    speed: impl Fn([f64; N]) -> [f64; N],
) -> [f64; N] {
    let go = |v: [f64; N], time: f64| std::array::from_fn(|k| place[k] + time * v[k]);
    go(speed(go(speed(place), 0.5 * time)), time)
}
