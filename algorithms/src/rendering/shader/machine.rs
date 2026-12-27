//! Runs the tree of a shader for many pixels at once.
//!
//! A value is not one number here but a row of [`LANES`] numbers, one for each pixel of a group.
//! Every step works on the whole row. This is how graphics cards run shaders, and it is also fast
//! on a processor: the tree is walked once for all pixels of a group, and the loops over the rows
//! are so simple that the compiler turns them into vector instructions.
//!
//! The price is that a row cannot jump. At an `if`, both branches run, and a mask says which
//! pixels keep their results.

use super::syntax::{
    Action, COLOR, Kind, MOUSE, Node, One, PIXEL, Problem, Program, RESOLUTION, Statement, TIME,
    Three, Two, Type, Whole,
};
use super::{Inputs, Step};

/// Pixels that run together.
pub(super) const LANES: usize = 128;
/// A shader that takes more lines than this for one group is stopped.
const MOST_STEPS: usize = 100_000;

type Row = [f32; LANES];
/// Up to four numbers for each pixel. First come all x, then all y, and so on.
type Wide = [Row; 4];
/// The same for a value that is needed only for a moment.
type Brief = Box<[Row]>;
type Mask = [bool; LANES];

const EMPTY: Wide = [[0.0; LANES]; 4];

