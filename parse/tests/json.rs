//! JSON parser tests.

#[test]
fn parse_simple() {
    let data = br#"{"a":1,"b":[2,3],"c":"hello"}"#;
    let v = parse::json::parse(data).unwrap();
    match &v {
        parse::json::JsonValue::Object(m) => {
            assert!(m.contains_key("a"));
            assert!(m.contains_key("b"));
            assert!(m.contains_key("c"));
        }
        _ => panic!("expected object"),
    }
}

#[test]
fn text_can_have_all_characters() {
    let data = "\"\u{fc}\\u00fc \u{4e16} \\ud83d\\ude00 \\ud83d!\"";
    let value = parse::json::parse(data.as_bytes()).unwrap();
    assert_eq!(
        value.as_str(),
        Some("\u{fc}\u{fc} \u{4e16} \u{1f600} \u{fffd}!")
    );
}

#[test]
fn deep_nesting_is_an_error_and_no_crash() {
    assert!(parse::json::parse("[".repeat(100_000).as_bytes()).is_err());
    let fine = format!("{}{}", "[".repeat(100), "]".repeat(100));
    assert!(parse::json::parse(fine.as_bytes()).is_ok());
}
