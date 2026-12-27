//! From the text of a shader to a tree that a machine can run.
//!
//! Three steps in one pass over the text: letters become words, words become a tree, and every part
//! of the tree gets a type. GLSL asks for each name to be declared before its use, so one pass is
//! enough. Each variable of the program gets its own place in memory. That works because a shader
//! must not call itself, so no variable is ever needed twice at the same time.

use std::fmt;

/// The kinds of values. Whole numbers and truth values are stored as floating-point numbers, too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    /// No value, for functions that return nothing.
    Void,
    /// `true` is stored as 1 and `false` as 0.
    Bool,
    /// A whole number, mostly to count the rounds of a loop.
    Int,
    /// One number.
    Float,
    /// Two numbers, such as a place.
    Vec2,
    /// Three numbers, such as a color.
    Vec3,
    /// Four numbers, such as a color with its opacity.
    Vec4,
    /// Two columns of two numbers, such as a rotation.
    Mat2,
}

impl Type {
    /// How many numbers a value has.
    #[must_use]
    pub const fn count(self) -> usize {
        match self {
            Self::Void => 0,
            Self::Bool | Self::Int | Self::Float => 1,
            Self::Vec2 => 2,
            Self::Vec3 => 3,
            Self::Vec4 | Self::Mat2 => 4,
        }
    }

    const fn is_vector(self) -> bool {
        matches!(self, Self::Vec2 | Self::Vec3 | Self::Vec4)
    }

    /// Numbers that `sin`, `mix` and the like accept.
    const fn is_real(self) -> bool {
        matches!(self, Self::Float) || self.is_vector()
    }

    fn vector(count: usize) -> Self {
        [Self::Float, Self::Vec2, Self::Vec3, Self::Vec4][count - 1]
    }

    fn with_article(self) -> String {
        format!("{} {self}", if self == Self::Int { "an" } else { "a" })
    }

    fn named(word: &str) -> Option<Self> {
        Some(match word {
            "void" => Self::Void,
            "bool" => Self::Bool,
            "int" => Self::Int,
            "float" => Self::Float,
            "vec2" => Self::Vec2,
            "vec3" => Self::Vec3,
            "vec4" => Self::Vec4,
            "mat2" => Self::Mat2,
            _ => return None,
        })
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Void => "void",
            Self::Bool => "bool",
            Self::Int => "int",
            Self::Float => "float",
            Self::Vec2 => "vec2",
            Self::Vec3 => "vec3",
            Self::Vec4 => "vec4",
            Self::Mat2 => "mat2",
        })
    }
}

/// What is wrong with a shader, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// Line in the text, counted from 1.
    pub line: usize,
    /// One sentence for the person who wrote the shader.
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for Problem {}

/// Functions of one number, applied to each part of a vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum One {
    Negative,
    Not,
    Truncate,
    Truth,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Exp,
    Log,
    Exp2,
    Log2,
    Sqrt,
    InverseSqrt,
    Abs,
    Sign,
    Floor,
    Ceil,
    Fract,
    Radians,
    Degrees,
}

/// Functions of two numbers, applied part by part. One number also pairs with a whole vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Two {
    Add,
    Subtract,
    Multiply,
    Divide,
    DivideWhole,
    Less,
    LessOrEqual,
    And,
    Or,
    Min,
    Max,
    Modulo,
    Power,
    Step,
    Atan2,
}

/// Functions of three numbers, applied part by part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Three {
    Clamp,
    Mix,
    Smoothstep,
}

/// Functions that look at a vector as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Whole {
    Dot,
    Cross,
    Equal,
    Reflect,
    MatrixVector,
    VectorMatrix,
    MatrixMatrix,
}

/// A part of the tree that has a value.
#[derive(Debug, Clone)]
pub(super) struct Node {
    pub kind: Kind,
    pub size: Type,
}

#[derive(Debug, Clone)]
pub(super) enum Kind {
    Constant([f32; 4]),
    Slot(usize),
    /// Picks parts, as in `color.rg`. The type of the node says how many.
    Parts(Box<Node>, [u8; 4]),
    /// `vec3(a, b)`, or one number for all parts, or for the diagonal of a matrix.
    Build(Vec<Node>),
    Length(Box<Node>),
    Normalize(Box<Node>),
    One(One, Box<Node>),
    Two(Two, Box<Node>, Box<Node>),
    Three(Three, Box<[Node; 3]>),
    Whole(Whole, Box<Node>, Box<Node>),
    Choose(Box<[Node; 3]>),
    Call(usize, Vec<Node>),
}

/// One line of work, or a group of them.
#[derive(Debug, Clone)]
pub(super) struct Statement {
    pub line: usize,
    pub action: Action,
}

