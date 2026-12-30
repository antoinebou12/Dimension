//! XML parser (hand-rolled, without recursion).
//!
//! Provides a simple DOM-like representation suitable for config and asset parsing.

use crate::error::ParseError;
use std::collections::BTreeMap;

/// Elements inside of each other. Real files have about ten levels.
const MOST_LEVELS: usize = 256;

/// XML element (tag with attributes and children).
#[derive(Clone, Debug, PartialEq)]
pub struct XmlElement {
    /// Local name.
    pub name: String,
    /// Attributes.
    pub attributes: BTreeMap<String, String>,
    /// Child elements and text.
    pub children: Vec<XmlNode>,
}

/// XML node: element or text.
#[derive(Clone, Debug, PartialEq)]
pub enum XmlNode {
    /// Element.
    Element(XmlElement),
    /// Text content.
    Text(String),
}

/// Parses XML from bytes into a root element.
///
/// Returns the first root element. Comments and processing instructions are skipped.
/// Text is trimmed, and left out where only spaces remain. Escaped characters such as `&amp;` are
/// resolved in text and in attributes.
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) on invalid XML, and if elements are more than 256
/// levels deep.
pub fn parse(data: &[u8]) -> Result<XmlElement, ParseError> {
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    let text = std::str::from_utf8(data).map_err(|e| ParseError::Io(e.to_string()))?;
    let mut reader = Reader { text, rest: text };
    // The elements that are still open, from the root inwards.
    let mut stack: Vec<XmlElement> = Vec::new();

    while let Some(at) = reader.rest.find('<') {
        if let Some(parent) = stack.last_mut() {
            let text = resolve(&reader.rest[..at], false).map_err(|e| reader.error(e))?;
            if !text.trim().is_empty() {
                parent.children.push(XmlNode::Text(text.trim().to_string()));
            }
        }
        reader.rest = &reader.rest[at..];

        let closed = if reader.skip("<!--") {
            reader.read_until("-->")?;
            continue;
        } else if reader.skip("<![CDATA[") {
            let text = reader.read_until("]]>")?;
            if let Some(parent) = stack.last_mut() {
                parent.children.push(XmlNode::Text(text.to_string()));
            }
            continue;
        } else if reader.skip("<?") {
            reader.read_until("?>")?;
            continue;
        } else if reader.skip("<!") {
            reader.skip_doctype()?;
            continue;
        } else if reader.skip("</") {
            let name = reader.read_until(">")?.trim_end();
            match stack.pop() {
                Some(element) if element.name == name => element,
                _ => return Err(reader.error(format!("</{name}> has no start"))),
            }
        } else {
            let (element, is_closed) = reader.read_tag()?;
            if !is_closed {
                if stack.len() == MOST_LEVELS {
                    return Err(reader.error("too many levels"));
                }
                stack.push(element);
                continue;
            }
            element
        };
        // An element moves into its parent once it is complete. Without a parent it is the root.
        match stack.last_mut() {
            Some(parent) => parent.children.push(XmlNode::Element(closed)),
            None => return Ok(closed),
        }
    }

    Err(match stack.last() {
        Some(element) => reader.error(format!("<{}> has no end", element.name)),
        None => reader.error("no root element found"),
    })
}

struct Reader<'a> {
    text: &'a str,
    rest: &'a str,
}

impl<'a> Reader<'a> {
    /// An error at the current place.
    fn error(&self, msg: impl Into<String>) -> ParseError {
        let before = &self.text[..self.text.len() - self.rest.len()];
        let line = before.rfind('\n').map_or(0, |at| at + 1);
        ParseError::Syntax {
            filename: None,
            row: before.matches('\n').count() + 1,
            col: before.len() - line + 1,
            msg: msg.into(),
        }
    }

    fn skip(&mut self, start: &str) -> bool {
        let rest = self.rest.strip_prefix(start);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn skip_spaces(&mut self) {
        self.rest = self.rest.trim_start_matches(is_space);
    }

    /// Returns the text before `end` and goes behind it.
    fn read_until(&mut self, end: &str) -> Result<&'a str, ParseError> {
        let parts = self.rest.split_once(end);
        let (text, rest) = parts.ok_or_else(|| self.error(format!("'{end}' is missing")))?;
        self.rest = rest;
        Ok(text)
    }

