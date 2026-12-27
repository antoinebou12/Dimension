//! A small reader for XML, with everything that a description of a robot needs.
//!
//! XML is a tree written as text. `<link name="hand">` opens an element with one attribute,
//! `</link>` closes it, and what stands in between is inside of it. `<box size="1 1 1"/>` opens and
//! closes at once. The reader walks through the text once and keeps a list of the elements that
//! are still open. A closing tag must fit the last one of them. The time grows with the length of
//! the text.
//!
//! The text can come from anywhere, so every mistake is a [`Problem`] with its line, and never a
//! panic. Left out: words between the tags, which URDF does not use, and document types.
//!
//! Source: "Extensible Markup Language (XML) 1.0", W3C, fifth edition, 2008.

use std::fmt;

/// Something that is wrong with a text, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// Line in the text, where the first one is 1.
    pub line: usize,
    /// What is wrong, as a sentence.
    pub text: String,
}

impl Problem {
    pub(super) fn new(line: usize, text: impl Into<String>) -> Self {
        let text = text.into();
        Self { line, text }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.text)
    }
}

impl std::error::Error for Problem {}

/// One element of the tree, such as `<link name="hand">…</link>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// What stands after `<`.
    pub name: String,
    /// Line of the opening tag.
    pub line: usize,
    /// Names and values, in the order of the text.
    pub attributes: Vec<(String, String)>,
    /// The elements inside of this one.
    pub children: Vec<Element>,
}

impl Element {
    /// The value of an attribute.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        let mut all = self.attributes.iter();
        all.find(|(n, _)| n == name)
            .map(|(_, value)| value.as_str())
    }

    /// All children with this name.
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// The first child with this name.
    #[must_use]
    pub fn first(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|c| c.name == name)
    }
}

/// More elements inside of each other are a mistake or an attack, not a robot.
const DEEPEST: usize = 100;

/// Reads a text and returns its outermost element.
///
/// # Errors
///
/// The first [`Problem`] in the text.
///
/// # Examples
///
/// ```
/// use algorithms::robots::xml;
///
/// let robot = xml::parse("<robot name='r'>\n  <link name='hand'/> <!-- one part -->\n</robot>")?;
/// let link = robot.first("link").expect("there is one");
/// assert_eq!((link.attribute("name"), link.line), (Some("hand"), 2));
///
/// let mistake = xml::parse("<robot>\n<link>\n</robot>").unwrap_err();
/// assert_eq!(mistake.line, 2);
/// # Ok::<(), xml::Problem>(())
/// ```
pub fn parse(text: &str) -> Result<Element, Problem> {
    let mut reader = Reader {
        rest: text.trim_start_matches('\u{feff}'),
        line: 1,
    };
    let mut open: Vec<Element> = Vec::new();
    let mut root = None;
    loop {
        reader.skip_spaces();
        let line = reader.line;
        let words = reader.until("<");
        if open.is_empty() && !words.unwrap_or(reader.rest).trim().is_empty() {
            return Err(Problem::new(line, "text has to be inside of an element"));
        }
        if words.is_none() {
            break;
        }
        let line = reader.line;
        let mut finished = None;
        if reader.eat("?") {
            let end = reader.until("?>");
            end.ok_or_else(|| Problem::new(line, "<? is never closed with ?>"))?;
        } else if reader.eat("!--") {
            let end = reader.until("-->");
            end.ok_or_else(|| Problem::new(line, "this comment is never closed with -->"))?;
        } else if reader.eat("!") {
            return Err(Problem::new(
                line,
                "after <! this reader only knows comments",
            ));
        } else if reader.eat("/") {
            let name = reader.name()?;
            reader.skip_spaces();
            reader.expect(">", &format!("</{name}"))?;
            let Some(element) = open.pop() else {
                return Err(Problem::new(line, format!("</{name}> closes nothing")));
            };
            if element.name != name {
                let text = format!(
                    "<{}> is still open at </{name}> in line {line}",
                    element.name
                );
                return Err(Problem::new(element.line, text));
            }
            finished = Some(element);
        } else {
            let (element, closed) = reader.opening_tag()?;
            if closed {
                finished = Some(element);
            } else {
                open.push(element);
            }
            if open.len() > DEEPEST {
                return Err(Problem::new(line, "too many elements inside of each other"));
            }
        }
        if let Some(element) = finished {
            if let Some(outer) = open.last_mut() {
                outer.children.push(element);
            } else if root.is_some() {
                let text = format!("<{}> is outside of the first element", element.name);
                return Err(Problem::new(element.line, text));
            } else {
                root = Some(element);
            }
        }
    }
    if let Some(element) = open.pop() {
        let text = format!("<{}> is never closed", element.name);
        return Err(Problem::new(element.line, text));
    }
    root.ok_or_else(|| Problem::new(1, "there is no element"))
}