#[derive(Debug, Clone)]
pub(super) enum Action {
    /// Writes some parts of a variable. A variable without a name stays out of reports.
    Set {
        slot: usize,
        size: Type,
        parts: [u8; 4],
        count: usize,
        name: String,
        value: Node,
    },
    If(Node, Vec<Statement>, Vec<Statement>),
    Loop {
        test: Node,
        next: Box<Statement>,
        body: Vec<Statement>,
    },
    Return(Option<Node>),
    Break,
    Continue,
    Run(Node),
}

#[derive(Debug, Clone)]
pub(super) struct Function {
    pub name: String,
    pub parameters: Vec<(usize, Type)>,
    pub result: (usize, Type),
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone)]
pub(super) struct Program {
    pub slots: usize,
    /// Constants outside of functions, which run first.
    pub globals: Vec<Statement>,
    pub functions: Vec<Function>,
    pub main: usize,
}

/// Places of the variables that every shader has.
pub(super) const COLOR: usize = 0;
pub(super) const PIXEL: usize = 1;
pub(super) const RESOLUTION: usize = 2;
pub(super) const TIME: usize = 3;
pub(super) const MOUSE: usize = 4;

/// Deeper brackets than this are a mistake, and would use up the stack.
const DEEPEST: usize = 48;

#[derive(Debug, Clone, PartialEq)]
enum Word {
    Name(String),
    Whole(f32),
    Real(f32),
    Sign(&'static str),
    End,
}

/// Longer signs come first, so that `<=` does not become `<` and `=`.
const SIGNS: [&str; 33] = [
    "&&", "||", "<=", ">=", "==", "!=", "+=", "-=", "*=", "/=", "++", "--", "(", ")", "{", "}",
    "[", "]", ",", ".", ";", "+", "-", "*", "/", "<", ">", "=", "!", "?", ":", "%", "&",
];

fn problem<T>(line: usize, message: impl Into<String>) -> Result<T, Problem> {
    let message = message.into();
    Err(Problem { line, message })
}

/// Cuts the text into words. Comments disappear, and names from `#define` are replaced.
fn words(text: &str) -> Result<Vec<(Word, usize)>, Problem> {
    let mut out = Vec::new();
    let mut short: Vec<(String, Vec<Word>)> = Vec::new();
    let mut in_comment = false;
    let mut comment_start = 0;
    let mut line = 0;
    for source in text.lines() {
        line += 1;
        let start = out.len();
        let mut rest = source;
        let macro_line = !in_comment && source.trim_start().starts_with('#');
        if macro_line {
            let command = source.trim_start()[1..].trim_start();
            let Some(define) = command.strip_prefix("define ") else {
                // `#ifdef GL_ES` and `#endif` stand around the line about precision in many shaders.
                if ["ifdef", "ifndef", "endif", "version"]
                    .iter()
                    .any(|w| command.starts_with(w))
                {
                    continue;
                }
                return problem(line, "of all lines with #, only #define is known here");
            };
            rest = define;
        }
        while !rest.is_empty() {
            if in_comment {
                match rest.find("*/") {
                    Some(end) => (in_comment, rest) = (false, &rest[end + 2..]),
                    None => rest = "",
                }
                continue;
            }
            let first = rest.chars().next().unwrap_or(' ');
            if first.is_whitespace() {
                rest = &rest[first.len_utf8()..];
            } else if rest.starts_with("//") {
                rest = "";
            } else if rest.starts_with("/*") {
                (in_comment, comment_start, rest) = (true, line, &rest[2..]);
            } else if first.is_ascii_alphabetic() || first == '_' {
                let end = rest
                    .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .unwrap_or(rest.len());
                let name = &rest[..end];
                rest = &rest[end..];
                match short.iter().find(|(known, _)| known == name) {
                    Some((_, meaning)) if !macro_line => {
                        out.extend(meaning.iter().map(|w| (w.clone(), line)));
                    }
                    _ => out.push((Word::Name(name.to_owned()), line)),
                }
            } else if first.is_ascii_digit()
                || (first == '.' && rest[1..].starts_with(|c: char| c.is_ascii_digit()))
            {
                let end = number_length(rest);
                let digits = &rest[..end];
                rest = &rest[end..];
                let Ok(value) = digits.parse::<f32>() else {
                    return problem(line, format!("{digits} is not a number"));
                };
                let whole = digits.bytes().all(|b| b.is_ascii_digit());
                out.push((
                    if whole {
                        Word::Whole(value)
                    } else {
                        Word::Real(value)
                    },
                    line,
                ));
            } else if let Some(sign) = SIGNS.iter().find(|s| rest.starts_with(**s)) {
                rest = &rest[sign.len()..];
                out.push((Word::Sign(sign), line));
            } else {
                return problem(line, format!("the sign {first} has no meaning here"));
            }
        }
        if macro_line {
            let mut meaning = out.split_off(start).into_iter().map(|(word, _)| word);
            match meaning.next() {
                Some(Word::Name(name)) => short.push((name, meaning.collect())),
                _ => return problem(line, "#define needs a name and its meaning"),
            }
        }
    }
    if in_comment {
        return problem(comment_start, "this comment has no end");
    }
    out.push((Word::End, line.max(1)));
    Ok(out)
}

/// Length of a number such as `12`, `0.5`, `.5`, `1.` or `2e-3` at the start of a text.
fn number_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    let digits = |mut at: usize| {
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        at
    };
    let mut end = digits(0);
    if bytes.get(end) == Some(&b'.') {
        end = digits(end + 1);
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(end + 1 + sign);
        if exponent > end + 1 + sign {
            end = exponent;
        }
    }
    end
}

