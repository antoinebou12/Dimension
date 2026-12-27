//! Finds the moment of a collision between two pictures, not only at them.
//!
//! A program that only looks for overlap after each step misses a fast ball: before the step it is
//! in front of the wall, and after the step behind it. Here, both move along straight lines during
//! the step, and an equation gives the first moment at which they touch. For things that also turn,
//! there is no simple equation, and [`advance_box`] goes forward in safe jumps instead.
//!
//! Sources: X. Provot, *Collision and self-collision handling in cloth model dedicated to design
//! garments*, 1997; B. Mirtich, *Impulse-based Dynamic Simulation of Rigid Body Systems*, 1996;
//! C. Ericson, *Real-Time Collision Detection*, 2004.

/// A place or an arrow in the plane.
pub type Vec2 = [f64; 2];

fn minus(a: Vec2, b: Vec2) -> Vec2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// A place that moves along a straight line, from its start at time 0 to its end at time 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    /// Place at time 0.
    pub from: Vec2,
    /// Place at time 1.
    pub to: Vec2,
}

impl Way {
    /// A place that does not move.
    #[must_use]
    pub const fn still(at: Vec2) -> Self {
        Self { from: at, to: at }
    }

    /// The place at a time.
    #[must_use]
    pub fn at(&self, time: f64) -> Vec2 {
        let way = minus(self.to, self.from);
        [self.from[0] + time * way[0], self.from[1] + time * way[1]]
    }

    /// The same way, seen from something else that moves.
    fn seen_from(&self, other: &Self) -> Self {
        Self {
            from: minus(self.from, other.from),
            to: minus(self.to, other.to),
        }
    }
}

/// When and where a point meets an edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Time from 0 to 1.
    pub time: f64,
    /// Where on the edge, from 0 at its first end to 1 at its second end.
    pub along: f64,
}

/// The numbers `[c2, c1, c0]` with `c2·t² + c1·t + c0 = 0` when the point is on the line of the edge.
///
/// The sum is twice the area of the triangle from the edge to the point at time `t`, and an area of
/// zero means that all three are in line.
#[must_use]
pub fn area_equation(point: Way, edge: [Way; 2]) -> [f64; 3] {
    let p = point.seen_from(&edge[0]);
    let e = edge[1].seen_from(&edge[0]);
    let (dp, de) = (minus(p.to, p.from), minus(e.to, e.from));
    [
        cross(de, dp),
        cross(e.from, dp) + cross(de, p.from),
        cross(e.from, p.from),
    ]
}

/// The real solutions of `c2·t² + c1·t + c0 = 0`, without the ones that rounding would spoil.
fn roots([c2, c1, c0]: [f64; 3]) -> [Option<f64>; 2] {
    let inside = c1 * c1 - 4.0 * c2 * c0;
    if inside < 0.0 {
        return [None; 2];
    }
    // Adding numbers with the same sign keeps all digits. The other solution follows from the
    // product of both, which is c0 / c2.
    let q = -0.5 * (c1 + inside.sqrt().copysign(c1));
    [q / c2, c0 / q].map(|t| Some(t).filter(|t| t.is_finite()))
}

