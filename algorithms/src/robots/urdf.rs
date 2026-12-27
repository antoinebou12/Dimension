//! Robots as text: the Unified Robot Description Format (URDF).
//!
//! A robot is a list of solid parts, the links, and a list of joints. Each joint hangs one link on
//! another one, says where, and in which way it may move. Together they form a tree with one root.
//! [`Robot::read`] builds this tree and points out the usual mistakes with their lines.
//! [`Robot::poses`] walks from the root to the tips and chains one pose after the other, which
//! costs a fixed amount of work for each joint.
//!
//! All lengths are in meters, angles in radians and masses in kilograms. This reader knows the
//! joints that stay, turn or slide. It leaves out joints of the types `floating` and `planar`, and
//! joints that copy another one (`mimic`).
//!
//! Sources:
//! - The specification of URDF by the Robot Operating System, pages "link" and "joint".
//! - K. Lynch and F. Park, "Modern Robotics", 2017, sections 4.2 (URDF) and 8.2 (inertia).

use super::pose::{Pose, scaled, turn_around};
use super::xml::{self, Element, Problem};

/// The form of a part. Its middle is at the origin of its own frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Geometry {
    /// Lengths along x, y and z.
    Box([f64; 3]),
    /// Stands upright, along z.
    Cylinder {
        /// Half of its width.
        radius: f64,
        /// From the bottom to the top.
        length: f64,
    },
    /// A ball with this radius.
    Sphere(f64),
    /// Triangles from another file, which this reader does not open.
    Mesh(String),
}

/// A form, and where it is on its link.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    /// The frame of the form, seen from the link.
    pub origin: Pose,
    /// The form.
    pub geometry: Geometry,
    /// Red, green, blue and opacity from 0 to 1.
    pub color: Option<[f64; 4]>,
}

/// How heavy a link is, and how hard it is to turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inertial {
    /// The center of mass, and the axes that `moments` belongs to.
    pub origin: Pose,
    /// In kilograms.
    pub mass: f64,
    /// The inertia matrix around the center of mass, in kg·m².
    pub moments: [[f64; 3]; 3],
}

/// One solid part.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// Joints refer to it by this name.
    pub name: String,
    /// Line in the text.
    pub line: usize,
    /// What you see.
    pub visual: Vec<Shape>,
    /// What bumps into things. Often simpler than what you see.
    pub collision: Vec<Shape>,
    /// Needed for forces and simulation, but not to draw the robot.
    pub inertial: Option<Inertial>,
}

/// Which motion a joint allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// None: two links glued together.
    Fixed,
    /// Turns around its axis between two limits, like an elbow.
    Revolute,
    /// Turns around its axis without an end, like a wheel.
    Continuous,
    /// Slides along its axis between two limits, like a drawer.
    Prismatic,
}

impl Kind {
    /// Whether the joint has a position of its own.
    #[must_use]
    pub fn moves(self) -> bool {
        self != Self::Fixed
    }
}

/// Hangs one link on another one.
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// Its name.
    pub name: String,
    /// Line in the text.
    pub line: usize,
    /// Which motion it allows.
    pub kind: Kind,
    /// Number of the link that carries it.
    pub parent: usize,
    /// Number of the link that hangs on it.
    pub child: usize,
    /// Where the child is if the joint is at 0, seen from the parent.
    pub origin: Pose,
    /// Axis of the motion with length 1, seen from the frame of the joint.
    pub axis: [f64; 3],
    /// Smallest position, in radians or meters.
    pub lower: f64,
    /// Largest position, in radians or meters.
    pub upper: f64,
    /// Largest torque in N·m or force in N of its motor.
    pub effort: f64,
    /// Largest speed in rad/s or m/s.
    pub velocity: f64,
    /// Torque or force against the motion for each unit of speed.
    pub damping: f64,
    /// Torque or force that is needed before the joint moves at all.
    pub friction: f64,
}

impl Joint {
    /// Where the child is, seen from the parent, if the joint is at `position`.
    #[must_use]
    pub fn pose(&self, position: f64) -> Pose {
        let motion = match self.kind {
            Kind::Fixed => return self.origin,
            Kind::Revolute | Kind::Continuous => Pose {
                turn: turn_around(self.axis, position),
                ..Pose::IDENTITY
            },
            Kind::Prismatic => Pose {
                place: scaled(self.axis, position),
                ..Pose::IDENTITY
            },
        };
        self.origin.then(&motion)
    }
}