#[derive(Debug, Clone)]
struct Variable {
    name: String,
    slot: usize,
    size: Type,
    fixed: bool,
}

struct Reader {
    words: Vec<(Word, usize)>,
    at: usize,
    depth: usize,
    slots: usize,
    /// All names that are known at this point. Leaving a block cuts the list back.
    known: Vec<Variable>,
    functions: Vec<Function>,
    /// Return type of the function that is being read.
    result: Type,
    loops: usize,
}

/// Reads a whole shader.
pub(super) fn read(text: &str) -> Result<Program, Problem> {
    let given = [
        ("gl_FragColor", Type::Vec4, false),
        ("gl_FragCoord", Type::Vec4, true),
        ("u_resolution", Type::Vec2, true),
        ("u_time", Type::Float, true),
        ("u_mouse", Type::Vec2, true),
    ];
    let known = given
        .iter()
        .enumerate()
        .map(|(slot, &(name, size, fixed))| Variable {
            name: name.to_owned(),
            slot,
            size,
            fixed,
        });
    let mut reader = Reader {
        words: words(text)?,
        at: 0,
        depth: 0,
        slots: given.len(),
        known: known.collect(),
        functions: Vec::new(),
        result: Type::Void,
        loops: 0,
    };
    let globals = reader.file()?;
    let line = reader.line();
    let Some(main) = reader.functions.iter().position(|f| f.name == "main") else {
        return problem(line, "there is no function main");
    };
    Ok(Program {
        slots: reader.slots,
        globals,
        functions: reader.functions,
        main,
    })
}

impl Reader {
    fn word(&self) -> &Word {
        &self.words[self.at].0
    }

    fn line(&self) -> usize {
        self.words[self.at].1
    }

    /// The line of the last word that was read. A missing semicolon belongs there.
    fn last_line(&self) -> usize {
        self.words[self.at.saturating_sub(1)].1
    }

    fn next(&mut self) -> Word {
        let word = self.words[self.at].0.clone();
        self.at = (self.at + 1).min(self.words.len() - 1);
        word
    }

    fn takes(&mut self, sign: &str) -> bool {
        let found = matches!(self.word(), Word::Sign(s) if *s == sign);
        if found {
            self.next();
        }
        found
    }

    fn takes_name(&mut self, name: &str) -> bool {
        let found = matches!(self.word(), Word::Name(n) if n == name);
        if found {
            self.next();
        }
        found
    }

    fn expect(&mut self, sign: &str) -> Result<(), Problem> {
        if self.takes(sign) {
            return Ok(());
        }
        let found = match self.word() {
            Word::Name(n) => n.clone(),
            Word::Whole(v) | Word::Real(v) => v.to_string(),
            Word::Sign(s) => (*s).to_owned(),
            Word::End => "the end".to_owned(),
        };
        problem(
            self.last_line(),
            format!("{sign} is missing before {found}"),
        )
    }

    fn name(&mut self, what: &str) -> Result<String, Problem> {
        match self.next() {
            Word::Name(name) => Ok(name),
            _ => problem(self.last_line(), format!("a name for {what} is missing")),
        }
    }

    /// A type at this point, without reading it.
    fn sees_type(&self) -> Option<Type> {
        match self.word() {
            Word::Name(n) => Type::named(n),
            _ => None,
        }
    }

    fn skip_precision(&mut self) {
        for word in ["highp", "mediump", "lowp"] {
            self.takes_name(word);
        }
    }

    fn declare(&mut self, name: String, size: Type, fixed: bool) -> usize {
        let slot = self.slots;
        self.slots += 1;
        self.known.push(Variable {
            name,
            slot,
            size,
            fixed,
        });
        slot
    }