/// The first moment at which a moving point touches a moving edge.
///
/// ```
/// use algorithms::mechanics::ccd::{Way, point_edge_hit};
///
/// let ball = Way { from: [0.0, 0.0], to: [4.0, 0.0] };
/// let wall = [Way::still([1.0, -1.0]), Way::still([1.0, 1.0])];
/// let hit = point_edge_hit(ball, wall).unwrap();
/// assert_eq!((hit.time, hit.along), (0.25, 0.5));
/// ```
#[must_use]
pub fn point_edge_hit(point: Way, edge: [Way; 2]) -> Option<Hit> {
    let equation = area_equation(point, edge);
    let on_line = roots(equation);
    // If the point is on the line all the time, it touches an end first, or it starts on the edge.
    let ways = [point, edge[0], edge[1]];
    let size = ways.iter().flat_map(|w| [w.from, w.to]).flatten();
    let size = size.fold(0.0, |most: f64, x| most.max(x.abs()));
    let always = equation.iter().all(|c| c.abs() <= 1e-13 * size * size);
    let meets = |end: &Way| {
        let gap = point.seen_from(end);
        let way = minus(gap.to, gap.from);
        Some(-dot(gap.from, way) / dot(way, way)).filter(|t| t.is_finite())
    };
    let ends = if always {
        [Some(0.0), meets(&edge[0]), meets(&edge[1])]
    } else {
        [None; 3]
    };

    let touches = |time: f64| {
        let [p, a, b] = [point.at(time), edge[0].at(time), edge[1].at(time)];
        let (edge, to_point) = (minus(b, a), minus(p, a));
        let length = dot(edge, edge);
        let along = if length > 0.0 {
            dot(to_point, edge) / length
        } else {
            0.0
        };
        // A little more than the edge, because a point between two edges must not slip through.
        let on_edge = (-1e-9..=1.0 + 1e-9).contains(&along)
            && (length > 0.0 || dot(to_point, to_point) <= 1e-18 * size * size);
        on_edge.then(|| Hit {
            time,
            along: along.clamp(0.0, 1.0),
        })
    };
    on_line
        .into_iter()
        .chain(ends)
        .flatten()
        .filter(|time| (0.0..=1.0).contains(time))
        .filter_map(touches)
        .min_by(|a, b| a.time.total_cmp(&b.time))
}

/// When a moving ball touches a wall that stands still, and the direction away from the wall.
///
/// A ball that already overlaps the wall and comes closer touches it at time 0.
#[must_use]
pub fn ball_wall_hit(center: Way, radius: f64, [a, b]: [Vec2; 2]) -> Option<(f64, Vec2)> {
    let away = |time: f64| {
        let p = center.at(time);
        let edge = minus(b, a);
        let along = (dot(minus(p, a), edge) / dot(edge, edge)).clamp(0.0, 1.0);
        let gap = minus(p, [a[0] + along * edge[0], a[1] + along * edge[1]]);
        let distance = gap[0].hypot(gap[1]);
        (distance, [gap[0] / distance, gap[1] / distance])
    };
    let way = minus(center.to, center.from);
    let closer = |(time, normal): &(f64, Vec2)| time.is_finite() && dot(way, *normal) < 0.0;
    let (distance, normal) = away(0.0);
    // After a bounce, the ball is exactly at the wall. Rounding must not put it behind.
    if distance <= radius * (1.0 + 1e-9) {
        return Some((0.0, normal)).filter(closer);
    }
    // The center of the ball meets a wall that is thicker by the radius: two sides and round ends.
    let edge = minus(b, a);
    let length = edge[0].hypot(edge[1]);
    let sides = [radius, -radius].map(|r| {
        let shift = [-edge[1] / length * r, edge[0] / length * r];
        let side = [a, b].map(|end| Way::still([end[0] + shift[0], end[1] + shift[1]]));
        point_edge_hit(center, side).map(|hit| hit.time)
    });
    let ends = [a, b].map(|end| {
        let gap = minus(center.from, end);
        let equation = [
            dot(way, way),
            2.0 * dot(gap, way),
            dot(gap, gap) - radius * radius,
        ];
        let first = roots(equation)
            .into_iter()
            .flatten()
            .fold(f64::INFINITY, f64::min);
        Some(first).filter(|time| (0.0..=1.0).contains(time))
    });
    sides
        .into_iter()
        .chain(ends)
        .flatten()
        .map(|time| (time, away(time).1))
        .filter(closer)
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// A ball for [`Balls`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ball {
    /// Place of the center.
    pub at: Vec2,
    /// Way per second.
    pub speed: Vec2,
}

/// Balls that bounce between walls and pass through each other.
#[derive(Debug, Clone)]
pub struct Balls {
    /// The balls.
    pub balls: Vec<Ball>,
    /// Radius of every ball, together with half of the thickness of the walls.
    pub radius: f64,
    /// Both ends of each wall.
    pub walls: Vec<[Vec2; 2]>,
}

fn bounce(speed: Vec2, normal: Vec2) -> Vec2 {
    let into = 2.0 * dot(speed, normal);
    [speed[0] - into * normal[0], speed[1] - into * normal[1]]
}