/// What to write down while a shader runs.
pub(super) enum Watch<'a> {
    Nothing,
    /// The last value that each pixel gave to a variable in this line.
    Line(usize, &'a mut Seen),
    /// Every step of one pixel of the group.
    Pixel(usize, &'a mut Vec<Step>),
}

/// The values of one line, for a group of pixels.
pub(super) struct Seen {
    pub values: Wide,
    pub size: Type,
    /// Pixels that ran the line.
    pub ran: Mask,
}

impl Seen {
    pub const fn new() -> Self {
        Self {
            values: EMPTY,
            size: Type::Void,
            ran: [false; LANES],
        }
    }
}

/// The memory of a shader while it runs.
#[derive(Debug, Clone, Default)]
pub(super) struct Machine {
    slots: Vec<Wide>,
    /// Memory for values in between, used again and again.
    spare: Vec<Brief>,
    steps: usize,
    /// Operations on single numbers, for one pixel.
    pub work: usize,
}

/// Which pixels take part, and which have left early.
#[derive(Clone, Copy)]
struct Flow {
    on: Mask,
    returned: Mask,
    broken: Mask,
    skipped: Mask,
}

impl Flow {
    /// Pixels that were on before a branch and did not leave in it.
    fn rejoin(&mut self, before: &Mask) {
        for (i, on) in self.on.iter_mut().enumerate() {
            *on = before[i] && !self.returned[i] && !self.broken[i] && !self.skipped[i];
        }
    }

    fn any(&self) -> bool {
        self.on.contains(&true)
    }
}

/// Applies a function to each pair of numbers. The result replaces `a`.
#[inline]
fn zip(a: &mut [Row], left: usize, b: &[Row], right: usize, f: impl Fn(f32, f32) -> f32) {
    spread(a, left, right);
    for k in 0..left.max(right) {
        let b = &b[if right == 1 { 0 } else { k }];
        for (x, y) in a[k].iter_mut().zip(b) {
            *x = f(*x, *y);
        }
    }
}

/// Copies one number to all parts of a vector.
fn spread(a: &mut [Row], count: usize, wanted: usize) {
    if count == 1 {
        let first = a[0];
        a[1..wanted.max(1)].fill(first);
    }
}

#[inline]
fn each(a: &mut [Row], count: usize, f: impl Fn(f32) -> f32) {
    for row in &mut a[..count] {
        for x in row {
            *x = f(*x);
        }
    }
}

/// The dot product, and the length with twice the same vector.
fn dot(a: &[Row], b: &[Row], count: usize) -> Row {
    let mut sum = [0.0; LANES];
    for (a, b) in a[..count].iter().zip(b) {
        for (s, (x, y)) in sum.iter_mut().zip(a.iter().zip(b)) {
            *s += x * y;
        }
    }
    sum
}

const fn truth(yes: bool) -> f32 {
    if yes { 1.0 } else { 0.0 }
}

impl Machine {
    /// Runs the shader for the pixels from `first` on, counted row by row from the lower left.
    /// The colors are in the slot of `gl_FragColor` afterwards.
    pub fn run(
        &mut self,
        program: &Program,
        inputs: &Inputs,
        first: usize,
        watch: &mut Watch,
    ) -> Result<&Wide, Problem> {
        self.slots.resize(program.slots, EMPTY);
        (self.steps, self.work) = (0, 0);
        let [width, height] = inputs.size;
        self.slots[COLOR] = EMPTY;
        for i in 0..LANES {
            let pixel = first + i;
            // The middle of a pixel is half a pixel away from its corner.
            self.slots[PIXEL][0][i] = (pixel % width.max(1)) as f32 + 0.5;
            self.slots[PIXEL][1][i] = (pixel / width.max(1)) as f32 + 0.5;
        }
        self.slots[RESOLUTION][0] = [width as f32; LANES];
        self.slots[RESOLUTION][1] = [height as f32; LANES];
        self.slots[TIME][0] = [inputs.time; LANES];
        self.slots[MOUSE][0] = [inputs.mouse[0]; LANES];
        self.slots[MOUSE][1] = [inputs.mouse[1]; LANES];
        let none = [false; LANES];
        let mut flow = Flow {
            on: [true; LANES],
            returned: none,
            broken: none,
            skipped: none,
        };
        self.block(program, &program.globals, &mut flow, watch, 0)?;
        self.block(
            program,
            &program.functions[program.main].body,
            &mut flow,
            watch,
            0,
        )?;
        Ok(&self.slots[COLOR])
    }

    fn take(&mut self) -> Brief {
        self.spare.pop().unwrap_or_else(|| Box::new(EMPTY))
    }

    fn block(
        &mut self,
        program: &Program,
        statements: &[Statement],
        flow: &mut Flow,
        watch: &mut Watch,
        result: usize,
    ) -> Result<(), Problem> {
        for statement in statements {
            if !flow.any() {
                break;
            }
            self.statement(program, statement, flow, watch, result)?;
        }
        Ok(())
    }

    fn statement(
        &mut self,
        program: &Program,
        statement: &Statement,
        flow: &mut Flow,
        watch: &mut Watch,
        result: usize,
    ) -> Result<(), Problem> {
        let line = statement.line;
        self.steps += 1;
        if self.steps > MOST_STEPS {
            return Err(Problem {
                line,
                message: "this loop runs for too long".to_owned(),
            });
        }
        match &statement.action {
            Action::Set {
                slot,
                size,
                parts,
                count,
                name,
                value,
            } => {
                let new = self.value(program, value, flow, watch)?;
                for (k, &part) in parts[..*count].iter().enumerate() {
                    let old = &mut self.slots[*slot][part as usize];
                    for ((old, new), on) in old.iter_mut().zip(&new[k]).zip(&flow.on) {
                        *old = if *on { *new } else { *old };
                    }
                }
                self.spare.push(new);
                if !name.is_empty() {
                    note(watch, line, name, *size, &self.slots[*slot], flow);
                }
            }
            Action::If(test, yes, no) => {
                let test_row = self.value(program, test, flow, watch)?;
                note(watch, line, "if", Type::Bool, &test_row, flow);
                let before = flow.on;
                for (i, on) in flow.on.iter_mut().enumerate() {
                    *on = before[i] && test_row[0][i] != 0.0;
                }
                self.block(program, yes, flow, watch, result)?;
                for (i, on) in flow.on.iter_mut().enumerate() {
                    *on = before[i] && test_row[0][i] == 0.0;
                }
                self.spare.push(test_row);
                self.block(program, no, flow, watch, result)?;
                flow.rejoin(&before);
            }
            Action::Loop { test, next, body } => {
                let (before, outer) = (flow.on, *flow);
                (flow.broken, flow.skipped) = ([false; LANES], [false; LANES]);
                loop {
                    let test_row = self.value(program, test, flow, watch)?;
                    for (on, test) in flow.on.iter_mut().zip(&test_row[0]) {
                        *on &= *test != 0.0;
                    }
                    self.spare.push(test_row);
                    if !flow.any() {
                        break;
                    }
                    let round = flow.on;
                    self.block(program, body, flow, watch, result)?;
                    flow.skipped = [false; LANES];
                    flow.rejoin(&round);
                    if flow.any() {
                        self.statement(program, next, flow, &mut Watch::Nothing, result)?;
                    }
                }
                (flow.broken, flow.skipped) = (outer.broken, outer.skipped);
                flow.rejoin(&before);
            }
            Action::Return(value) => {
                if let Some(value) = value {
                    let new = self.value(program, value, flow, watch)?;
                    let count = value.size.count();
                    for (old, new) in self.slots[result][..count].iter_mut().zip(new.iter()) {
                        for ((old, new), on) in old.iter_mut().zip(new).zip(&flow.on) {
                            *old = if *on { *new } else { *old };
                        }
                    }
                    self.spare.push(new);
                    note(watch, line, "return", value.size, &self.slots[result], flow);
                }
                leave(&mut flow.on, &mut flow.returned);
            }
            Action::Break => leave(&mut flow.on, &mut flow.broken),
            Action::Continue => leave(&mut flow.on, &mut flow.skipped),
            Action::Run(value) => {
                let row = self.value(program, value, flow, watch)?;
                self.spare.push(row);
            }
        }
        Ok(())
    }

    /// Computes a value for all pixels, also for those that are off. That is allowed because only
    /// `Set` and `Return` have an effect, and they look at the mask.
    fn value(
        &mut self,
        program: &Program,
        node: &Node,
        flow: &Flow,
        watch: &mut Watch,
    ) -> Result<Brief, Problem> {
        let count = node.size.count();
        Ok(match &node.kind {
            Kind::Constant(v) => {
                let mut out = self.take();
                for (row, v) in out[..count].iter_mut().zip(v) {
                    *row = [*v; LANES];
                }
                out
            }
            Kind::Slot(slot) => {
                let mut out = self.take();
                out[..count].copy_from_slice(&self.slots[*slot][..count]);
                out
            }
            Kind::Parts(of, parts) => {
                let from = self.value(program, of, flow, watch)?;
                let mut out = self.take();
                for (row, &part) in out[..count].iter_mut().zip(parts) {
                    *row = from[part as usize];
                }
                self.spare.push(from);
                out
            }
            Kind::Build(arguments) => {
                let mut out = self.take();
                let mut filled = 0;
                for argument in arguments {
                    let from = self.value(program, argument, flow, watch)?;
                    let more = argument.size.count().min(count - filled);
                    out[filled..filled + more].copy_from_slice(&from[..more]);
                    filled += more;
                    self.spare.push(from);
                }
                if filled == 1 && node.size == Type::Mat2 {
                    let x = out[0];
                    out.copy_from_slice(&[x, [0.0; LANES], [0.0; LANES], x]);
                } else {
                    spread(&mut out, filled, count);
                }
                out
            }
            Kind::One(function, of) => {
                let mut a = self.value(program, of, flow, watch)?;
                self.work += count;
                apply_one(*function, &mut a, count);
                a
            }
            Kind::Two(function, a, b) => {
                let sizes = [a.size.count(), b.size.count()];
                let mut a = self.value(program, a, flow, watch)?;
                let b = self.value(program, b, flow, watch)?;
                self.work += count;
                apply_two(*function, &mut a, &b, sizes);
                self.spare.push(b);
                a
            }
            Kind::Three(function, of) => {
                let sizes = [0, 1, 2].map(|k| of[k].size.count());
                let mut a = self.value(program, &of[0], flow, watch)?;
                let b = self.value(program, &of[1], flow, watch)?;
                let c = self.value(program, &of[2], flow, watch)?;
                self.work += 3 * count;
                apply_three(*function, &mut a, [&b, &c], sizes, count);
                self.spare.extend([b, c]);
                a
            }
            Kind::Length(of) => {
                let parts = of.size.count();
                let mut a = self.value(program, of, flow, watch)?;
                self.work += 2 * parts;
                a[0] = dot(&a, &a, parts).map(f32::sqrt);
                a
            }
            Kind::Normalize(of) => {
                let mut a = self.value(program, of, flow, watch)?;
                self.work += 3 * count;
                let long = dot(&a, &a, count).map(f32::sqrt);
                for row in &mut a[..count] {
                    for (x, long) in row.iter_mut().zip(&long) {
                        *x /= long;
                    }
                }
                a
            }
            Kind::Whole(function, a, b) => {
                let parts = a.size.count();
                let mut a = self.value(program, a, flow, watch)?;
                let b = self.value(program, b, flow, watch)?;
                self.work += 2 * parts;
                apply_whole(*function, &mut a, &b, parts);
                self.spare.push(b);
                a
            }
            Kind::Choose(of) => {
                let test = self.value(program, &of[0], flow, watch)?;
                let mut yes = self.value(program, &of[1], flow, watch)?;
                let no = self.value(program, &of[2], flow, watch)?;
                self.work += count;
                for (yes, no) in yes[..count].iter_mut().zip(no.iter()) {
                    for ((yes, no), test) in yes.iter_mut().zip(no).zip(&test[0]) {
                        *yes = if *test == 0.0 { *no } else { *yes };
                    }
                }
                self.spare.extend([test, no]);
                yes
            }
            Kind::Call(index, arguments) => {
                let function = &program.functions[*index];
                // All arguments first, because one of them may call the same function.
                let mut values = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    values.push(self.value(program, argument, flow, watch)?);
                }
                for ((slot, size), value) in function.parameters.iter().zip(values) {
                    self.slots[*slot][..size.count()].copy_from_slice(&value[..size.count()]);
                    self.spare.push(value);
                }
                let none = [false; LANES];
                let mut inside = Flow {
                    on: flow.on,
                    returned: none,
                    broken: none,
                    skipped: none,
                };
                self.block(
                    program,
                    &function.body,
                    &mut inside,
                    watch,
                    function.result.0,
                )?;
                let mut out = self.take();
                out[..count].copy_from_slice(&self.slots[function.result.0][..count]);
                out
            }
        })
    }
}