/// A tree of links and joints.
#[derive(Debug, Clone, PartialEq)]
pub struct Robot {
    /// Its name.
    pub name: String,
    /// The links in the order of the text.
    pub links: Vec<Link>,
    /// The joints, each one after the joint that carries it.
    pub joints: Vec<Joint>,
    /// Number of the link that hangs on nothing.
    pub root: usize,
    /// Mistakes that do not matter for a picture, but for a simulation.
    pub notes: Vec<Problem>,
}

impl Robot {
    /// Reads a robot from the text of a URDF file.
    ///
    /// # Errors
    ///
    /// Everything that is wrong with the XML, the numbers, the names or the tree, in the order of
    /// the lines. The list is never empty.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::urdf::Robot;
    ///
    /// let door = Robot::read(r#"
    ///     <robot name="door">
    ///       <link name="wall"/>
    ///       <link name="wing"/>
    ///       <joint name="hinge" type="revolute">
    ///         <parent link="wall"/>
    ///         <child link="wing"/>
    ///         <origin xyz="0.1 0 0"/>
    ///         <axis xyz="0 0 1"/>
    ///         <limit lower="0" upper="1.6" effort="10" velocity="1"/>
    ///       </joint>
    ///     </robot>"#).map_err(|problems| problems[0].clone())?;
    ///
    /// // Open the door by 0.5 rad. The handle is 0.8 m from the hinge.
    /// let handle = door.poses(&[0.5])[1].point([0.8, 0.0, 0.0]);
    /// assert!((handle[0] - (0.1 + 0.8 * 0.5_f64.cos())).abs() < 1e-12);
    /// # Ok::<(), algorithms::robots::xml::Problem>(())
    /// ```
    pub fn read(text: &str) -> Result<Self, Vec<Problem>> {
        let root = xml::parse(text).map_err(|problem| vec![problem])?;
        let mut reader = Reader::default();
        let robot = reader.robot(&root);
        let mut problems = reader.problems;
        match robot {
            Ok(robot) if problems.is_empty() => Ok(robot),
            result => {
                problems.extend(result.err().into_iter().flatten());
                problems.sort_by_key(|problem| problem.line);
                Err(problems)
            }
        }
    }

    /// The joints that move. Their order is the order of the positions in [`Robot::poses`].
    pub fn moving(&self) -> impl Iterator<Item = &Joint> {
        self.joints.iter().filter(|joint| joint.kind.moves())
    }

    /// Forward kinematics: where each link is, seen from the root.
    ///
    /// # Panics
    ///
    /// If there is not one position for each joint that moves.
    #[must_use]
    pub fn poses(&self, positions: &[f64]) -> Vec<Pose> {
        assert_eq!(positions.len(), self.moving().count(), "one for each joint");
        let mut poses = vec![Pose::IDENTITY; self.links.len()];
        let mut positions = positions.iter();
        for joint in &self.joints {
            let position = if joint.kind.moves() {
                positions.next().copied().unwrap_or_default()
            } else {
                0.0
            };
            // The parent has its place already, because the joints are sorted.
            poses[joint.child] = poses[joint.parent].then(&joint.pose(position));
        }
        poses
    }
}

/// The three main moments of a matrix of inertia, from the smallest to the largest.
///
/// These are its eigenvalues, with the formula of O. Smith for symmetric matrices, "Eigenvalues of
/// a symmetric 3 × 3 matrix", 1961.
#[must_use]
pub fn main_moments(m: &[[f64; 3]; 3]) -> [f64; 3] {
    let beside = m[0][1].powi(2) + m[0][2].powi(2) + m[1][2].powi(2);
    let mean = (m[0][0] + m[1][1] + m[2][2]) / 3.0;
    let spread = (0..3).map(|i| (m[i][i] - mean).powi(2)).sum::<f64>() + 2.0 * beside;
    let size = (spread / 6.0).sqrt();
    if size <= 1e-12 * mean.abs() {
        return [mean; 3];
    }
    let part = |i: usize, j: usize| (m[i][j] - if i == j { mean } else { 0.0 }) / size;
    let determinant = part(0, 0) * (part(1, 1) * part(2, 2) - part(1, 2).powi(2))
        - part(0, 1) * (part(0, 1) * part(2, 2) - part(1, 2) * part(0, 2))
        + part(0, 2) * (part(0, 1) * part(1, 2) - part(1, 1) * part(0, 2));
    let angle = (determinant / 2.0).clamp(-1.0, 1.0).acos() / 3.0;
    let largest = mean + 2.0 * size * angle.cos();
    let smallest = mean + 2.0 * size * (angle + std::f64::consts::TAU / 3.0).cos();
    [smallest, 3.0 * mean - largest - smallest, largest]
}

