//! Models from distance fields: simple shapes, and a tree of operations that combines them.
//!
//! A distance field answers one question: how far away is the surface? Inside, the answer is
//! negative. The smaller of two answers belongs to both shapes together, so joining them is one
//! `min`, and cutting is one `max`. With meshes, the same needs hundreds of lines. Other operations
//! change the place before they ask: to repeat a shape, fold space; to twist it, twist space back.
//!
//! The tree can be drawn in two ways. [`Node::sample`] computes one point, for slices and meshes.
//! [`Node::glsl`] writes the same formulas as a program for the graphics card, which follows a ray
//! for each pixel. The numbers of the tree are not part of that program, so a slider can change
//! them without a new one.
//!
//! Not every answer is the exact distance. After `max`, a smooth `min` or a twist, the real
//! distance can be larger, but never much smaller. For rays, that is safe and only costs more steps.
//!
//! J. C. Hart, *Sphere Tracing*, 1996; I. Quilez, *Distance functions* and *Smooth minimum*, 2008 to
//! 2024.

use crate::rendering::vector::{Vec3, vec3};
use std::fmt::Write;

/// What a node does. The comment has the meaning of its numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    /// Radius.
    Ball,
    /// Half of the size in x, y and z, and the radius of the edges.
    Box,
    /// Radius and half of the height.
    Cylinder,
    /// Radius of the ring and of its tube.
    Ring,
    /// Half of the length along y without the round ends, and the radius.
    Capsule,
    /// All children together. The number is the width of the smooth part.
    Union,
    /// Only what is in all children. The number is the width of the smooth part.
    Intersection,
    /// The first child without the others. The number is the width of the smooth part.
    Difference,
    /// Moves by x, y and z.
    Move,
    /// Turns around x, then y, then z, in degrees.
    Turn,
    /// Copies along x and z: the two distances, and how many copies there are on each side.
    Repeat,
    /// Turns more and more along y, in degrees per meter.
    Twist,
    /// Grows by this much, so that edges and corners get round.
    Round,
    /// Keeps only a shell of this thickness.
    Onion,
}

impl Op {
    /// All of them, in the order of their codes in [`Node::parse`].
    pub const ALL: [Self; 14] = [
        Self::Ball,
        Self::Box,
        Self::Cylinder,
        Self::Ring,
        Self::Capsule,
        Self::Union,
        Self::Intersection,
        Self::Difference,
        Self::Move,
        Self::Turn,
        Self::Repeat,
        Self::Twist,
        Self::Round,
        Self::Onion,
    ];

    /// True for the leaves of the tree.
    #[must_use]
    pub fn is_shape(self) -> bool {
        matches!(
            self,
            Self::Ball | Self::Box | Self::Cylinder | Self::Ring | Self::Capsule
        )
    }

    /// The numbers that describe the operation. A shape has six more: the place of its middle, and
    /// its color.
    #[must_use]
    pub fn own_numbers(self) -> usize {
        match self {
            Self::Box => 4,
            Self::Move | Self::Turn | Self::Repeat => 3,
            Self::Cylinder | Self::Ring | Self::Capsule => 2,
            _ => 1,
        }
    }

    fn numbers(self) -> usize {
        self.own_numbers() + if self.is_shape() { 6 } else { 0 }
    }
}

/// A shape, or an operation with its children.
///
/// # Examples
///
/// ```
/// use algorithms::rendering::vector::vec3;
/// use algorithms::shapes::field_modeling::{Node, Op};
///
/// let ball = |x| Node::new(Op::Ball, &[1.0, x, 0.0, 0.0, 1.0, 1.0, 1.0], vec![]);
/// let both = Node::new(Op::Union, &[0.0], vec![ball(0.0), ball(3.0)]);
/// let (distance, _) = both.sample(vec3(1.5, 0.0, 0.0));
/// assert_eq!(distance, 0.5);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    op: Op,
    numbers: Vec<f64>,
    children: Vec<Self>,
}

/// Why a list of numbers is not a tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    /// There is no operation with this code.
    Code,
    /// The list ends too early.
    End,
    /// Numbers are left over.
    Rest,
    /// The tree is too deep or has too many nodes.
    Size,
    /// A number is not finite.
    Number,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Code => "there is no operation with this code",
            Self::End => "the tree ends too early",
            Self::Rest => "there are numbers after the end of the tree",
            Self::Size => "the tree is too large",
            Self::Number => "a number is not finite",
        })
    }
}

impl std::error::Error for ParseError {}