/// Switches the active pixels off and remembers why.
fn leave(on: &mut Mask, why: &mut Mask) {
    for (on, why) in on.iter_mut().zip(why) {
        *why |= *on;
        *on = false;
    }
}

fn note(watch: &mut Watch, line: usize, name: &str, size: Type, values: &[Row], flow: &Flow) {
    match watch {
        Watch::Nothing => {}
        Watch::Line(wanted, seen) => {
            if *wanted == line {
                seen.size = size;
                for (new, old) in values.iter().zip(&mut seen.values) {
                    for ((new, old), on) in new.iter().zip(old).zip(&flow.on) {
                        *old = if *on { *new } else { *old };
                    }
                }
                for (ran, on) in seen.ran.iter_mut().zip(&flow.on) {
                    *ran |= *on;
                }
            }
        }
        Watch::Pixel(lane, steps) => {
            if flow.on[*lane] {
                let value = [0, 1, 2, 3].map(|k| {
                    if k < size.count() {
                        values[k][*lane]
                    } else {
                        0.0
                    }
                });
                steps.push(Step {
                    line,
                    name: name.to_owned(),
                    size,
                    value,
                });
            }
        }
    }
}

fn apply_one(function: One, a: &mut [Row], n: usize) {
    match function {
        One::Negative => each(a, n, |x| -x),
        One::Not => each(a, n, |x| truth(x == 0.0)),
        One::Truncate => each(a, n, f32::trunc),
        One::Truth => each(a, n, |x| truth(x != 0.0)),
        One::Sin => each(a, n, f32::sin),
        One::Cos => each(a, n, f32::cos),
        One::Tan => each(a, n, f32::tan),
        One::Asin => each(a, n, f32::asin),
        One::Acos => each(a, n, f32::acos),
        One::Atan => each(a, n, f32::atan),
        One::Exp => each(a, n, f32::exp),
        One::Log => each(a, n, f32::ln),
        One::Exp2 => each(a, n, f32::exp2),
        One::Log2 => each(a, n, f32::log2),
        One::Sqrt => each(a, n, f32::sqrt),
        One::InverseSqrt => each(a, n, |x| 1.0 / x.sqrt()),
        One::Abs => each(a, n, f32::abs),
        One::Sign => each(a, n, |x| {
            if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            }
        }),
        One::Floor => each(a, n, f32::floor),
        One::Ceil => each(a, n, f32::ceil),
        One::Fract => each(a, n, |x| x - x.floor()),
        One::Radians => each(a, n, f32::to_radians),
        One::Degrees => each(a, n, f32::to_degrees),
    }
}