impl Balls {
    /// Moves first and looks for overlap afterwards. Fast balls get through the walls.
    pub fn step_and_look(&mut self, time: f64) {
        for ball in &mut self.balls {
            ball.at = [
                ball.at[0] + time * ball.speed[0],
                ball.at[1] + time * ball.speed[1],
            ];
            for &[a, b] in &self.walls {
                let edge = minus(b, a);
                let along = (dot(minus(ball.at, a), edge) / dot(edge, edge)).clamp(0.0, 1.0);
                let foot = [a[0] + along * edge[0], a[1] + along * edge[1]];
                let gap = minus(ball.at, foot);
                let distance = gap[0].hypot(gap[1]);
                if distance < self.radius && distance > 0.0 {
                    let normal = [gap[0] / distance, gap[1] / distance];
                    ball.at = [
                        foot[0] + self.radius * normal[0],
                        foot[1] + self.radius * normal[1],
                    ];
                    if dot(ball.speed, normal) < 0.0 {
                        ball.speed = bounce(ball.speed, normal);
                    }
                }
            }
        }
    }

    /// Goes from hit to hit within the step. Returns the number of hits.
    ///
    /// A ball that has not used up its time after `most` hits waits for the next step. It never
    /// passes a wall to get there.
    pub fn step_to_hits(&mut self, time: f64, most: usize) -> usize {
        let mut hits = 0;
        for ball in &mut self.balls {
            let mut left = time;
            for _ in 0..most {
                let to = [
                    ball.at[0] + left * ball.speed[0],
                    ball.at[1] + left * ball.speed[1],
                ];
                let way = Way { from: ball.at, to };
                let first = self
                    .walls
                    .iter()
                    .filter_map(|&wall| ball_wall_hit(way, self.radius, wall))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((part, normal)) = first else {
                    ball.at = to;
                    break;
                };
                ball.at = way.at(part);
                ball.speed = bounce(ball.speed, normal);
                left *= 1.0 - part;
                hits += 1;
            }
        }
        hits
    }
}

/// One safe jump of [`advance_box`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jump {
    /// Time from 0 to 1.
    pub time: f64,
    /// Distance between the box and the wall at this time.
    pub distance: f64,
}

/// A box that flies toward a wall on its right and turns, for [`advance_box`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurningBox {
    /// Distance from the middle of the box to the wall at time 0.
    pub distance: f64,
    /// Way toward the wall until time 1.
    pub speed: f64,
    /// Angle at time 0 in radians.
    pub angle: f64,
    /// Turn until time 1 in radians.
    pub turn: f64,
    /// Half width and half height.
    pub half: Vec2,
}

impl TurningBox {
    /// Distance from the closest corner to the wall. It is negative inside the wall.
    #[must_use]
    pub fn gap(&self, time: f64) -> f64 {
        let (sin, cos) = (self.angle + time * self.turn).sin_cos();
        let reach = cos.abs() * self.half[0] + sin.abs() * self.half[1];
        self.distance - time * self.speed - reach
    }

    /// No point of the box ever comes closer to the wall faster than this.
    #[must_use]
    pub fn top_speed(&self) -> f64 {
        self.speed.max(0.0) + self.turn.abs() * self.half[0].hypot(self.half[1])
    }
}

/// Goes forward in jumps that are too short for a collision, until the box is `close` to the wall.
///
/// The last jump has the moment of the collision, or time 1 if there is none. After `most` jumps,
/// the search ends, still in front of the wall.
#[must_use]
pub fn advance_box(shape: &TurningBox, close: f64, most: usize) -> Vec<Jump> {
    let mut jumps = Vec::new();
    let mut time = 0.0;
    for _ in 0..=most {
        let distance = shape.gap(time);
        jumps.push(Jump { time, distance });
        if distance <= close || time >= 1.0 {
            break;
        }
        // Half of the last bit stays free, so rounding cannot put the box into the wall.
        time = (time + (distance - 0.5 * close) / shape.top_speed()).min(1.0);
    }
    jumps
}