/// More nodes would not fit into the numbers that a graphics card takes.
const MOST_NODES: usize = 20;
/// A distance and a color where nothing is.
const NOTHING: (f64, Vec3) = (1e3, Vec3::ZERO);

impl Node {
    /// # Panics
    ///
    /// If the number of `numbers` does not fit the operation.
    #[must_use]
    pub fn new(op: Op, numbers: &[f64], children: Vec<Self>) -> Self {
        assert_eq!(numbers.len(), op.numbers(), "{op:?}");
        Self {
            op,
            numbers: numbers.to_vec(),
            children,
        }
    }

    /// Reads a tree from a flat list: for each node its code, the number of its children, its
    /// numbers, and then the children.
    ///
    /// # Errors
    ///
    /// If the list is not exactly one tree of a reasonable size.
    pub fn parse(list: &[f64]) -> Result<Self, ParseError> {
        let mut rest = list;
        let mut nodes = 0;
        let node = Self::read(&mut rest, &mut nodes)?;
        if rest.is_empty() {
            Ok(node)
        } else {
            Err(ParseError::Rest)
        }
    }

    fn read(rest: &mut &[f64], nodes: &mut usize) -> Result<Self, ParseError> {
        *nodes += 1;
        if *nodes > MOST_NODES {
            return Err(ParseError::Size);
        }
        let mut take = |count: usize| {
            let list = *rest;
            let (now, later) = list.split_at_checked(count).ok_or(ParseError::End)?;
            *rest = later;
            if now.iter().all(|v| v.is_finite()) {
                Ok(now)
            } else {
                Err(ParseError::Number)
            }
        };
        let head = take(2)?;
        let op = *Op::ALL.get(head[0] as usize).ok_or(ParseError::Code)?;
        let count = head[1] as usize;
        let numbers = take(op.numbers())?.to_vec();
        if op.is_shape() && count > 0 {
            return Err(ParseError::Code);
        }
        let mut children = Vec::new();
        for _ in 0..count {
            children.push(Self::read(rest, nodes)?);
        }
        Ok(Self {
            op,
            numbers,
            children,
        })
    }

    /// All numbers in the order in which the program of [`Node::glsl`] uses them.
    #[must_use]
    pub fn numbers(&self) -> Vec<f64> {
        let mut out = self.numbers.clone();
        for child in &self.children {
            out.extend(child.numbers());
        }
        out
    }

    /// The distance to the surface, negative inside, and the color of the nearest part.
    #[must_use]
    pub fn sample(&self, p: Vec3) -> (f64, Vec3) {
        let n = &self.numbers;
        if self.op.is_shape() {
            let [x, y, z, r, g, b] = [0, 1, 2, 3, 4, 5].map(|k| n[self.op.own_numbers() + k]);
            let q = p - vec3(x, y, z);
            return (self.shape(q), vec3(r, g, b));
        }
        match self.op {
            Op::Move => self.children_at(p - vec3(n[0], n[1], n[2])),
            Op::Turn => {
                let back = |a: &mut f64, b: &mut f64, degrees: f64| {
                    let (sin, cos) = degrees.to_radians().sin_cos();
                    (*a, *b) = (cos * *a + sin * *b, cos * *b - sin * *a);
                };
                // The last turn is undone first.
                let mut q = p;
                back(&mut q.x, &mut q.y, n[2]);
                back(&mut q.z, &mut q.x, n[1]);
                back(&mut q.y, &mut q.z, n[0]);
                self.children_at(q)
            }
            Op::Repeat => {
                let fold = |v: f64, step: f64| {
                    if step <= 0.0 {
                        return v;
                    }
                    v - step * (v / step + 0.5).floor().clamp(-n[2], n[2])
                };
                self.children_at(vec3(fold(p.x, n[0]), p.y, fold(p.z, n[1])))
            }
            Op::Twist => {
                let rate = n[0].to_radians();
                let (sin, cos) = (rate * p.y).sin_cos();
                let q = vec3(cos * p.x - sin * p.z, p.y, sin * p.x + cos * p.z);
                let (distance, color) = self.children_at(q);
                // The twist stretches space, and more so far from the axis.
                let stretch = 1.0 + rate * rate * (p.x * p.x + p.z * p.z);
                (distance / stretch.sqrt(), color)
            }
            Op::Round => {
                let (distance, color) = self.children_at(p);
                (distance - n[0], color)
            }
            Op::Onion => {
                let (distance, color) = self.children_at(p);
                (distance.abs() - 0.5 * n[0], color)
            }
            _ => self.children_at(p),
        }
    }

