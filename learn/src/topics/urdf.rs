//! Bindings of `algorithms::robots::urdf` for the page about robots as text.

use algorithms::robots::models;
use algorithms::robots::pose::{Pose, roll_pitch_yaw, turn_around};
use algorithms::robots::urdf::{Geometry, Kind, Robot, Shape, solid_moments};
use algorithms::robots::xml::Problem;
use wasm_bindgen::prelude::*;

/// The text of an example: `arm`, `gripper` or `rover`.
#[wasm_bindgen(js_name = urdfExample)]
pub fn example(name: &str) -> Result<String, String> {
    match name {
        "arm" => Ok(models::ARM.into()),
        "gripper" => Ok(models::GRIPPER.into()),
        "rover" => Ok(models::ROVER.into()),
        _ => Err(format!("unknown robot {name}")),
    }
}

/// Place, and then the columns of the rotation: the axes x, y and z.
pub(super) fn numbers(pose: &Pose) -> [f64; 12] {
    let mut out = [0.0; 12];
    out[..3].copy_from_slice(&pose.place);
    for axis in 0..3 {
        for row in 0..3 {
            out[3 + 3 * axis + row] = pose.turn[row][axis];
        }
    }
    out
}

/// For each form: number of its link, kind (0 box, 1 cylinder, 2 ball), three sizes, four numbers
/// for the color, where −1 means none, and its pose on the link. Meshes are left out.
pub(super) fn forms<'a>(shapes: impl Iterator<Item = (usize, &'a Shape)>) -> Vec<f64> {
    let mut out = Vec::new();
    for (link, shape) in shapes {
        let (kind, size) = match shape.geometry {
            Geometry::Box(sides) => (0.0, sides),
            Geometry::Cylinder { radius, length } => (1.0, [radius, length, 0.0]),
            Geometry::Sphere(radius) => (2.0, [radius, 0.0, 0.0]),
            Geometry::Mesh(_) => continue,
        };
        out.extend([link as f64, kind]);
        out.extend(size);
        out.extend(shape.color.unwrap_or([-1.0; 4]));
        out.extend(numbers(&shape.origin));
    }
    out
}

/// The result of reading a text: a robot, or what is wrong.
#[wasm_bindgen]
pub struct UrdfText {
    robot: Option<Robot>,
    problems: Vec<Problem>,
}

