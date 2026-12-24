//! XML parser using quick-xml (streaming, wasm-compatible).
//!
//! Provides a simple DOM-like representation suitable for config and asset parsing.

use crate::error::ParseError;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::collections::BTreeMap;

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
/// Returns [`ParseError`](crate::ParseError) on invalid XML.
pub fn parse(data: &[u8]) -> Result<XmlElement, ParseError> {
    let mut reader = Reader::from_reader(data);
    // The elements that are still open, from the root inwards.
    let mut stack: Vec<XmlElement> = Vec::new();
    // An escaped character splits a text into several events, so the parts are collected here.
    let mut text = String::new();

    loop {
        let event = reader.read_event().map_err(invalid)?;
        match &event {
            Event::Text(e) => {
                text.push_str(&e.xml10_content().map_err(invalid)?);
                continue;
            }
            Event::GeneralRef(e) => {
                push_reference(&mut text, e)?;
                continue;
            }
            _ => {}
        }

        // Every other event ends the text before it.
        if let (Some(parent), false) = (stack.last_mut(), text.trim().is_empty()) {
            parent.children.push(XmlNode::Text(text.trim().to_string()));
        }
        text.clear();

        let closed = match event {
            Event::Start(e) => {
                stack.push(open_element(&e)?);
                continue;
            }
            Event::Empty(e) => Some(open_element(&e)?),
            Event::End(_) => stack.pop(),
            Event::CData(e) => {
                if let Some(parent) = stack.last_mut() {
                    let text = e.decode().map_err(invalid)?.into_owned();
                    parent.children.push(XmlNode::Text(text));
                }
                continue;
            }
            Event::Eof => break,
            _ => continue,
        };
        // An element moves into its parent once it is complete. Without a parent it is the root.
        match (closed, stack.last_mut()) {
            (Some(element), Some(parent)) => parent.children.push(XmlNode::Element(element)),
            (Some(root), None) => return Ok(root),
            (None, _) => {}
        }
    }

    Err(ParseError::Syntax {
        filename: None,
        row: 0,
        col: 0,
        msg: "no root element found".to_string(),
    })
}

fn invalid(e: impl std::fmt::Display) -> ParseError {
    ParseError::Io(e.to_string())
}

/// Reads the name and the attributes of a tag.
fn open_element(tag: &BytesStart<'_>) -> Result<XmlElement, ParseError> {
    let utf8 = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).map_err(invalid);
    let mut attributes = BTreeMap::new();
    for attribute in tag.attributes() {
        let a = attribute.map_err(invalid)?;
        let value = a
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(invalid)?;
        attributes.insert(utf8(a.key.as_ref())?, value.into_owned());
    }
    Ok(XmlElement {
        name: utf8(tag.name().as_ref())?,
        attributes,
        children: Vec::new(),
    })
}

/// Adds the character that a reference such as `&lt;` or `&#65;` stands for.
fn push_reference(text: &mut String, reference: &BytesRef<'_>) -> Result<(), ParseError> {
    if let Some(c) = reference.resolve_char_ref().map_err(invalid)? {
        text.push(c);
        return Ok(());
    }
    let name = reference.decode().map_err(invalid)?;
    let value = resolve_predefined_entity(&name)
        .ok_or_else(|| invalid(format_args!("unknown entity &{name};")))?;
    text.push_str(value);
    Ok(())
}
