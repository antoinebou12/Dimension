//! XML parser tests.

use parse::xml::{XmlElement, XmlNode};

#[test]
fn parse_simple() {
    let data = br#"<root><child>text</child></root>"#;
    let el = parse::xml::parse(data).unwrap();
    assert_eq!(el.name, "root");
    assert_eq!(el.children.len(), 1);
    match &el.children[0] {
        parse::xml::XmlNode::Element(e) => assert_eq!(e.name, "child"),
        _ => panic!("expected element"),
    }
}

fn element(name: &str, attributes: &[(&str, &str)], children: Vec<XmlNode>) -> XmlElement {
    XmlElement {
        name: name.to_string(),
        attributes: attributes
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        children,
    }
}

fn text(s: &str) -> XmlNode {
    XmlNode::Text(s.to_string())
}

#[test]
fn nested_elements_keep_their_contents() {
    let data = br#"<scene><node name="a"><mesh><v>1 2 3</v></mesh></node><light/></scene>"#;
    let v = element("v", &[], vec![text("1 2 3")]);
    let mesh = element("mesh", &[], vec![XmlNode::Element(v)]);
    let node = element("node", &[("name", "a")], vec![XmlNode::Element(mesh)]);
    let light = element("light", &[], vec![]);
    let scene = element(
        "scene",
        &[],
        vec![XmlNode::Element(node), XmlNode::Element(light)],
    );
    assert_eq!(parse::xml::parse(data).unwrap(), scene);
}

#[test]
fn a_root_without_contents_is_read() {
    let data = br#"<?xml version="1.0"?><scene units="m"/>"#;
    let scene = element("scene", &[("units", "m")], vec![]);
    assert_eq!(parse::xml::parse(data).unwrap(), scene);
}

#[test]
fn escaped_characters_are_resolved_and_spaces_kept() {
    let data = b"<a title=\"x &lt; y\">\n  salt &amp; pepper &#65;&#x42; \n</a>";
    let a = element("a", &[("title", "x < y")], vec![text("salt & pepper AB")]);
    assert_eq!(parse::xml::parse(data).unwrap(), a);
}

#[test]
fn text_around_other_content_stays_separate() {
    let data = b"<a> one <b/> two <!-- note --> three <![CDATA[ <4> ]]></a>";
    let children = vec![
        text("one"),
        XmlNode::Element(element("b", &[], vec![])),
        text("two"),
        text("three"),
        text(" <4> "),
    ];
    assert_eq!(
        parse::xml::parse(data).unwrap(),
        element("a", &[], children)
    );
}

#[test]
fn broken_documents_are_errors() {
    for data in [
        "",
        "text",
        "<a>",
        "<a><b></a>",
        "<a>&unknown;</a>",
        "<a>&#xD800;</a>",
    ] {
        assert!(parse::xml::parse(data.as_bytes()).is_err(), "{data}");
    }
}

#[test]
fn markup_around_the_root_is_skipped() {
    let data =
        "\u{feff}<!DOCTYPE a [<!ENTITY b \"]>\"> <!-- ]> -->]>\n<a b='\u{fc} >' >\u{4e16}</a >";
    let a = element("a", &[("b", "\u{fc} >")], vec![text("\u{4e16}")]);
    assert_eq!(parse::xml::parse(data.as_bytes()).unwrap(), a);
}

#[test]
fn wrong_tags_are_errors() {
    let too_deep = "<a>".repeat(100_000);
    for data in [
        "<a b/>",
        "<a b=1/>",
        "<a b='1' b='2'/>",
        "<a>&amp</a>",
        "<a><!-- x</a>",
        "</a>",
        &too_deep,
    ] {
        assert!(parse::xml::parse(data.as_bytes()).is_err());
    }
}