    /// The children together, as this node wants it.
    fn children_at(&self, p: Vec3) -> (f64, Vec3) {
        let mut all = self.children.iter().map(|child| child.sample(p));
        let Some(first) = all.next() else {
            return NOTHING;
        };
        let k = self.numbers[0].max(0.0);
        all.fold(first, |(a, one), (b, other)| match self.op {
            Op::Intersection => {
                let (distance, color) = join(-a, one, -b, other, k);
                (-distance, color)
            }
            Op::Difference => {
                let (distance, color) = join(-a, one, b, other, k);
                (-distance, color)
            }
            Op::Union => join(a, one, b, other, k),
            _ => join(a, one, b, other, 0.0),
        })
    }

    fn shape(&self, q: Vec3) -> f64 {
        let n = &self.numbers;
        let flat = q.x.hypot(q.z);
        match self.op {
            Op::Ball => q.length() - n[0],
            Op::Box => {
                // The rounding is part of the size, so it cannot be larger than half of it.
                let edge = n[3].min(n[0]).min(n[1]).min(n[2]).max(0.0);
                let [x, y, z] = [
                    q.x.abs() - n[0] + edge,
                    q.y.abs() - n[1] + edge,
                    q.z.abs() - n[2] + edge,
                ];
                let outside = vec3(x.max(0.0), y.max(0.0), z.max(0.0)).length();
                outside + x.max(y).max(z).min(0.0) - edge
            }
            Op::Cylinder => {
                let (x, y) = (flat - n[0], q.y.abs() - n[1]);
                x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0)
            }
            Op::Ring => (flat - n[0]).hypot(q.y) - n[1],
            _ => vec3(q.x, q.y - q.y.clamp(-n[0], n[0]), q.z).length() - n[1],
        }
    }

    /// The same formulas as [`Node::sample`] in GLSL: a function `vec4 field(vec3 p0)` with the color
    /// in `rgb` and the distance in `a`.
    ///
    /// `number` writes how the program gets the number with this index of [`Node::numbers`]. Usually,
    /// that is an array that the page can change.
    #[must_use]
    pub fn glsl(&self, number: impl Fn(usize) -> String) -> String {
        let mut writer = Writer {
            text: String::from(HELPERS),
            number: &number,
            numbers: 0,
            names: 0,
        };
        writer.text.push_str("vec4 field(vec3 p0) {\n");
        let result = writer.node(self, "p0");
        let _ = writeln!(writer.text, "  return {result};\n}}");
        writer.text
    }
}

/// The smooth minimum of Quilez with a parabola that is `k` wide. Where it is in effect, it lies
/// below both distances, which looks like a fillet of glue. The colors mix in the same place.
fn join(a: f64, one: Vec3, b: f64, other: Vec3, k: f64) -> (f64, Vec3) {
    if k <= 0.0 {
        return if a <= b { (a, one) } else { (b, other) };
    }
    let near = (1.0 - (a - b).abs() / k).max(0.0);
    let share = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    (
        a.min(b) - 0.25 * k * near * near,
        other * (1.0 - share) + one * share,
    )
}

const HELPERS: &str = "\
vec4 join(vec4 a, vec4 b, float k) {
  if (k <= 0.0) return a.a <= b.a ? a : b;
  float near = max(1.0 - abs(a.a - b.a) / k, 0.0);
  float share = clamp(0.5 + 0.5 * (b.a - a.a) / k, 0.0, 1.0);
  return vec4(mix(b.rgb, a.rgb, share), min(a.a, b.a) - 0.25 * k * near * near);
}
vec4 flip(vec4 a) { return vec4(a.rgb, -a.a); }
vec2 turned(vec2 v, float degrees) {
  float s = sin(radians(degrees));
  float c = cos(radians(degrees));
  return vec2(c * v.x + s * v.y, c * v.y - s * v.x);
}
float folded(float v, float gap, float most) {
  return gap <= 0.0 ? v : v - gap * clamp(floor(v / gap + 0.5), -most, most);
}
float boxed(vec3 q, vec3 size, float edge) {
  float e = max(min(edge, min(size.x, min(size.y, size.z))), 0.0);
  vec3 d = abs(q) - size + vec3(e);
  return length(max(d, vec3(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0) - e;
}
float barrel(vec3 q, float radius, float tall) {
  vec2 d = vec2(length(q.xz) - radius, abs(q.y) - tall);
  return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0);
}
";

struct Writer<'a> {
    text: String,
    number: &'a dyn Fn(usize) -> String,
    /// How many numbers are used up.
    numbers: usize,
    names: usize,
}

