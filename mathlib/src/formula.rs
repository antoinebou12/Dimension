//! Formulas read from text: `"cos(x) - x"`.
//!
//! [`Formula::parse`] turns the text into a tree. [`Formula::value`] computes f(x), and
//! [`Formula::slope`] computes f'(x) without a step size: it carries the slope of each part along
//! with its value (**dual numbers**, also called forward-mode automatic differentiation).
//!
//! [`Formula::parse_with`] reads formulas with other names, for example `t` and `y`.
//!
//! Reference: R. E. Wengert, "A Simple Automatic Derivative Evaluation Program", Communications of
//! the ACM 7(8), 1964, <https://doi.org/10.1145/355586.364791>.

use std::fmt;

/// The longest text that [`Formula::parse`] reads, in bytes. It also bounds how deep the tree gets.
pub const MAX_LENGTH: usize = 200;

/// A formula in `x`, or in several variables.
#[derive(Clone, Debug, PartialEq)]
pub struct Formula {
    root: Node,
}

/// Why a text is no formula.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormulaError {
    /// Where the problem starts, as an offset in bytes.
    pub at: usize,
    /// What was found or is missing.
    pub message: String,
}

impl fmt::Display for FormulaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at character {})", self.message, self.at + 1)
    }
}

impl std::error::Error for FormulaError {}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Number(f64),
    /// The variable with this number.
    Variable(usize),
    Negate(Box<Node>),
    Pair(Pair, Box<Node>, Box<Node>),
    Call(Function, Box<Node>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pair {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Function {
    Sin,
    Cos,
    Tan,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Exp,
    Ln,
    Sqrt,
    Abs,
}

const FUNCTIONS: [(&str, Function); 11] = [
    ("sin", Function::Sin),
    ("cos", Function::Cos),
    ("tan", Function::Tan),
    ("atan", Function::Atan),
    ("sinh", Function::Sinh),
    ("cosh", Function::Cosh),
    ("tanh", Function::Tanh),
    ("exp", Function::Exp),
    ("ln", Function::Ln),
    ("sqrt", Function::Sqrt),
    ("abs", Function::Abs),
];

impl Formula {
    /// Reads a formula with `+ - * / ^`, brackets, numbers, `x`, `pi`, `e` and the functions
    /// sin, cos, tan, atan, sinh, cosh, tanh, exp, ln, sqrt and abs. `2x` means `2*x`.
    ///
    /// # Errors
    ///
    /// Returns the place and the reason if the text is no formula or longer than [`MAX_LENGTH`].
    ///
    /// # Examples
    ///
    /// ```
    /// use mathlib::formula::Formula;
    ///
    /// let f = Formula::parse("x^2 - 2")?;
    /// assert_eq!(f.value(3.0), 7.0);
    /// assert_eq!(f.slope(3.0), 6.0);
    /// # Ok::<(), mathlib::formula::FormulaError>(())
    /// ```
    pub fn parse(text: &str) -> Result<Self, FormulaError> {
        Self::parse_with(text, &["x"])
    }

    /// Like [`Formula::parse`], with other variables than `x`. Their values go to
    /// [`Formula::value_at`] in the same order.
    ///
    /// # Errors
    ///
    /// The same as for [`Formula::parse`].
    pub fn parse_with(text: &str, variables: &[&str]) -> Result<Self, FormulaError> {
        if text.len() > MAX_LENGTH {
            let message = format!("a formula has at most {MAX_LENGTH} characters");
            return Err(FormulaError { at: 0, message });
        }
        let mut parser = Parser {
            text,
            variables,
            at: 0,
        };
        let root = parser.sum()?;
        match parser.peek() {
            None => Ok(Self { root }),
            Some(c) => Err(parser.error(format!("did not expect \"{c}\""))),
        }
    }

    /// f(x). Not a number where the formula has no value, for example `ln(x)` at -1.
    #[must_use]
    pub fn value(&self, x: f64) -> f64 {
        self.root.evaluate(&[x]).value
    }

    /// Value of a formula with several variables.
    ///
    /// # Panics
    ///
    /// Panics if there are fewer values than the formula has variables.
    #[must_use]
    pub fn value_at(&self, values: &[f64]) -> f64 {
        self.root.evaluate(values).value
    }

    /// f'(x), exact up to rounding. Only for formulas in one variable.
    #[must_use]
    pub fn slope(&self, x: f64) -> f64 {
        self.root.evaluate(&[x]).slope
    }
}

/// A value together with its slope.
#[derive(Clone, Copy)]
struct Dual {
    value: f64,
    slope: f64,
}

impl Node {
    /// Value, and slope along the first variable.
    fn evaluate(&self, values: &[f64]) -> Dual {
        match self {
            Self::Number(value) => Dual {
                value: *value,
                slope: 0.0,
            },
            Self::Variable(number) => Dual {
                value: values[*number],
                slope: if *number == 0 { 1.0 } else { 0.0 },
            },
            Self::Negate(inner) => {
                let inner = inner.evaluate(values);
                Dual {
                    value: -inner.value,
                    slope: -inner.slope,
                }
            }
            Self::Pair(pair, a, b) => pair.apply(a.evaluate(values), b.evaluate(values)),
            Self::Call(function, inner) => {
                let inner = inner.evaluate(values);
                let (value, outer_slope) = function.apply(inner.value);
                Dual {
                    value,
                    slope: outer_slope * inner.slope,
                }
            }
        }
    }
}

impl Pair {
    fn apply(self, a: Dual, b: Dual) -> Dual {
        let (value, slope) = match self {
            Self::Add => (a.value + b.value, a.slope + b.slope),
            Self::Subtract => (a.value - b.value, a.slope - b.slope),
            Self::Multiply => (a.value * b.value, a.slope * b.value + a.value * b.slope),
            Self::Divide => {
                let value = a.value / b.value;
                (value, (a.slope - value * b.slope) / b.value)
            }
            Self::Power if b.slope == 0.0 => (
                a.value.powf(b.value),
                b.value * a.value.powf(b.value - 1.0) * a.slope,
            ),
            Self::Power => {
                let value = a.value.powf(b.value);
                let growth = b.slope * a.value.ln() + b.value * a.slope / a.value;
                (value, value * growth)
            }
        };
        Dual { value, slope }
    }
}

impl Function {
    /// Value and slope at `u`.
    fn apply(self, u: f64) -> (f64, f64) {
        match self {
            Self::Sin => (u.sin(), u.cos()),
            Self::Cos => (u.cos(), -u.sin()),
            Self::Tan => (u.tan(), 1.0 + u.tan().powi(2)),
            Self::Atan => (u.atan(), 1.0 / (1.0 + u * u)),
            Self::Sinh => (u.sinh(), u.cosh()),
            Self::Cosh => (u.cosh(), u.sinh()),
            Self::Tanh => (u.tanh(), 1.0 - u.tanh().powi(2)),
            Self::Exp => (u.exp(), u.exp()),
            Self::Ln => (u.ln(), 1.0 / u),
            Self::Sqrt => (u.sqrt(), 0.5 / u.sqrt()),
            Self::Abs => (u.abs(), u.signum()),
        }
    }
}

/// Recursive descent: one method for each level of binding, the weakest first.
struct Parser<'a> {
    text: &'a str,
    variables: &'a [&'a str],
    at: usize,
}