fn apply_two(function: Two, a: &mut [Row], b: &[Row], [left, right]: [usize; 2]) {
    match function {
        Two::Add => zip(a, left, b, right, |x, y| x + y),
        Two::Subtract => zip(a, left, b, right, |x, y| x - y),
        Two::Multiply => zip(a, left, b, right, |x, y| x * y),
        Two::Divide => zip(a, left, b, right, |x, y| x / y),
        Two::DivideWhole => zip(a, left, b, right, |x, y| (x / y).trunc()),
        Two::Less => zip(a, left, b, right, |x, y| truth(x < y)),
        Two::LessOrEqual => zip(a, left, b, right, |x, y| truth(x <= y)),
        Two::And | Two::Min => zip(a, left, b, right, |x, y| if y < x { y } else { x }),
        Two::Or | Two::Max => zip(a, left, b, right, |x, y| if x < y { y } else { x }),
        Two::Modulo => zip(a, left, b, right, |x, y| x - y * (x / y).floor()),
        Two::Power => zip(a, left, b, right, f32::powf),
        Two::Step => zip(a, left, b, right, |edge, x| truth(x >= edge)),
        Two::Atan2 => zip(a, left, b, right, f32::atan2),
    }
}

fn apply_three(
    function: Three,
    a: &mut [Row],
    [b, c]: [&[Row]; 2],
    sizes: [usize; 3],
    count: usize,
) {
    spread(a, sizes[0], count);
    for k in 0..count {
        let b = &b[if sizes[1] == 1 { 0 } else { k }];
        let c = &c[if sizes[2] == 1 { 0 } else { k }];
        let rows = a[k].iter_mut().zip(b.iter().zip(c));
        match function {
            Three::Clamp => rows.for_each(|(x, (low, high))| *x = x.max(*low).min(*high)),
            Three::Mix => rows.for_each(|(x, (y, t))| *x = *x * (1.0 - t) + y * t),
            Three::Smoothstep => rows.for_each(|(low, (high, x))| {
                let t = ((x - *low) / (high - *low)).clamp(0.0, 1.0);
                *low = t * t * (3.0 - 2.0 * t);
            }),
        }
    }
}