#[wasm_bindgen]
impl UrdfText {
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str) -> Self {
        match Robot::read(text) {
            Ok(robot) => Self {
                problems: robot.notes.clone(),
                robot: Some(robot),
            },
            Err(problems) => Self {
                robot: None,
                problems,
            },
        }
    }

    /// Whether the text describes a robot. If so, all problems are only notes.
    #[wasm_bindgen(getter)]
    pub fn fine(&self) -> bool {
        self.robot.is_some()
    }

    /// Lines of the problems.
    #[wasm_bindgen(js_name = problemLines)]
    pub fn problem_lines(&self) -> Vec<u32> {
        self.problems.iter().map(|p| p.line as u32).collect()
    }

    /// Texts of the problems.
    #[wasm_bindgen(js_name = problemTexts)]
    pub fn problem_texts(&self) -> Vec<String> {
        self.problems.iter().map(|p| p.text.clone()).collect()
    }

    fn known(&self) -> Result<&Robot, String> {
        self.robot
            .as_ref()
            .ok_or_else(|| "the text has mistakes".into())
    }

    /// Names of the links.
    #[wasm_bindgen(js_name = linkNames)]
    pub fn link_names(&self) -> Result<Vec<String>, String> {
        Ok(self.known()?.links.iter().map(|l| l.name.clone()).collect())
    }

    /// Lines of the links.
    #[wasm_bindgen(js_name = linkLines)]
    pub fn link_lines(&self) -> Result<Vec<u32>, String> {
        Ok(self.known()?.links.iter().map(|l| l.line as u32).collect())
    }

    /// Names of the joints, from the root to the tips.
    #[wasm_bindgen(js_name = jointNames)]
    pub fn joint_names(&self) -> Result<Vec<String>, String> {
        let joints = self.known()?.joints.iter();
        Ok(joints.map(|j| j.name.clone()).collect())
    }

    /// For each joint: kind (0 fixed, 1 revolute, 2 continuous, 3 prismatic), numbers of the
    /// parent and the child, lower and upper limit, and its line.
    #[wasm_bindgen(js_name = jointNumbers)]
    pub fn joint_numbers(&self) -> Result<Vec<f64>, String> {
        let numbers = self.known()?.joints.iter().flat_map(|joint| {
            let kind = match joint.kind {
                Kind::Fixed => 0.0,
                Kind::Revolute => 1.0,
                Kind::Continuous => 2.0,
                Kind::Prismatic => 3.0,
            };
            [
                kind,
                joint.parent as f64,
                joint.child as f64,
                joint.lower,
                joint.upper,
                joint.line as f64,
            ]
        });
        Ok(numbers.collect())
    }

    /// Number of the root link.
    pub fn root(&self) -> Result<usize, String> {
        Ok(self.known()?.root)
    }

    /// The forms that you see, or those that count for collisions.
    pub fn forms(&self, collision: bool) -> Result<Vec<f64>, String> {
        let links = self.known()?.links.iter().enumerate();
        Ok(forms(links.flat_map(|(i, link)| {
            let shapes = if collision {
                &link.collision
            } else {
                &link.visual
            };
            shapes.iter().map(move |shape| (i, shape))
        })))
    }

    /// For each link: its mass, or 0, and its center of mass on the link.
    pub fn masses(&self) -> Result<Vec<f64>, String> {
        let links = self.known()?.links.iter();
        let numbers = links.flat_map(|link| match link.inertial {
            Some(inertial) => {
                let [x, y, z] = inertial.origin.place;
                [inertial.mass, x, y, z]
            }
            None => [0.0; 4],
        });
        Ok(numbers.collect())
    }

    /// Pose of each link, for one position of each joint that moves.
    pub fn poses(&self, positions: &[f64]) -> Result<Vec<f64>, String> {
        let robot = self.known()?;
        let count = robot.moving().count();
        if positions.len() != count || !positions.iter().all(|p| p.is_finite()) {
            return Err(format!("there must be {count} positions"));
        }
        Ok(robot.poses(positions).iter().flat_map(numbers).collect())
    }

    /// For each joint, its axis in the frame of its child.
    pub fn axes(&self) -> Result<Vec<f64>, String> {
        Ok(self.known()?.joints.iter().flat_map(|j| j.axis).collect())
    }
}

/// The place of a child link while the numbers of its joint are applied one after the other.
///
/// `progress` counts the steps: 1 after the shift, 2, 3 and 4 after the three turns, and 5 after
/// the motion of the joint. In between, a part of the step is done. `order` is `fixed` for roll,
/// pitch and yaw around the axes of the parent, `own` for yaw, pitch and roll around the axes that
/// turn along, and `wrong` for roll, pitch and yaw around the axes that turn along.
///
/// Returns the pose, and then the axis of the turn that is going on.
#[wasm_bindgen(js_name = urdfJointFrame)]
pub fn joint_frame(
    xyz: &[f64],
    rpy: &[f64],
    axis: &[f64],
    slides: bool,
    position: f64,
    progress: f64,
    order: &str,
) -> Result<Vec<f64>, String> {
    let three = |list: &[f64]| <[f64; 3]>::try_from(list).map_err(|_| "three numbers are needed");
    let (xyz, rpy, axis) = (three(xyz)?, three(rpy)?, three(axis)?);
    let length = axis.iter().map(|x| x * x).sum::<f64>().sqrt();
    if length < 1e-6 {
        return Err("an axis of length 0 points nowhere".into());
    }
    let axis = axis.map(|x| x / length);
    let part = |step: f64| (progress - step + 1.0).clamp(0.0, 1.0);
    let shift = Pose {
        place: xyz.map(|x| x * part(1.0)),
        ..Pose::IDENTITY
    };
    let [first, second, third] = [part(2.0), part(3.0), part(4.0)];
    let around = |k: usize, angle: f64| {
        let mut direction = [0.0; 3];
        direction[k] = 1.0;
        Pose {
            turn: turn_around(direction, angle),
            ..Pose::IDENTITY
        }
    };
    // Which axis comes in which step.
    let turns = if order == "own" { [2, 1, 0] } else { [0, 1, 2] };
    let angles = [first, second, third];
    let turned = match order {
        "fixed" => {
            let [r, p, y] = rpy;
            shift.then(&Pose {
                turn: roll_pitch_yaw([r * first, p * second, y * third]),
                ..Pose::IDENTITY
            })
        }
        "own" | "wrong" => turns.iter().zip(angles).fold(shift, |pose, (&k, part)| {
            pose.then(&around(k, rpy[k] * part))
        }),
        _ => return Err(format!("unknown order {order}")),
    };
    let done = progress.ceil().clamp(1.0, 5.0) as usize;
    let mut current = [0.0; 3];
    if (2..=4).contains(&done) {
        let k = turns[done - 2];
        current[k] = 1.0;
        if order != "fixed" {
            // This axis has turned along with the steps before, and its own turn does not move it.
            current = turned.direction(current);
        }
    } else if done == 5 {
        current = turned.direction(axis);
    }
    let motion = position * part(5.0);
    let moved = if slides {
        turned.then(&Pose {
            place: axis.map(|x| x * motion),
            ..Pose::IDENTITY
        })
    } else {
        turned.then(&Pose {
            turn: turn_around(axis, motion),
            ..Pose::IDENTITY
        })
    };
    Ok(numbers(&moved).into_iter().chain(current).collect())
}