/// The moments of inertia around x, y and z of a form that is filled evenly, in kg·m².
///
/// Returns `None` for a mesh.
///
/// # Examples
///
/// ```
/// use algorithms::robots::urdf::{Geometry, solid_moments};
///
/// // A brick of 6 kg with sides of 1 m, 2 m and 3 m.
/// let brick = solid_moments(&Geometry::Box([1.0, 2.0, 3.0]), 6.0);
/// assert_eq!(brick, Some([6.5, 5.0, 2.5]));
/// ```
#[must_use]
pub fn solid_moments(geometry: &Geometry, mass: f64) -> Option<[f64; 3]> {
    Some(match *geometry {
        Geometry::Box([x, y, z]) => {
            let [x, y, z] = [x, y, z].map(|side| mass * side * side / 12.0);
            [y + z, x + z, x + y]
        }
        Geometry::Cylinder { radius, length } => {
            let across = mass * (3.0 * radius * radius + length * length) / 12.0;
            [across, across, mass * radius * radius / 2.0]
        }
        Geometry::Sphere(radius) => [0.4 * mass * radius * radius; 3],
        Geometry::Mesh(_) => return None,
    })
}

/// Collects the mistakes, so that one reading finds many of them.
#[derive(Default)]
struct Reader {
    problems: Vec<Problem>,
    notes: Vec<Problem>,
}

/// What may stand inside of an element. Tools add tags of their own, so others are only noted.
const KNOWN: [(&str, &[&str]); 5] = [
    (
        "robot",
        &["link", "joint", "material", "transmission", "gazebo"],
    ),
    ("link", &["visual", "collision", "inertial"]),
    ("visual", &["origin", "geometry", "material"]),
    ("inertial", &["origin", "mass", "inertia"]),
    (
        "joint",
        &[
            "parent",
            "child",
            "origin",
            "axis",
            "limit",
            "dynamics",
            "calibration",
            "safety_controller",
        ],
    ),
];

impl Reader {
    fn problem(&mut self, line: usize, text: impl Into<String>) {
        self.problems.push(Problem::new(line, text));
    }

    fn robot(&mut self, root: &Element) -> Result<Robot, Vec<Problem>> {
        if root.name != "robot" {
            let text = format!("the first element must be <robot>, not <{}>", root.name);
            return Err(vec![Problem::new(root.line, text)]);
        }
        self.unknown_tags(root);
        let mut palette = Vec::new();
        for material in root.all("material") {
            if let Some(color) = self.color(material, &[]) {
                palette.push((material.attribute("name").unwrap_or_default(), color));
            }
        }
        let links: Vec<_> = root.all("link").map(|e| self.link(e, &palette)).collect();
        if links.is_empty() {
            self.problem(root.line, "a robot needs at least one <link>");
        }
        let names: Vec<_> = links.iter().map(|l| (l.name.as_str(), l.line)).collect();
        self.names_once("links", &names);
        let joints: Vec<_> = root.all("joint").map(|e| self.joint(e, &links)).collect();
        let names: Vec<_> = root.all("joint").collect();
        let names: Vec<_> = names
            .iter()
            .map(|e| (e.attribute("name").unwrap_or_default(), e.line))
            .collect();
        self.names_once("joints", &names);
        // The tree only makes sense if every joint knows its two links.
        let joints: Option<Vec<_>> = joints.into_iter().collect();
        let (Some(joints), false) = (joints, links.is_empty()) else {
            return Err(Vec::new());
        };
        let (joints, root_link) = tree(&links, joints)?;
        let mut notes = std::mem::take(&mut self.notes);
        notes.sort_by_key(|note| note.line);
        Ok(Robot {
            name: root.attribute("name").unwrap_or_default().to_owned(),
            links,
            joints,
            root: root_link,
            notes,
        })
    }