impl Writer<'_> {
    fn line(&mut self, text: &str) {
        let _ = writeln!(self.text, "  {text}");
    }

    /// Writes a node for the place `p`, and returns the name of its result.
    fn node(&mut self, node: &Node, p: &str) -> String {
        let n: Vec<String> = (0..node.numbers.len())
            .map(|i| (self.number)(self.numbers + i))
            .collect();
        self.numbers += n.len();
        self.names += 1;
        let id = self.names;
        let result = format!("d{id}");
        if node.op.is_shape() {
            let own = node.op.own_numbers();
            let [x, y, z, r, g, b] = [0, 1, 2, 3, 4, 5].map(|k| n[own + k].as_str());
            self.line(&format!("vec3 q{id} = {p} - vec3({x}, {y}, {z});"));
            let q = format!("q{id}");
            let distance = match node.op {
                Op::Ball => format!("length({q}) - {}", n[0]),
                Op::Box => format!("boxed({q}, vec3({}, {}, {}), {})", n[0], n[1], n[2], n[3]),
                Op::Cylinder => format!("barrel({q}, {}, {})", n[0], n[1]),
                Op::Ring => {
                    format!("length(vec2(length({q}.xz) - {}, {q}.y)) - {}", n[0], n[1])
                }
                _ => format!(
                    "length({q} - vec3(0.0, clamp({q}.y, -{0}, {0}), 0.0)) - {1}",
                    n[0], n[1]
                ),
            };
            self.line(&format!(
                "vec4 {result} = vec4(vec3({r}, {g}, {b}), {distance});"
            ));
            return result;
        }

        let mut place = p.to_string();
        let mut stretch = None;
        match node.op {
            Op::Move => {
                place = format!("p{id}");
                self.line(&format!(
                    "vec3 {place} = {p} - vec3({}, {}, {});",
                    n[0], n[1], n[2]
                ));
            }
            Op::Turn => {
                place = format!("p{id}");
                self.line(&format!("vec2 u{id} = turned({p}.xy, {});", n[2]));
                self.line(&format!(
                    "vec2 v{id} = turned(vec2({p}.z, u{id}.x), {});",
                    n[1]
                ));
                self.line(&format!(
                    "vec2 w{id} = turned(vec2(u{id}.y, v{id}.x), {});",
                    n[0]
                ));
                self.line(&format!("vec3 {place} = vec3(v{id}.y, w{id}.x, w{id}.y);"));
            }
            Op::Repeat => {
                place = format!("p{id}");
                self.line(&format!(
                    "vec3 {place} = vec3(folded({p}.x, {}, {2}), {p}.y, folded({p}.z, {}, {2}));",
                    n[0], n[1], n[2]
                ));
            }
            Op::Twist => {
                place = format!("p{id}");
                self.line(&format!("vec2 u{id} = turned({p}.zx, {} * {p}.y);", n[0]));
                self.line(&format!("vec3 {place} = vec3(u{id}.y, {p}.y, u{id}.x);"));
                self.line(&format!("float r{id} = radians({});", n[0]));
                self.line(&format!(
                    "float k{id} = sqrt(1.0 + r{id} * r{id} * dot({p}.xz, {p}.xz));"
                ));
                stretch = Some(format!("k{id}"));
            }
            _ => {}
        }

        let names: Vec<String> = (node.children.iter())
            .map(|child| self.node(child, &place))
            .collect();
        let all = names.into_iter().reduce(|a, b| match node.op {
            Op::Intersection => format!("flip(join(flip({a}), flip({b}), {}))", n[0]),
            Op::Difference => format!("flip(join(flip({a}), {b}, {}))", n[0]),
            Op::Union => format!("join({a}, {b}, {})", n[0]),
            _ => format!("join({a}, {b}, 0.0)"),
        });
        let all = all.unwrap_or_else(|| String::from("vec4(0.0, 0.0, 0.0, 1000.0)"));
        self.line(&format!("vec4 {result} = {all};"));
        match (node.op, stretch) {
            (Op::Round, _) => self.line(&format!("{result}.a = {result}.a - {};", n[0])),
            (Op::Onion, _) => {
                self.line(&format!("{result}.a = abs({result}.a) - 0.5 * {};", n[0]));
            }
            (_, Some(k)) => self.line(&format!("{result}.a = {result}.a / {k};")),
            _ => {}
        }
        result
    }
}