/// Moments of inertia around x, y and z of a solid `box`, `cylinder` or `ball`.
///
/// `sizes` are the sides, or radius and length, or the radius, in meters.
#[wasm_bindgen(js_name = urdfInertia)]
pub fn inertia(form: &str, sizes: &[f64], mass: f64) -> Result<Vec<f64>, String> {
    let geometry = match (form, sizes) {
        ("box", &[x, y, z]) => Geometry::Box([x, y, z]),
        ("cylinder", &[radius, length]) => Geometry::Cylinder { radius, length },
        ("ball", &[radius]) => Geometry::Sphere(radius),
        _ => return Err(format!("unknown form {form}")),
    };
    let moments = solid_moments(&geometry, mass).ok_or("this form has no formula")?;
    Ok(moments.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_robot_comes_out_as_flat_lists() {
        let arm = UrdfText::new(&example("arm").unwrap());
        assert!(arm.fine() && arm.problem_lines().is_empty());
        assert_eq!(arm.link_names().unwrap().len(), 5);
        assert_eq!(arm.joint_numbers().unwrap().len(), 4 * 6);
        assert_eq!(arm.forms(false).unwrap().len() % 21, 0);
        let poses = arm.poses(&[0.0; 3]).unwrap();
        assert!((poses[4 * 12 + 2] - 0.93).abs() < 1e-12);
        assert!(arm.poses(&[0.0]).is_err() && arm.poses(&[f64::NAN; 3]).is_err());

        let broken = UrdfText::new("<robot>\n<link/>");
        assert!(!broken.fine() && broken.link_names().is_err());
        assert_eq!(broken.problem_lines(), [1]);
    }

    #[test]
    fn the_steps_of_a_joint_end_at_its_pose() {
        let (xyz, rpy, axis) = ([0.4, 0.2, 0.3], [0.5, -0.7, 1.2], [0.0, 0.6, 0.8]);
        let frame =
            |progress, order| joint_frame(&xyz, &rpy, &axis, false, 0.9, progress, order).unwrap();
        let expected = Pose::new(xyz, rpy).then(&Pose {
            turn: turn_around(axis, 0.9),
            ..Pose::IDENTITY
        });
        let gap = |a: &[f64], b: &[f64]| {
            let gaps = a.iter().zip(b).map(|(a, b)| (a - b).abs());
            gaps.fold(0.0, f64::max)
        };
        for order in ["fixed", "own"] {
            assert!(gap(&frame(5.0, order), &numbers(&expected)) < 1e-12);
        }
        assert!(gap(&frame(5.0, "wrong"), &numbers(&expected)) > 0.1);
        assert!(gap(&frame(0.0, "fixed"), &numbers(&Pose::IDENTITY)) < 1e-12);
        assert!(joint_frame(&xyz, &rpy, &[0.0; 3], false, 0.9, 1.0, "fixed").is_err());
    }
}