    fn file(&mut self) -> Result<Vec<Statement>, Problem> {
        let mut globals = Vec::new();
        while *self.word() != Word::End {
            let line = self.line();
            if self.takes_name("precision") {
                while *self.word() != Word::End && !self.takes(";") {
                    self.next();
                }
                continue;
            }
            if self.takes_name("uniform") {
                self.skip_precision();
                let size = self.sees_type();
                self.next();
                let name = self.name("the uniform")?;
                self.expect(";")?;
                let fits = self.known[..5]
                    .iter()
                    .any(|v| v.name == name && Some(v.size) == size);
                if !fits || !name.starts_with("u_") {
                    return problem(
                        line,
                        "this page only sends vec2 u_resolution, vec2 u_mouse and float u_time",
                    );
                }
                continue;
            }
            let fixed = self.takes_name("const");
            self.skip_precision();
            let Some(size) = self.sees_type() else {
                return problem(
                    line,
                    "a function or a constant should start here, with its type",
                );
            };
            self.next();
            let name = self.name("it")?;
            if self.takes("(") {
                self.function(size, name, line)?;
            } else {
                self.variables(size, name, fixed, &mut globals)?;
            }
        }
        Ok(globals)
    }

    fn function(&mut self, size: Type, name: String, line: usize) -> Result<(), Problem> {
        let outside = self.known.len();
        let mut parameters = Vec::new();
        if !self.takes(")") {
            loop {
                self.takes_name("in");
                self.skip_precision();
                let Some(of) = self.sees_type() else {
                    return problem(self.line(), "a parameter needs a type, for example vec2 p");
                };
                self.next();
                if of == Type::Void {
                    break;
                }
                let parameter = self.name("the parameter")?;
                parameters.push((self.declare(parameter, of, false), of));
                if !self.takes(",") {
                    break;
                }
            }
            self.expect(")")?;
        }
        let result = (self.slots, size);
        self.slots += 1;
        self.result = size;
        self.expect("{")?;
        let body = self.block()?;
        self.known.truncate(outside);
        if size != Type::Void && !always_returns(&body) {
            return problem(
                line,
                format!("{name} does not return a {size} on every way through"),
            );
        }
        self.functions.push(Function {
            name,
            parameters,
            result,
            body,
        });
        Ok(())
    }

    /// Statements up to the closing bracket. Names from inside are forgotten afterwards.
    fn block(&mut self) -> Result<Vec<Statement>, Problem> {
        let outside = self.known.len();
        let mut out = Vec::new();
        while !self.takes("}") {
            if *self.word() == Word::End {
                return problem(self.last_line(), "a closing } is missing");
            }
            self.statement(&mut out)?;
        }
        self.known.truncate(outside);
        Ok(out)
    }

    /// The body of `if` and `for`: a block or a single statement.
    fn body(&mut self) -> Result<Vec<Statement>, Problem> {
        self.deeper()?;
        let body = if self.takes("{") {
            self.block()?
        } else {
            let outside = self.known.len();
            let mut one = Vec::new();
            self.statement(&mut one)?;
            self.known.truncate(outside);
            one
        };
        self.depth -= 1;
        Ok(body)
    }

