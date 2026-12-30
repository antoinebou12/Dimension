//! JSON: reading, writing, and types that become JSON.

use parse::json::{from_str, json, FromJson, ToJson, Value};
use std::sync::Arc;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
enum Look {
    #[default]
    Plain,
    VeryShiny,
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(tag = "type", rename_all = "snake_case")]
enum Form {
    Nothing,
    RoundBox {
        size: [f32; 3],
        #[json(rename = "loop", skip_if = Option::is_none)]
        turns: Option<u32>,
        #[json(default = half)]
        round: f32,
    },
    Other(Around),
}

fn half() -> f32 {
    0.5
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
struct Thing {
    name: String,
    look: Look,
    form: Arc<Form>,
    #[json(skip_if = Vec::is_empty)]
    parts: Vec<Thing>,
    pairs: Vec<(u32, String)>,
    #[json(skip)]
    cache: u32,
}

impl Default for Thing {
    fn default() -> Self {
        Self {
            name: "Thing".into(),
            look: Look::VeryShiny,
            form: Arc::new(Form::Nothing),
            parts: Vec::new(),
            pairs: vec![(7, "seven".into())],
            cache: 0,
        }
    }
}

#[derive(Debug, PartialEq, FromJson)]
#[json(strict, default)]
#[derive(Default)]
struct Exact {
    r#type: u8,
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
struct Around {
    id: u32,
    #[json(flatten)]
    thing: Box<Thing>,
}

#[test]
fn types_become_json_and_come_back() {
    let form = Form::RoundBox {
        size: [0.1, 1e-7, 3e9],
        turns: Some(3),
        round: 0.25,
    };
    let thing = Thing {
        form: Arc::new(form),
        parts: vec![Thing::default()],
        ..Thing::default()
    };
    let json = thing.to_json();
    let expected = json!({
        "name": "Thing",
        "look": "very_shiny",
        "form": {"type": "round_box", "size": [0.1, 1e-7, 3e9], "loop": 3, "round": 0.25},
        "parts": [{
            "name": "Thing", "look": "very_shiny", "form": {"type": "nothing"},
            "pairs": [[7, "seven"]],
        }],
        "pairs": [[7, "seven"]],
    });
    assert_eq!(json, expected);
    for text in [json.to_string(), format!("{json:#}")] {
        assert_eq!(from_str::<Value>(&text).unwrap(), json, "{text}");
        assert_eq!(from_str::<Thing>(&text).unwrap(), thing);
    }
    let around: Around = from_str(r#"{"id": 4, "look": "plain"}"#).unwrap();
    assert_eq!((around.id, around.thing.look), (4, Look::Plain));
    let other = Form::Other(around);
    let json = other.to_json();
    assert_eq!((&json["type"], &json["id"]), (&json!("other"), &json!(4)));
    assert_eq!(Form::from_json(json), Ok(other));
}

#[test]
fn an_error_tells_the_place() {
    let error = |text: &str| from_str::<Thing>(text).unwrap_err().to_string();
    assert_eq!(
        error(r#"{"parts": [{}, {"form": {"type": "round_box"}}]}"#),
        "parts.1.form.size: this is missing"
    );
    assert_eq!(
        error(r#"{"look": "dull"}"#),
        "look: \"dull\" is not one of plain, very_shiny"
    );
    assert_eq!(
        error(r#"{"pairs": [[-1, "a"]]}"#),
        "pairs.0.0: expected a whole number from 0 to 4294967295, not -1"
    );
    let strict = from_str::<Exact>(r#"{"type": 3, "typo": 1}"#).unwrap_err();
    assert_eq!(strict.to_string(), "typo: this does not exist");
}

#[test]
fn values_can_be_changed_and_written() {
    let mut value =
        json!({"a": [1, null, {"b~/c": "\u{1}\"\\\n\u{fc}"}], ("k".repeat(2)): f64::NAN});
    *value.pointer_mut("/a/2/b~0~1c").unwrap() = json!([0.1_f32, -2, true]);
    value["new"]["deep"] = 5_u64.into();
    assert_eq!(value["a"][9]["nothing"], Value::Null);
    assert_eq!(value["new"]["deep"].as_u64(), Some(5));
    let text = r#"{"a":[1,null,{"b~/c":[0.1,-2,true]}],"kk":null,"new":{"deep":5}}"#;
    assert_eq!(value.to_string(), text);
    let pretty = "{\n  \"at\": [1, 2.5],\n  \"no\": {},\n  \"tags\": [\n    \"a\"\n  ]\n}";
    let value = json!({"at": [1, 2.5], "no": {}, "tags": ["a"]});
    assert_eq!(format!("{value:#}"), pretty);
}