fn apply_whole(function: Whole, a: &mut [Row], b: &[Row], parts: usize) {
    match function {
        Whole::Dot => a[0] = dot(a, b, parts),
        Whole::Equal => {
            let mut same = [1.0; LANES];
            for (a, b) in a[..parts].iter().zip(b) {
                for (s, (x, y)) in same.iter_mut().zip(a.iter().zip(b)) {
                    *s *= truth(x == y);
                }
            }
            a[0] = same;
        }
        // a − 2 (a · b) b
        Whole::Reflect => {
            let along = dot(a, b, parts);
            for (a, b) in a[..parts].iter_mut().zip(b) {
                for (x, (y, d)) in a.iter_mut().zip(b.iter().zip(&along)) {
                    *x -= 2.0 * d * y;
                }
            }
        }
        Whole::Cross => by_pixel(a, b, |a, b| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
                0.0,
            ]
        }),
        // A matrix is stored column by column.
        Whole::MatrixVector => {
            by_pixel(a, b, |m, v| {
                [
                    m[0] * v[0] + m[2] * v[1],
                    m[1] * v[0] + m[3] * v[1],
                    0.0,
                    0.0,
                ]
            });
        }
        Whole::VectorMatrix => {
            by_pixel(a, b, |v, m| {
                [
                    v[0] * m[0] + v[1] * m[1],
                    v[0] * m[2] + v[1] * m[3],
                    0.0,
                    0.0,
                ]
            });
        }
        Whole::MatrixMatrix => by_pixel(a, b, |a, b| {
            [
                a[0] * b[0] + a[2] * b[1],
                a[1] * b[0] + a[3] * b[1],
                a[0] * b[2] + a[2] * b[3],
                a[1] * b[2] + a[3] * b[3],
            ]
        }),
    }
}

/// For functions that need all parts of both values.
#[inline]
fn by_pixel(a: &mut [Row], b: &[Row], f: impl Fn([f32; 4], [f32; 4]) -> [f32; 4]) {
    for i in 0..LANES {
        let out = f([0, 1, 2, 3].map(|k| a[k][i]), [0, 1, 2, 3].map(|k| b[k][i]));
        for (row, v) in a.iter_mut().zip(out) {
            row[i] = v;
        }
    }
}