    fn deeper(&mut self) -> Result<(), Problem> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return problem(
                self.line(),
                "there are too many brackets inside of each other",
            );
        }
        Ok(())
    }

    fn statement(&mut self, out: &mut Vec<Statement>) -> Result<(), Problem> {
        let line = self.line();
        let action = if self.takes(";") {
            return Ok(());
        } else if self.takes("{") {
            self.deeper()?;
            out.extend(self.block()?);
            self.depth -= 1;
            return Ok(());
        } else if self.takes_name("if") {
            self.expect("(")?;
            let test = self.truth("if")?;
            self.expect(")")?;
            let yes = self.body()?;
            let no = if self.takes_name("else") {
                self.body()?
            } else {
                Vec::new()
            };
            Action::If(test, yes, no)
        } else if self.takes_name("for") {
            return self.repeat(line, out);
        } else if self.takes_name("return") {
            let value = if self.takes(";") {
                None
            } else {
                let value = self.value()?;
                self.expect(";")?;
                Some(value)
            };
            let given = value.as_ref().map_or(Type::Void, |v| v.size);
            if given != self.result {
                return problem(
                    line,
                    format!("this function returns {}, not {given}", self.result),
                );
            }
            Action::Return(value)
        } else if matches!(self.word(), Word::Name(n) if n == "break" || n == "continue") {
            let word = self.name("it")?;
            self.expect(";")?;
            if self.loops == 0 {
                return problem(line, format!("{word} only works in a loop"));
            }
            if word == "break" {
                Action::Break
            } else {
                Action::Continue
            }
        } else {
            let fixed = self.takes_name("const");
            self.skip_precision();
            // `vec2(1.0)` alone would be a value, but nobody writes that as a statement.
            if let Some(size) = self.sees_type() {
                self.next();
                let name = self.name("the variable")?;
                return self.variables(size, name, fixed, out);
            }
            let statement = self.assignment()?;
            self.expect(";")?;
            out.push(statement);
            return Ok(());
        };
        out.push(Statement { line, action });
        Ok(())
    }

    /// `for (start; test; next) body` becomes the start and a loop.
    fn repeat(&mut self, line: usize, out: &mut Vec<Statement>) -> Result<(), Problem> {
        let outside = self.known.len();
        self.expect("(")?;
        self.statement(out)?;
        let test = self.truth("for")?;
        self.expect(";")?;
        let next = Box::new(self.assignment()?);
        self.expect(")")?;
        self.loops += 1;
        let body = self.body()?;
        self.loops -= 1;
        self.known.truncate(outside);
        out.push(Statement {
            line,
            action: Action::Loop { test, next, body },
        });
        Ok(())
    }

    /// The rest of `float a = 1.0, b;` after the first name.
    fn variables(
        &mut self,
        size: Type,
        mut name: String,
        fixed: bool,
        out: &mut Vec<Statement>,
    ) -> Result<(), Problem> {
        if size == Type::Void {
            return problem(self.last_line(), "a variable cannot be void");
        }
        loop {
            let line = self.last_line();
            let (value, shown) = if self.takes("=") {
                (self.value()?, name.clone())
            } else {
                (
                    Node {
                        kind: Kind::Constant([0.0; 4]),
                        size,
                    },
                    String::new(),
                )
            };
            if value.size != size {
                return problem(
                    line,
                    format!(
                        "{name} is {}, but the value is {}{}",
                        size.with_article(),
                        value.size.with_article(),
                        hint(size, value.size)
                    ),
                );
            }
            // The new name is not known inside of its own value.
            let slot = self.declare(name, size, fixed);
            out.push(Statement {
                line,
                action: Action::Set {
                    slot,
                    size,
                    parts: [0, 1, 2, 3],
                    count: size.count(),
                    name: shown,
                    value,
                },
            });
            if !self.takes(",") {
                break;
            }
            name = self.name("the variable")?;
        }
        self.expect(";")
    }

    /// `color.r *= 0.5`, `i++`, or a call without a result. It does not read the semicolon.
    fn assignment(&mut self) -> Result<Statement, Problem> {
        let line = self.line();
        if self.takes("++") || self.takes("--") {
            return problem(line, "write i++ instead of ++i here");
        }
        let target = self.value()?;
        let (kind, sign) = if self.takes("=") {
            (None, "=")
        } else if self.takes("++") {
            (Some(Two::Add), "++")
        } else if self.takes("--") {
            (Some(Two::Subtract), "--")
        } else if self.takes("+=") {
            (Some(Two::Add), "+=")
        } else if self.takes("-=") {
            (Some(Two::Subtract), "-=")
        } else if self.takes("*=") {
            (Some(Two::Multiply), "*=")
        } else if self.takes("/=") {
            (Some(Two::Divide), "/=")
        } else if matches!(target.kind, Kind::Call(..)) {
            return Ok(Statement {
                line,
                action: Action::Run(target),
            });
        } else {
            return problem(line, "this line has a value, but does nothing with it");
        };
        let (slot, parts) = match &target.kind {
            Kind::Slot(slot) => (*slot, [0, 1, 2, 3]),
            Kind::Parts(of, parts) => match of.kind {
                Kind::Slot(slot) => (slot, *parts),
                _ => return problem(line, "the left side has to be a variable"),
            },
            _ => return problem(line, "the left side has to be a variable"),
        };
        let count = target.size.count();
        if (1..count).any(|i| parts[..i].contains(&parts[i])) {
            return problem(line, "the same part stands twice on the left side");
        }
        // Slots of functions and parameters are always writable, so a missing name is fine.
        let variable = self.known.iter().rev().find(|v| v.slot == slot).cloned();
        let Some(variable) = variable else {
            return problem(line, "the left side has to be a variable");
        };
        if variable.fixed {
            return problem(line, format!("{} cannot change", variable.name));
        }
        let right = match sign {
            "=" => self.value()?,
            "++" | "--" => {
                let one = if target.size == Type::Int {
                    Type::Int
                } else {
                    Type::Float
                };
                Node {
                    kind: Kind::Constant([1.0; 4]),
                    size: one,
                }
            }
            _ => self.value()?,
        };
        let size = target.size;
        let value = match kind {
            None => right,
            Some(two) => arithmetic(two, target, right, line)?,
        };
        if value.size != size {
            return problem(
                line,
                format!(
                    "the left side is {}, but the value is {}{}",
                    size.with_article(),
                    value.size.with_article(),
                    hint(size, value.size)
                ),
            );
        }
        let action = Action::Set {
            slot,
            size: variable.size,
            parts,
            count,
            name: variable.name,
            value,
        };
        Ok(Statement { line, action })
    }

    fn truth(&mut self, place: &str) -> Result<Node, Problem> {
        let line = self.line();
        let value = self.value()?;
        if value.size != Type::Bool {
            return problem(
                line,
                format!("{place} needs a comparison, not a {}", value.size),
            );
        }
        Ok(value)
    }

    fn value(&mut self) -> Result<Node, Problem> {
        self.deeper()?;
        let line = self.line();
        let test = self.binary(0)?;
        let node = if self.takes("?") {
            let yes = self.value()?;
            self.expect(":")?;
            let no = self.value()?;
            if test.size != Type::Bool || yes.size != no.size {
                return problem(
                    line,
                    "a ? b : c needs a comparison and two values of the same type",
                );
            }
            let size = yes.size;
            Node {
                kind: Kind::Choose(Box::new([test, yes, no])),
                size,
            }
        } else {
            test
        };
        self.depth -= 1;
        Ok(node)
    }

    /// Operators with a lower number bind weaker and come last.
    fn binary(&mut self, level: usize) -> Result<Node, Problem> {
        const LEVELS: [&[&str]; 6] = [
            &["||"],
            &["&&"],
            &["==", "!="],
            &["<=", ">=", "<", ">"],
            &["+", "-"],
            &["*", "/"],
        ];
        let Some(signs) = LEVELS.get(level) else {
            return self.unary();
        };
        let mut left = self.binary(level + 1)?;
        while let Some(&sign) = signs.iter().find(|s| self.word() == &Word::Sign(s)) {
            let line = self.line();
            self.next();
            let right = self.binary(level + 1)?;
            left = combine(sign, left, right, line)?;
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Node, Problem> {
        let line = self.line();
        if self.takes("-") {
            self.deeper()?;
            let of = self.unary()?;
            self.depth -= 1;
            if of.size == Type::Bool {
                return problem(line, "a bool has no minus");
            }
            // A negative constant stays a constant.
            if let Kind::Constant(v) = of.kind {
                return Ok(Node {
                    kind: Kind::Constant(v.map(|x| -x)),
                    size: of.size,
                });
            }
            return Ok(one(One::Negative, of));
        }
        if self.takes("!") {
            self.deeper()?;
            let of = self.unary()?;
            self.depth -= 1;
            if of.size != Type::Bool {
                return problem(line, "! needs a comparison after it");
            }
            return Ok(one(One::Not, of));
        }
        let mut node = self.simple()?;
        while self.takes(".") {
            let line = self.line();
            let letters = self.name("the parts")?;
            node = parts(node, &letters, line)?;
        }
        if self.takes("[") {
            return problem(
                line,
                "write p.x or p.y here, because this small language has no [ ]",
            );
        }
        Ok(node)
    }

    fn simple(&mut self) -> Result<Node, Problem> {
        let line = self.line();
        match self.next() {
            Word::Whole(v) => Ok(Node {
                kind: Kind::Constant([v; 4]),
                size: Type::Int,
            }),
            Word::Real(v) => Ok(Node {
                kind: Kind::Constant([v; 4]),
                size: Type::Float,
            }),
            Word::Sign("(") => {
                let value = self.value()?;
                self.expect(")")?;
                Ok(value)
            }
            Word::Name(name) => {
                if self.takes("(") {
                    let mut arguments = Vec::new();
                    if !self.takes(")") {
                        loop {
                            arguments.push(self.value()?);
                            if !self.takes(",") {
                                break;
                            }
                        }
                        self.expect(")")?;
                    }
                    return self.call(&name, arguments, line);
                }
                if name == "true" || name == "false" {
                    let v = f32::from(u8::from(name == "true"));
                    return Ok(Node {
                        kind: Kind::Constant([v; 4]),
                        size: Type::Bool,
                    });
                }
                match self.known.iter().rev().find(|v| v.name == name) {
                    Some(v) => Ok(Node {
                        kind: Kind::Slot(v.slot),
                        size: v.size,
                    }),
                    None => problem(line, format!("nothing has the name {name}")),
                }
            }
            Word::Sign(sign) => problem(line, format!("a value should stand here, not {sign}")),
            Word::End => problem(self.last_line(), "the text ends in the middle of a value"),
        }
    }

    fn call(&self, name: &str, arguments: Vec<Node>, line: usize) -> Result<Node, Problem> {
        if let Some(size) = Type::named(name) {
            return build(size, arguments, line);
        }
        let types: Vec<Type> = arguments.iter().map(|a| a.size).collect();
        let own = self.functions.iter().position(|f| {
            f.name == name && f.parameters.iter().map(|p| p.1).eq(types.iter().copied())
        });
        if let Some(index) = own {
            let size = self.functions[index].result.1;
            return Ok(Node {
                kind: Kind::Call(index, arguments),
                size,
            });
        }
        if let Some(node) = given_function(name, arguments) {
            return Ok(node);
        }
        let list: Vec<String> = types.iter().map(Type::to_string).collect();
        let hint = if types.contains(&Type::Int) {
            ". Write 1.0 instead of 1"
        } else {
            ""
        };
        problem(
            line,
            format!("there is no function {name}({}){hint}", list.join(", ")),
        )
    }
}

/// The most frequent mistake of all, for everybody who comes from another language.
fn hint(wanted: Type, given: Type) -> &'static str {
    if given == Type::Int && wanted.is_real() {
        ". Write 1.0 instead of 1"
    } else {
        ""
    }
}

