//! Where the hand of an arm is, found in two ways, and how each joint moves it.
//!
//! This is forward kinematics: the angles of the joints are known, and the pose of the hand is
//! wanted. Both ways multiply one pose per joint.
//!
//! - **Denavit and Hartenberg** put a frame on every link, so that four numbers lead from one frame
//!   to the next: turn around z, move along z, move along x, turn around x. See [`Link`].
//! - The **product of exponentials** needs no frames on the links. It takes the arm in one known
//!   pose and writes down the axis of each joint there as a [`Screw`]. Then it turns the arm around
//!   these axes, starting with the last joint, so that the axes of the others have not moved yet.
//!
//! Both cost O(n) for n joints. Their results are the same, up to rounding.
//!
//! Sources: J. Denavit and R. Hartenberg, "A Kinematic Notation for Lower-Pair Mechanisms Based on
//! Matrices", 1955; R. Brockett, "Robotic Manipulators and the Product of Exponentials Formula",
//! 1984; K. Lynch and F. Park, "Modern Robotics", 2017, chapters 4 and 5.

use std::f64::consts::{FRAC_PI_2, PI};

use super::pose::{Pose, add, cross, scaled, turn_around};

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

/// One row of a table of Denavit and Hartenberg: a joint and the link that it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    /// Shift along x in meters: the distance between the axes of this joint and the next.
    pub a: f64,
    /// Turn around x in radians: the angle between these two axes.
    pub alpha: f64,
    /// Shift along the axis of the joint, in meters.
    pub d: f64,
    /// Turn around the axis of the joint, in radians.
    pub theta: f64,
    /// A sliding joint adds its position to `d`, and a hinge adds it to `theta`.
    pub slides: bool,
    /// The smallest and the largest position of the joint.
    pub range: [f64; 2],
}

impl Link {
    /// A hinge that can turn as far as `most` in both directions.
    #[must_use]
    pub const fn hinge(a: f64, alpha: f64, d: f64, most: f64) -> Self {
        Self {
            a,
            alpha,
            d,
            theta: 0.0,
            slides: false,
            range: [-most, most],
        }
    }

    /// The four numbers θ, d, a and α at a position of the joint, in the order in which they are used.
    #[must_use]
    pub fn numbers(&self, position: f64) -> [f64; 4] {
        let (turn, shift) = if self.slides {
            (0.0, position)
        } else {
            (position, 0.0)
        };
        [self.theta + turn, self.d + shift, self.a, self.alpha]
    }

    /// The frame of this link, seen from the frame of the link before.
    #[must_use]
    pub fn pose(&self, position: f64) -> Pose {
        let [theta, d, a, alpha] = self.numbers(position);
        let (st, ct) = theta.sin_cos();
        let (sa, ca) = alpha.sin_cos();
        Pose {
            place: [a * ct, a * st, d],
            turn: [
                [ct, -st * ca, st * sa],
                [st, ct * ca, -ct * sa],
                [0.0, sa, ca],
            ],
        }
    }

    /// Where the frame is on its way, after `moves` of the four moves. At 1.5, for example, the turn
    /// around z is done, and half of the shift along z.
    #[must_use]
    pub fn partly(&self, position: f64, moves: f64) -> Pose {
        let [theta, d, a, alpha] = self.numbers(position);
        let part = |k: f64| (moves - k).clamp(0.0, 1.0);
        let turn = |axis, angle| Pose {
            place: [0.0; 3],
            turn: turn_around(axis, angle),
        };
        let shift = |by| Pose {
            place: by,
            ..Pose::IDENTITY
        };
        turn(Z, part(0.0) * theta)
            .then(&shift(scaled(Z, part(1.0) * d)))
            .then(&shift(scaled(X, part(2.0) * a)))
            .then(&turn(X, part(3.0) * alpha))
    }
}

/// How a joint moves everything behind it: six numbers that contain its axis and where that is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screw {
    /// Direction of the axis of a hinge with length 1, or zeros for a sliding joint.
    pub turn: [f64; 3],
    /// Speed of the point of the arm that is just at the origin.
    pub shift: [f64; 3],
}

impl Screw {
    /// A hinge around an axis of length 1 through a point.
    #[must_use]
    pub fn around(axis: [f64; 3], point: [f64; 3]) -> Self {
        Self {
            turn: axis,
            shift: cross(point, axis),
        }
    }