    /// Skips the rest of `<!DOCTYPE ...>`, with declarations in brackets.
    fn skip_doctype(&mut self) -> Result<(), ParseError> {
        if !matches!(self.rest.get(..7), Some(word) if word.eq_ignore_ascii_case("doctype")) {
            return Err(self.error("unknown tag"));
        }
        let mut in_brackets = false;
        loop {
            let at = self.rest.find(['"', '\'', '[', ']', '<', '>']);
            let at = at.ok_or_else(|| self.error("the document type has no end"))?;
            self.rest = &self.rest[at..];
            if self.skip("<!--") {
                self.read_until("-->")?;
            } else if self.skip("<?") {
                self.read_until("?>")?;
            } else if self.skip("\"") {
                self.read_until("\"")?;
            } else if self.skip("'") {
                self.read_until("'")?;
            } else if self.skip("[") {
                in_brackets = true;
            } else if self.skip("]") {
                in_brackets = false;
            } else if self.skip(">") {
                if !in_brackets {
                    return Ok(());
                }
            } else {
                self.skip("<");
            }
        }
    }

    /// Reads a name, which ends before a space or a sign that has a meaning in a tag.
    fn read_name(&mut self) -> Result<String, ParseError> {
        let is_end = |c| is_space(c) || matches!(c, '<' | '>' | '/' | '=' | '"' | '\'');
        let end = self.rest.find(is_end).unwrap_or(self.rest.len());
        if end == 0 {
            return Err(self.error("a name is missing"));
        }
        let (name, rest) = self.rest.split_at(end);
        self.rest = rest;
        Ok(name.to_string())
    }

    /// Reads a tag. Returns true with it if it ends with `/>` and has no contents.
    fn read_tag(&mut self) -> Result<(XmlElement, bool), ParseError> {
        self.skip("<");
        let mut element = XmlElement {
            name: self.read_name()?,
            attributes: BTreeMap::new(),
            children: Vec::new(),
        };
        loop {
            self.skip_spaces();
            if self.skip("/>") {
                return Ok((element, true));
            }
            if self.skip(">") {
                return Ok((element, false));
            }
            let name = self.read_name()?;
            self.skip_spaces();
            if !self.skip("=") {
                return Err(self.error(format!("attribute {name} has no value")));
            }
            self.skip_spaces();
            let value = if self.skip("\"") {
                self.read_until("\"")?
            } else if self.skip("'") {
                self.read_until("'")?
            } else {
                return Err(self.error(format!("the value of {name} has no quotes")));
            };
            let value = resolve(value, true).map_err(|e| self.error(e))?;
            if element.attributes.insert(name, value).is_some() {
                return Err(self.error("an attribute is there twice"));
            }
        }
    }
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// Resolves references such as `&lt;` or `&#65;`.
///
/// Every kind of line end becomes `\n`, and all spaces in the value of an attribute become ` `.
fn resolve(text: &str, is_attribute: bool) -> Result<String, String> {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['&', '\r', '\n', '\t']) {
        result.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix('&') {
            let (name, after) = after.split_once(';').ok_or("a '&' without ';'")?;
            result.push(find_character(name).ok_or_else(|| {
                let start: String = name.chars().take(20).collect();
                format!("unknown entity &{start};")
            })?);
            rest = after;
            continue;
        }
        let space = if rest.starts_with('\t') { '\t' } else { '\n' };
        result.push(if is_attribute { ' ' } else { space });
        rest = rest.strip_prefix("\r\n").unwrap_or(&rest[1..]);
    }
    result.push_str(rest);
    Ok(result)
}

/// The character for the name or the number between `&` and `;`.
fn find_character(name: &str) -> Option<char> {
    let Some(number) = name.strip_prefix('#') else {
        return Some(match name {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "apos" => '\'',
            "quot" => '"',
            _ => return None,
        });
    };
    let (digits, radix) = match number.strip_prefix('x') {
        Some(digits) => (digits, 16),
        None => (number, 10),
    };
    // A sign would be fine for `from_str_radix`, but not here.
    let is_plain = digits.bytes().all(|b| b.is_ascii_hexdigit());
    let code = u32::from_str_radix(digits, radix).ok();
    code.filter(|&code| is_plain && code != 0)
        .and_then(char::from_u32)
}