fn always_returns(body: &[Statement]) -> bool {
    body.iter().any(|s| match &s.action {
        Action::Return(_) => true,
        Action::If(_, yes, no) => always_returns(yes) && always_returns(no),
        _ => false,
    })
}

fn one(function: One, of: Node) -> Node {
    let size = of.size;
    Node {
        kind: Kind::One(function, Box::new(of)),
        size,
    }
}

fn two(function: Two, a: Node, b: Node, size: Type) -> Node {
    Node {
        kind: Kind::Two(function, Box::new(a), Box::new(b)),
        size,
    }
}

fn whole(function: Whole, a: Node, b: Node, size: Type) -> Node {
    Node {
        kind: Kind::Whole(function, Box::new(a), Box::new(b)),
        size,
    }
}

/// `p.xy` or `color.rgb`. The letters of a place, a color and a texture are three names for the same.
fn parts(of: Node, letters: &str, line: usize) -> Result<Node, Problem> {
    let count = of.size.count();
    let mut out = [0; 4];
    let set = ["xyzw", "rgba", "stpq"]
        .iter()
        .find(|set| letters.chars().all(|c| set.contains(c)));
    let (Some(set), true, 1..=4) = (set, of.size.is_vector(), letters.len()) else {
        return problem(line, format!("a {} has no part .{letters}", of.size));
    };
    for (place, letter) in out.iter_mut().zip(letters.chars()) {
        let index = set.find(letter).unwrap_or(0);
        if index >= count {
            return problem(line, format!("a {} has no part .{letter}", of.size));
        }
        *place = index as u8;
    }
    let size = Type::vector(letters.len());
    // `color.rgb.r` picks from the same variable as `color.r`.
    let (of, out) = match of.kind {
        Kind::Parts(inner, first) => (inner, out.map(|k| first[k as usize])),
        kind => (
            Box::new(Node {
                kind,
                size: of.size,
            }),
            out,
        ),
    };
    Ok(Node {
        kind: Kind::Parts(of, out),
        size,
    })
}