    /// Finds tags that nobody knows, often typing errors, which would otherwise just be missing.
    fn unknown_tags(&mut self, element: &Element) {
        let name = match element.name.as_str() {
            "collision" => "visual",
            name => name,
        };
        let Some((_, known)) = KNOWN.iter().find(|(n, _)| *n == name) else {
            return;
        };
        for child in &element.children {
            if !known.contains(&child.name.as_str()) {
                let text = format!(
                    "<{}> in <{}> means nothing to this reader",
                    child.name, element.name
                );
                self.notes.push(Problem::new(child.line, text));
            }
            self.unknown_tags(child);
        }
    }

    fn names_once(&mut self, what: &str, names: &[(&str, usize)]) {
        for (i, &(name, line)) in names.iter().enumerate() {
            if !name.is_empty() && names[..i].iter().any(|&(other, _)| other == name) {
                self.problem(line, format!("two {what} have the name {name}"));
            }
        }
    }

    /// Reads as many numbers as `N`, or uses `default` if the attribute is missing.
    fn numbers<const N: usize>(
        &mut self,
        element: Option<&Element>,
        key: &str,
        default: Option<[f64; N]>,
    ) -> [f64; N] {
        let Some(element) = element else {
            return default.unwrap_or([0.0; N]);
        };
        let line = element.line;
        let Some(text) = element.attribute(key) else {
            if default.is_none() {
                self.problem(line, format!("<{}> needs {key}=\"…\"", element.name));
            }
            return default.unwrap_or([0.0; N]);
        };
        let mut found = [0.0; N];
        let mut count = 0;
        for word in text.split_whitespace() {
            // Also refuses words such as "inf", which count as numbers in Rust.
            match word.parse::<f64>().ok().filter(|x| x.abs() < 1e9) {
                Some(number) if count < N => found[count] = number,
                Some(_) => {}
                None => {
                    self.problem(line, format!("“{word}” in {key} is not a usable number"));
                    return found;
                }
            }
            count += 1;
        }
        if count != N {
            let s = if N == 1 { "" } else { "s" };
            self.problem(line, format!("{key} needs {N} number{s}, but has {count}"));
        }
        found
    }

    fn number(&mut self, element: Option<&Element>, key: &str, default: Option<f64>) -> f64 {
        let [number] = self.numbers(element, key, default.map(|x| [x]));
        number
    }

    fn origin(&mut self, element: &Element) -> Pose {
        let origin = element.first("origin");
        Pose::new(
            self.numbers(origin, "xyz", Some([0.0; 3])),
            self.numbers(origin, "rpy", Some([0.0; 3])),
        )
    }

    fn color(&mut self, material: &Element, palette: &[(&str, [f64; 4])]) -> Option<[f64; 4]> {
        if let Some(color) = material.first("color") {
            let rgba = self.numbers(Some(color), "rgba", None);
            return Some(rgba.map(|part: f64| part.clamp(0.0, 1.0)));
        }
        let name = material.attribute("name").unwrap_or_default();
        let found = palette.iter().find(|(other, _)| *other == name);
        if found.is_none() {
            let text = format!("the material “{name}” has no color");
            self.notes.push(Problem::new(material.line, text));
        }
        found.map(|&(_, color)| color)
    }

    fn link(&mut self, element: &Element, palette: &[(&str, [f64; 4])]) -> Link {
        let name = element.attribute("name").unwrap_or_default().to_owned();
        if name.is_empty() {
            self.problem(element.line, "this <link> needs a name");
        }
        let visual = element.all("visual");
        let visual = visual.filter_map(|e| self.shape(e, palette)).collect();
        let collision = element.all("collision");
        let collision = collision.filter_map(|e| self.shape(e, palette)).collect();
        let inertial = element.first("inertial").map(|e| self.inertial(e));
        Link {
            name,
            line: element.line,
            visual,
            collision,
            inertial,
        }
    }