/// The part of the text that is still to be read.
struct Reader<'a> {
    rest: &'a str,
    line: usize,
}

impl<'a> Reader<'a> {
    /// Takes the next `count` bytes and counts their lines.
    fn take(&mut self, count: usize) -> &'a str {
        let (taken, rest) = self.rest.split_at(count);
        self.rest = rest;
        self.line += taken.bytes().filter(|&b| b == b'\n').count();
        taken
    }

    /// Takes everything before `end`, and drops `end` itself. Takes nothing if there is no `end`.
    fn until(&mut self, end: &str) -> Option<&'a str> {
        let count = self.rest.find(end)?;
        let taken = self.take(count);
        self.take(end.len());
        Some(taken)
    }

    /// Drops `what` if the text goes on with it.
    fn eat(&mut self, what: &str) -> bool {
        let found = self.rest.starts_with(what);
        if found {
            self.take(what.len());
        }
        found
    }

    fn expect(&mut self, what: &str, after: &str) -> Result<(), Problem> {
        if self.eat(what) {
            return Ok(());
        }
        Err(Problem::new(
            self.line,
            format!("{after} needs a {what} next"),
        ))
    }

    fn skip_spaces(&mut self) {
        self.take(self.rest.len() - self.rest.trim_start().len());
    }

    fn name(&mut self) -> Result<&'a str, Problem> {
        let part_of_name = |c: char| c.is_alphanumeric() || "_-.:".contains(c);
        let end = self.rest.find(|c| !part_of_name(c));
        match end.unwrap_or(self.rest.len()) {
            0 => Err(Problem::new(self.line, "a name is missing here")),
            count => Ok(self.take(count)),
        }
    }

    /// Reads a tag after its `<`. The second value says whether it ends with `/>`.
    fn opening_tag(&mut self) -> Result<(Element, bool), Problem> {
        let line = self.line;
        let name = self.name()?;
        let mut attributes: Vec<(String, String)> = Vec::new();
        loop {
            self.skip_spaces();
            let closed = self.eat("/>");
            if closed || self.eat(">") {
                let element = Element {
                    name: name.to_owned(),
                    line,
                    attributes,
                    children: Vec::new(),
                };
                return Ok((element, closed));
            }
            if self.rest.is_empty() || self.rest.starts_with(['<', '/']) {
                return Err(Problem::new(line, format!("<{name} has no closing >")));
            }
            let line = self.line;
            let key = self.name()?;
            self.skip_spaces();
            self.expect("=", key)?;
            self.skip_spaces();
            let quote = if self.eat("'") { "'" } else { "\"" };
            if quote == "\"" {
                self.expect(quote, &format!("{key}="))?;
            }
            // A bracket in a value nearly always means that the closing quote is missing.
            let value = self.until(quote).filter(|value| !value.contains('<'));
            let Some(value) = value else {
                let text = format!("the value of {key} has no closing quote");
                return Err(Problem::new(line, text));
            };
            if attributes.iter().any(|(other, _)| other == key) {
                return Err(Problem::new(line, format!("{key} is there twice")));
            }
            attributes.push((key.to_owned(), plain(value, line)?));
        }
    }
}

/// Replaces codes such as `&lt;` and `&#65;` by what they stand for.
fn plain(value: &str, line: usize) -> Result<String, Problem> {
    let mut pieces = value.split('&');
    let mut out = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        let found = piece.split_once(';').and_then(|(code, after)| {
            let letter = match code {
                "lt" => '<',
                "gt" => '>',
                "amp" => '&',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let number = code.strip_prefix('#')?;
                    let number = match number.strip_prefix('x') {
                        Some(hex) => u32::from_str_radix(hex, 16),
                        None => number.parse(),
                    };
                    char::from_u32(number.ok()?)?
                }
            };
            Some((letter, after))
        });
        let (letter, after) =
            found.ok_or_else(|| Problem::new(line, "a plain & has to be written as &amp;"))?;
        out.push(letter);
        out.push_str(after);
    }
    Ok(out)
}