impl Parser<'_> {
    /// The next character that is no space.
    fn peek(&mut self) -> Option<char> {
        let rest = &self.text[self.at..];
        let trimmed = rest.trim_start();
        self.at += rest.len() - trimmed.len();
        trimmed.chars().next()
    }

    fn take(&mut self, wanted: char) -> bool {
        let found = self.peek() == Some(wanted);
        if found {
            self.at += wanted.len_utf8();
        }
        found
    }

    fn error(&self, message: impl Into<String>) -> FormulaError {
        FormulaError {
            at: self.at,
            message: message.into(),
        }
    }

    /// product (("+" | "-") product)*
    fn sum(&mut self) -> Result<Node, FormulaError> {
        let mut left = self.product()?;
        loop {
            let pair = if self.take('+') {
                Pair::Add
            } else if self.take('-') {
                Pair::Subtract
            } else {
                return Ok(left);
            };
            left = Node::Pair(pair, Box::new(left), Box::new(self.product()?));
        }
    }

    /// signed (("*" | "/" | nothing) signed)*
    fn product(&mut self) -> Result<Node, FormulaError> {
        let mut left = self.signed()?;
        loop {
            let (pair, right) = if self.take('*') {
                (Pair::Multiply, self.signed()?)
            } else if self.take('/') {
                (Pair::Divide, self.signed()?)
            } else if self.peek().is_some_and(|c| c == '(' || c.is_alphabetic()) {
                (Pair::Multiply, self.power()?)
            } else {
                return Ok(left);
            };
            left = Node::Pair(pair, Box::new(left), Box::new(right));
        }
    }

    /// "-" signed | power
    fn signed(&mut self) -> Result<Node, FormulaError> {
        if self.take('-') {
            return Ok(Node::Negate(Box::new(self.signed()?)));
        }
        self.power()
    }

    /// atom ("^" signed)?, so that `2^3^2` is 2 to the power 9.
    fn power(&mut self) -> Result<Node, FormulaError> {
        let base = self.atom()?;
        if self.take('^') {
            let exponent = self.signed()?;
            return Ok(Node::Pair(Pair::Power, Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    fn atom(&mut self) -> Result<Node, FormulaError> {
        match self.peek() {
            Some('(') => self.brackets(),
            Some(c) if c.is_ascii_digit() || c == '.' => self.number(),
            Some(c) if c.is_alphabetic() => self.name(),
            Some(c) => Err(self.error(format!("expected a number or a name, not \"{c}\""))),
            None => Err(self.error("the formula stops too early")),
        }
    }

    fn brackets(&mut self) -> Result<Node, FormulaError> {
        if !self.take('(') {
            return Err(self.error("expected \"(\""));
        }
        let inner = self.sum()?;
        if !self.take(')') {
            return Err(self.error("a bracket is not closed"));
        }
        Ok(inner)
    }

    fn number(&mut self) -> Result<Node, FormulaError> {
        let rest = &self.text[self.at..];
        let digits = rest
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(rest.len());
        let value = rest[..digits]
            .parse()
            .map_err(|_| self.error(format!("\"{}\" is no number", &rest[..digits])))?;
        self.at += digits;
        Ok(Node::Number(value))
    }

    fn name(&mut self) -> Result<Node, FormulaError> {
        let rest = &self.text[self.at..];
        let length = rest
            .find(|c: char| !c.is_alphabetic())
            .unwrap_or(rest.len());
        let name = &rest[..length];
        if let Some(number) = self.variables.iter().position(|v| *v == name) {
            self.at += length;
            return Ok(Node::Variable(number));
        }
        let node = match name {
            "pi" => Node::Number(std::f64::consts::PI),
            "e" => Node::Number(std::f64::consts::E),
            _ => {
                let Some((_, function)) = FUNCTIONS.iter().find(|(known, _)| *known == name) else {
                    return Err(self.error(format!("do not know \"{name}\"")));
                };
                self.at += length;
                return Ok(Node::Call(*function, Box::new(self.brackets()?)));
            }
        };
        self.at += length;
        Ok(node)
    }
}