    fn shape(&mut self, element: &Element, palette: &[(&str, [f64; 4])]) -> Option<Shape> {
        let form = element.first("geometry").and_then(|g| g.children.first());
        let Some(form) = form else {
            let text = format!("<{}> needs a <geometry> with a form", element.name);
            self.problem(element.line, text);
            return None;
        };
        let before = self.problems.len();
        let geometry = match form.name.as_str() {
            "box" => Geometry::Box(self.numbers(Some(form), "size", None)),
            "cylinder" => Geometry::Cylinder {
                radius: self.number(Some(form), "radius", None),
                length: self.number(Some(form), "length", None),
            },
            "sphere" => Geometry::Sphere(self.number(Some(form), "radius", None)),
            "mesh" => {
                let text = "the form is in another file, which this reader does not open";
                self.notes.push(Problem::new(form.line, text));
                Geometry::Mesh(form.attribute("filename").unwrap_or_default().to_owned())
            }
            other => {
                self.problem(form.line, format!("<{other}> is no form"));
                return None;
            }
        };
        let positive = match geometry {
            Geometry::Box(sides) => sides.iter().all(|&side| side > 0.0),
            Geometry::Cylinder { radius, length } => radius > 0.0 && length > 0.0,
            Geometry::Sphere(radius) => radius > 0.0,
            Geometry::Mesh(_) => true,
        };
        if !positive && self.problems.len() == before {
            let text = format!("every length of a <{}> must be more than 0", form.name);
            self.problem(form.line, text);
        }
        Some(Shape {
            origin: self.origin(element),
            geometry,
            color: element
                .first("material")
                .and_then(|material| self.color(material, palette)),
        })
    }

    fn inertial(&mut self, element: &Element) -> Inertial {
        let origin = self.origin(element);
        let before = self.problems.len();
        for tag in ["mass", "inertia"] {
            if element.first(tag).is_none() {
                self.problem(element.line, format!("<inertial> needs <{tag}>"));
            }
        }
        let mass = self.number(element.first("mass"), "value", None);
        let inertia = element.first("inertia");
        let [xx, yy, zz] = ["ixx", "iyy", "izz"].map(|key| self.number(inertia, key, None));
        // The specification wants all six, but most files that leave some out mean 0.
        let [xy, xz, yz] = ["ixy", "ixz", "iyz"].map(|key| self.number(inertia, key, Some(0.0)));
        let moments = [[xx, xy, xz], [xy, yy, yz], [xz, yz, zz]];
        if self.problems.len() == before {
            let line = inertia.map_or(element.line, |e| e.line);
            if mass <= 0.0 {
                let line = element.first("mass").map_or(line, |e| e.line);
                let text = "nothing real has no mass, and no simulator can move it";
                self.notes.push(Problem::new(line, text));
            } else if let Some(text) = impossible(&moments) {
                self.notes.push(Problem::new(line, text));
            }
        }
        Inertial {
            origin,
            mass,
            moments,
        }
    }

    /// Reads a joint. Returns `None` if one of its links is unknown.
    fn joint(&mut self, element: &Element, links: &[Link]) -> Option<Joint> {
        let line = element.line;
        let name = element.attribute("name").unwrap_or_default().to_owned();
        if name.is_empty() {
            self.problem(line, "this <joint> needs a name");
        }
        let kind = match element.attribute("type") {
            Some("fixed") => Kind::Fixed,
            Some("revolute") => Kind::Revolute,
            Some("continuous") => Kind::Continuous,
            Some("prismatic") => Kind::Prismatic,
            other => {
                let other = other.unwrap_or("nothing");
                let text = format!(
                    "the type must be fixed, revolute, continuous or prismatic, not {other}"
                );
                self.problem(line, text);
                Kind::Fixed
            }
        };
        let [parent, child] = ["parent", "child"].map(|tag| {
            let Some(end) = element.first(tag) else {
                self.problem(line, format!("the joint {name} needs a <{tag}>"));
                return None;
            };
            let wanted = end.attribute("link").unwrap_or_default();
            let found = links.iter().position(|link| link.name == wanted);
            if found.is_none() {
                self.problem(
                    end.line,
                    format!("there is no link with the name “{wanted}”"),
                );
            }
            found
        });
        let axis = self.axis(element, kind);
        let limit = element.first("limit");
        let bounded = matches!(kind, Kind::Revolute | Kind::Prismatic);
        let mut range = [f64::NEG_INFINITY, f64::INFINITY];
        if bounded {
            if limit.is_none() {
                let text = format!("the joint {name} needs a <limit>, or the type continuous");
                self.problem(line, text);
            }
            range = ["lower", "upper"].map(|key| self.number(limit, key, Some(0.0)));
            if let Some(limit) = limit.filter(|_| range[0] >= range[1]) {
                let text = format!("lower must be less than upper, or {name} cannot move");
                self.problem(limit.line, text);
            }
        }
        // Only joints with an end need a limit, and then both of these are required.
        let most = (!bounded).then_some(f64::INFINITY);
        let [effort, velocity] = ["effort", "velocity"].map(|key| match limit {
            Some(_) => self.number(limit, key, most),
            None => f64::INFINITY,
        });
        let dynamics = element.first("dynamics");
        let [damping, friction] = ["damping", "friction"].map(|key| {
            let value = self.number(dynamics, key, Some(0.0));
            if let Some(dynamics) = dynamics.filter(|_| value < 0.0) {
                self.problem(dynamics.line, format!("{key} cannot be less than 0"));
            }
            value
        });
        Some(Joint {
            name,
            line,
            kind,
            parent: parent?,
            child: child?,
            origin: self.origin(element),
            axis,
            lower: range[0],
            upper: range[1],
            effort,
            velocity,
            damping,
            friction,
        })
    }