    /// A joint that slides along a direction of length 1.
    #[must_use]
    pub const fn along(axis: [f64; 3]) -> Self {
        Self {
            turn: [0.0; 3],
            shift: axis,
        }
    }

    /// The motion after the joint has moved by `amount`. This is the exponential of the screw.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::chain::Screw;
    ///
    /// // Half a turn around an upright axis one meter in front of the origin.
    /// let motion = Screw::around([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).pose(std::f64::consts::PI);
    /// let [x, y, z] = motion.point([0.0; 3]);
    /// assert!((x - 2.0).abs() < 1e-12 && y.abs() < 1e-12 && z == 0.0);
    /// ```
    #[must_use]
    pub fn pose(&self, amount: f64) -> Pose {
        if self.turn == [0.0; 3] {
            return Pose {
                place: scaled(self.shift, amount),
                ..Pose::IDENTITY
            };
        }
        let once = cross(self.turn, self.shift);
        let twice = cross(self.turn, once);
        let (sin, cos) = amount.sin_cos();
        Pose {
            place: add(
                scaled(self.shift, amount),
                add(scaled(once, 1.0 - cos), scaled(twice, amount - sin)),
            ),
            turn: turn_around(self.turn, amount),
        }
    }
}

/// An arm: joints and links in a row, from the base to the hand.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chain {
    /// The table of Denavit and Hartenberg.
    pub links: Vec<Link>,
}

impl Chain {
    /// A flat arm with hinges and links of these lengths.
    #[must_use]
    pub fn flat(lengths: &[f64]) -> Self {
        let link = |a: &f64| Link::hinge(*a, 0.0, 0.0, PI);
        Self {
            links: lengths.iter().map(link).collect(),
        }
    }

    /// A waist, a shoulder and an elbow. The upper arm and the forearm have these lengths.
    #[must_use]
    pub fn elbow(height: f64, upper: f64, fore: f64) -> Self {
        Self {
            links: vec![
                Link::hinge(0.0, FRAC_PI_2, height, PI),
                Link::hinge(upper, 0.0, 0.0, PI),
                Link::hinge(fore, 0.0, 0.0, PI),
            ],
        }
    }

    /// An arm that places parts on a table: two upright hinges, a slide and a wrist.
    #[must_use]
    pub fn scara() -> Self {
        Self {
            links: vec![
                Link::hinge(0.325, 0.0, 0.42, 2.6),
                Link::hinge(0.275, PI, 0.0, 2.6),
                Link {
                    slides: true,
                    range: [0.0, 0.22],
                    ..Link::hinge(0.0, 0.0, 0.08, 0.0)
                },
                Link::hinge(0.0, 0.0, 0.06, PI),
            ],
        }
    }

    /// The Puma 560 of 1978, with the numbers of P. Corke's Robotics Toolbox.
    #[must_use]
    pub fn puma560() -> Self {
        let link = |a, alpha, d, [low, high]: [f64; 2]| Link {
            range: [low.to_radians(), high.to_radians()],
            ..Link::hinge(a, alpha, d, 0.0)
        };
        Self {
            links: vec![
                link(0.0, FRAC_PI_2, 0.0, [-160.0, 160.0]),
                link(0.4318, 0.0, 0.0, [-45.0, 225.0]),
                link(0.0203, -FRAC_PI_2, 0.15005, [-225.0, 45.0]),
                link(0.0, FRAC_PI_2, 0.4318, [-110.0, 170.0]),
                link(0.0, -FRAC_PI_2, 0.0, [-100.0, 100.0]),
                link(0.0, 0.0, 0.0, [-180.0, 180.0]),
            ],
        }
    }

    /// The UR5, with the numbers of its maker. Its last three axes do not meet in one point.
    #[must_use]
    pub fn ur5() -> Self {
        Self {
            links: vec![
                Link::hinge(0.0, FRAC_PI_2, 0.089_159, PI),
                Link::hinge(-0.425, 0.0, 0.0, PI),
                Link::hinge(-0.392_25, 0.0, 0.0, PI),
                Link::hinge(0.0, FRAC_PI_2, 0.109_15, PI),
                Link::hinge(0.0, -FRAC_PI_2, 0.094_65, PI),
                Link::hinge(0.0, 0.0, 0.0823, PI),
            ],
        }
    }