/// `vec3(0.5)`, `vec4(color, 1.0)`, `float(i)` and so on.
fn build(size: Type, arguments: Vec<Node>, line: usize) -> Result<Node, Problem> {
    let given: usize = arguments.iter().map(|a| a.size.count()).sum();
    let wanted = size.count();
    if arguments.is_empty() || size == Type::Void || arguments.iter().any(|a| a.size == Type::Void)
    {
        return problem(line, format!("{size}( ) needs a value"));
    }
    if wanted == 1 {
        // The first part of a vector, as a number of the wanted kind.
        let of = arguments.into_iter().next().map(|a| match a.size.count() {
            1 => a,
            _ => Node {
                kind: Kind::Parts(Box::new(a), [0; 4]),
                size: Type::Float,
            },
        });
        let Some(of) = of else {
            return problem(line, format!("{size}( ) needs a value"));
        };
        let from = of.size;
        let mut node = match size {
            Type::Int if from == Type::Float => one(One::Truncate, of),
            Type::Bool if from != Type::Bool => one(One::Truth, of),
            _ => of,
        };
        node.size = size;
        return Ok(node);
    }
    if arguments.len() == 1 && given == 1 {
        return Ok(Node {
            kind: Kind::Build(arguments),
            size,
        });
    }
    // The last argument may be longer than needed, as in `vec2(color)`.
    let before = given - arguments[arguments.len() - 1].size.count();
    if given < wanted || before >= wanted || (given > wanted && size == Type::Mat2) {
        return problem(
            line,
            format!("a {size} needs {wanted} numbers, and here are {given}"),
        );
    }
    Ok(Node {
        kind: Kind::Build(arguments),
        size,
    })
}

fn combine(sign: &str, a: Node, b: Node, line: usize) -> Result<Node, Problem> {
    let function = match sign {
        "+" => Two::Add,
        "-" => Two::Subtract,
        "*" => Two::Multiply,
        "/" => Two::Divide,
        "&&" | "||" => {
            if a.size != Type::Bool || b.size != Type::Bool {
                return problem(line, format!("{sign} needs a comparison on both sides"));
            }
            return Ok(two(
                if sign == "&&" { Two::And } else { Two::Or },
                a,
                b,
                Type::Bool,
            ));
        }
        _ => {
            let equality = sign == "==" || sign == "!=";
            if a.size != b.size || (!equality && a.size != Type::Float && a.size != Type::Int) {
                let hint = if a.size == Type::Int || b.size == Type::Int {
                    ". Write 1.0 instead of 1"
                } else {
                    ""
                };
                return problem(
                    line,
                    format!("{sign} cannot compare {} with {}{hint}", a.size, b.size),
                );
            }
            return Ok(match sign {
                "==" => whole(Whole::Equal, a, b, Type::Bool),
                "!=" => one(One::Not, whole(Whole::Equal, a, b, Type::Bool)),
                "<" => two(Two::Less, a, b, Type::Bool),
                ">" => two(Two::Less, b, a, Type::Bool),
                "<=" => two(Two::LessOrEqual, a, b, Type::Bool),
                _ => two(Two::LessOrEqual, b, a, Type::Bool),
            });
        }
    };
    arithmetic(function, a, b, line)
}