    /// The axis with length 1. Without an `<axis>`, it is x.
    fn axis(&mut self, joint: &Element, kind: Kind) -> [f64; 3] {
        let element = joint.first("axis");
        let axis = match element {
            Some(_) => self.numbers(element, "xyz", None),
            None => [1.0, 0.0, 0.0],
        };
        let [x, y, z] = axis;
        let length = x.hypot(y).hypot(z);
        if length > 1e-6 {
            return scaled(axis, 1.0 / length);
        }
        if let Some(element) = element.filter(|_| kind.moves()) {
            self.problem(element.line, "an axis of length 0 points nowhere");
        }
        [1.0, 0.0, 0.0]
    }
}

/// Says why no solid body can have these moments of inertia.
///
/// Each moment adds up how far the mass is from one axis, squared. Written with x², y² and z², two
/// of the moments together always hold all parts of the third one, so the largest cannot be more
/// than the other two together. Files round their numbers, so 1% more is fine.
fn impossible(moments: &[[f64; 3]; 3]) -> Option<String> {
    let [a, b, c] = main_moments(moments);
    if a <= 0.0 {
        return Some(
            "no solid body has this inertia: every main moment must be more than 0".into(),
        );
    }
    (a + b < 0.99 * c).then(|| {
        format!("no solid body has this inertia: its main moment {c:.3e} is more than the other two together, {a:.3e} + {b:.3e}")
    })
}

/// Sorts the joints from the root to the tips. Also returns the number of the root.
///
/// # Errors
///
/// If the links and joints do not form one tree.
fn tree(links: &[Link], joints: Vec<Joint>) -> Result<(Vec<Joint>, usize), Vec<Problem>> {
    let mut problems = Vec::new();
    let mut carrier: Vec<Option<usize>> = vec![None; links.len()];
    for (i, joint) in joints.iter().enumerate() {
        if let Some(other) = carrier[joint.child] {
            let link = &links[joint.child].name;
            let [a, b] = [&joints[other].name, &joint.name];
            let text =
                format!("the link {link} hangs on two joints, {a} and {b}, which makes a loop");
            problems.push(Problem::new(joint.line, text));
        }
        carrier[joint.child] = Some(i);
    }
    let mut roots = (0..links.len()).filter(|&link| carrier[link].is_none());
    let root = roots.next();
    if let Some(root) = root {
        for extra in roots {
            let [a, b] = [&links[root].name, &links[extra].name];
            let text = format!("{a} and {b} both hang on nothing, but a robot has one root");
            problems.push(Problem::new(links[extra].line, text));
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }

    // From the root along each branch to its tip, and then back to the next branch.
    let mut branches: Vec<Vec<Joint>> = links.iter().map(|_| Vec::new()).collect();
    for joint in joints.into_iter().rev() {
        branches[joint.parent].push(joint);
    }
    let mut sorted: Vec<Joint> = Vec::new();
    let mut next: Vec<Joint> = root.map_or_else(Vec::new, |r| std::mem::take(&mut branches[r]));
    while let Some(joint) = next.pop() {
        next.append(&mut branches[joint.child]);
        sorted.push(joint);
    }
    // Links in a circle carry each other, so no way from the root leads to them.
    let lost = branches.iter().flatten().min_by_key(|joint| joint.line);
    match (root, lost) {
        (Some(root), None) => Ok((sorted, root)),
        (_, lost) => {
            let line = lost.map_or(1, |joint| joint.line);
            let name = lost.map_or("", |joint| joint.name.as_str());
            let text = format!("the joint {name} is part of a loop, so no root carries it");
            Err(vec![Problem::new(line, text)])
        }
    }
}