    /// An arm with seven hinges, one more than a hand needs. The sizes are those of a KUKA LBR iiwa 7:
    /// three hinges meet in the shoulder, one is the elbow, and three meet in the wrist.
    #[must_use]
    pub fn seven() -> Self {
        let link = |alpha: f64, d, most: f64| Link::hinge(0.0, alpha, d, most.to_radians());
        Self {
            links: vec![
                link(-FRAC_PI_2, 0.34, 170.0),
                link(FRAC_PI_2, 0.0, 120.0),
                link(FRAC_PI_2, 0.4, 170.0),
                link(-FRAC_PI_2, 0.0, 120.0),
                link(-FRAC_PI_2, 0.4, 170.0),
                link(FRAC_PI_2, 0.0, 120.0),
                link(0.0, 0.126, 175.0),
            ],
        }
    }

    /// The frames of the base, of each link and, last, of the hand, all seen from the base.
    ///
    /// Joint `i` moves around or along the z axis of frame `i`. Joints without a position stay at 0.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::chain::Chain;
    /// use std::f64::consts::FRAC_PI_2;
    ///
    /// // The shoulder points up, and the elbow bends back to the ground's direction.
    /// let hand = Chain::flat(&[2.0, 1.0]).frames(&[FRAC_PI_2, -FRAC_PI_2])[2];
    /// assert!((hand.place[0] - 1.0).abs() < 1e-12 && (hand.place[1] - 2.0).abs() < 1e-12);
    /// ```
    #[must_use]
    pub fn frames(&self, positions: &[f64]) -> Vec<Pose> {
        let mut frames = Vec::with_capacity(self.links.len() + 1);
        frames.push(Pose::IDENTITY);
        let mut hand = Pose::IDENTITY;
        for (i, link) in self.links.iter().enumerate() {
            hand = hand.then(&link.pose(positions.get(i).copied().unwrap_or(0.0)));
            frames.push(hand);
        }
        frames
    }

    /// The pose of the hand, by the table of Denavit and Hartenberg.
    #[must_use]
    pub fn hand(&self, positions: &[f64]) -> Pose {
        let links = self.links.iter().zip(positions);
        links.fold(Pose::IDENTITY, |pose, (link, at)| {
            pose.then(&link.pose(*at))
        })
    }

    /// The screw of every joint, and the pose of the hand, both while all joints are at 0.
    #[must_use]
    pub fn screws(&self) -> (Vec<Screw>, Pose) {
        let frames = self.frames(&[]);
        let screws = self.links.iter().zip(&frames).map(|(link, frame)| {
            let axis = frame.direction(Z);
            if link.slides {
                Screw::along(axis)
            } else {
                Screw::around(axis, frame.place)
            }
        });
        (screws.collect(), frames[self.links.len()])
    }

    /// How each joint moves the hand: the speed of the hand and its speed of turning, if this joint
    /// alone moves with speed 1. These are the columns of the Jacobian.
    #[must_use]
    pub fn jacobian(&self, positions: &[f64]) -> Vec<[f64; 6]> {
        let frames = self.frames(positions);
        self.speeds_at(&frames, self.links.len(), frames[self.links.len()].place)
    }

    /// The same for a point of link number `link`, counted from 1. Later joints do not move it.
    #[must_use]
    pub fn speeds_at(&self, frames: &[Pose], link: usize, point: [f64; 3]) -> Vec<[f64; 6]> {
        let joints = self.links.iter().zip(frames).enumerate();
        joints
            .map(|(i, (joint, frame))| {
                let axis = frame.direction(Z);
                let (shift, turn) = if i >= link {
                    ([0.0; 3], [0.0; 3])
                } else if joint.slides {
                    (axis, [0.0; 3])
                } else {
                    let arm = add(point, scaled(frame.place, -1.0));
                    (cross(axis, arm), axis)
                };
                [shift[0], shift[1], shift[2], turn[0], turn[1], turn[2]]
            })
            .collect()
    }
}

/// Multiplies the motions of the screws from the first to the last joint, and then the pose that the
/// hand has while all joints are at 0. The result is that of [`Chain::hand`].
#[must_use]
pub fn product_of_exponentials(screws: &[Screw], home: &Pose, positions: &[f64]) -> Pose {
    let joints = screws.iter().zip(positions).rev();
    // From the back, each screw moves the whole rest of the arm around an axis that stands still.
    joints.fold(*home, |hand, (screw, at)| screw.pose(*at).then(&hand))
}