fn arithmetic(function: Two, a: Node, b: Node, line: usize) -> Result<Node, Problem> {
    use Type::{Bool, Float, Int, Mat2, Vec2, Void};
    let (left, right) = (a.size, b.size);
    let bad = |t: Type| matches!(t, Bool | Void);
    if function == Two::Multiply {
        match (left, right) {
            (Mat2, Vec2) => return Ok(whole(Whole::MatrixVector, a, b, Vec2)),
            (Vec2, Mat2) => return Ok(whole(Whole::VectorMatrix, a, b, Vec2)),
            (Mat2, Mat2) => return Ok(whole(Whole::MatrixMatrix, a, b, Mat2)),
            _ => {}
        }
    }
    let size = match (left, right) {
        _ if bad(left) || bad(right) => None,
        (l, r) if l == r => Some(l),
        (Float, r) if r != Int => Some(r),
        (l, Float) if l != Int => Some(l),
        _ => None,
    };
    let Some(size) = size else {
        let hint = if left == Int || right == Int {
            ". Write 1.0 instead of 1"
        } else {
            ""
        };
        return problem(
            line,
            format!("{left} and {right} do not fit together{hint}"),
        );
    };
    let function = if size == Int && function == Two::Divide {
        Two::DivideWhole
    } else {
        function
    };
    Ok(two(function, a, b, size))
}

/// The functions that every shader can use. `None` if the name or the types do not fit.
fn given_function(name: &str, arguments: Vec<Node>) -> Option<Node> {
    let types: Vec<Type> = arguments.iter().map(|a| a.size).collect();
    if types.iter().any(|t| !t.is_real()) {
        return None;
    }
    let mut each = arguments.into_iter();
    let mut take = || each.next();
    match types[..] {
        [size] => {
            let a = take()?;
            let function = match name {
                "sin" => One::Sin,
                "cos" => One::Cos,
                "tan" => One::Tan,
                "asin" => One::Asin,
                "acos" => One::Acos,
                "atan" => One::Atan,
                "exp" => One::Exp,
                "log" => One::Log,
                "exp2" => One::Exp2,
                "log2" => One::Log2,
                "sqrt" => One::Sqrt,
                "inversesqrt" => One::InverseSqrt,
                "abs" => One::Abs,
                "sign" => One::Sign,
                "floor" => One::Floor,
                "ceil" => One::Ceil,
                "fract" => One::Fract,
                "radians" => One::Radians,
                "degrees" => One::Degrees,
                "length" => return Some(length(a)),
                "normalize" => {
                    return Some(Node {
                        kind: Kind::Normalize(Box::new(a)),
                        size,
                    });
                }
                _ => return None,
            };
            Some(one(function, a))
        }
        [first, second] => {
            let (a, b) = (take()?, take()?);
            let same = first == second;
            let function = match name {
                "min" => Two::Min,
                "max" => Two::Max,
                "mod" => Two::Modulo,
                "pow" if same => Two::Power,
                "atan" if same => Two::Atan2,
                // Here, the first one may be a single number.
                "step" if same || first == Type::Float => {
                    return Some(two(Two::Step, a, b, second));
                }
                "dot" if same => return Some(whole(Whole::Dot, a, b, Type::Float)),
                "distance" if same => return Some(length(two(Two::Subtract, a, b, first))),
                "cross" if same && first == Type::Vec3 => {
                    return Some(whole(Whole::Cross, a, b, first));
                }
                "reflect" if same => return Some(whole(Whole::Reflect, a, b, first)),
                _ => return None,
            };
            (same || second == Type::Float).then(|| two(function, a, b, first))
        }
        [x, y, z] => {
            let [a, b, c] = [take()?, take()?, take()?];
            let float = Type::Float;
            let (function, size) = match name {
                "clamp" if (y, z) == (x, x) || (y, z) == (float, float) => (Three::Clamp, x),
                "mix" if y == x && (z == x || z == float) => (Three::Mix, x),
                "smoothstep" if (x, y) == (z, z) || (x, y) == (float, float) => {
                    (Three::Smoothstep, z)
                }
                _ => return None,
            };
            Some(Node {
                kind: Kind::Three(function, Box::new([a, b, c])),
                size,
            })
        }
        _ => None,
    }
}

fn length(of: Node) -> Node {
    Node {
        kind: Kind::Length(Box::new(of)),
        size: Type::Float,
    }
}
