//! What a tool takes. One table gives both the JSON Schema for the client and the check of the
//! values, so they always say the same.

use parse::json::{Map, Value, json};

/// The values that a parameter accepts. Numbers come with their smallest and largest value.
#[derive(Clone, Copy)]
pub(super) enum Kind {
    Number(f64, f64),
    Whole(u64, u64),
    Flag,
    /// With the most bytes.
    Text(usize),
    /// One of the words that this function lists.
    Choice(fn() -> Vec<&'static str>),
    /// A list of this many numbers.
    Numbers(usize, f64, f64),
    /// 1 to so many points [x, y, z], each number up to so far from 0.
    Points(usize, f64),
    /// 1 to so many ids.
    Ids(usize),
    /// Any JSON. The studio checks it.
    Any,
    /// An object with any names. The studio checks them.
    Values,
    /// 1 to so many objects. Each names its form in `type`.
    Forms(usize, &'static [Form]),
}
use Kind::*;

/// The id of an object.
pub(super) const ID: Kind = Whole(1, u32::MAX as u64);

pub(super) struct Param {
    pub(super) name: &'static str,
    kind: Kind,
    about: &'static str,
    required: bool,
}

/// Several tables one after the other, so that tools can share some.
pub(super) type Params = &'static [&'static [Param]];

/// An object with a `type` and parameters of its own.
pub(super) struct Form {
    pub(super) name: &'static str,
    pub(super) about: &'static str,
    pub(super) takes: Params,
}

pub(super) const fn may(name: &'static str, kind: Kind, about: &'static str) -> Param {
    Param {
        name,
        kind,
        about,
        required: false,
    }
}

pub(super) const fn must(name: &'static str, kind: Kind, about: &'static str) -> Param {
    Param {
        required: true,
        ..may(name, kind, about)
    }
}

fn is_number(value: &Value, min: f64, max: f64) -> bool {
    // Also false for a number that is not finite.
    value.as_f64().is_some_and(|v| v >= min && v <= max)
}

fn is_whole(value: &Value, min: u64, max: u64) -> bool {
    value.as_u64().is_some_and(|v| (min..=max).contains(&v))
}

/// Whether this is a list from `min` to `max` items that all fit.
fn is_list(value: &Value, [min, max]: [usize; 2], fits: impl Fn(&Value) -> bool) -> bool {
    let list = value.as_array().filter(|a| (min..=max).contains(&a.len()));
    list.is_some_and(|a| a.iter().all(fits))
}

impl Param {
    fn schema(&self) -> Value {
        let list = |item: Value, [min, max]: [usize; 2]| json!({"type": "array", "items": item, "minItems": min, "maxItems": max});
        let mut schema = match self.kind {
            Number(min, max) => json!({"type": "number", "minimum": min, "maximum": max}),
            Whole(min, max) => json!({"type": "integer", "minimum": min, "maximum": max}),
            Flag => json!({"type": "boolean"}),
            Text(most) => json!({"type": "string", "maxLength": most}),
            Choice(words) => json!({"type": "string", "enum": words()}),
            Numbers(count, min, max) => list(
                json!({"type": "number", "minimum": min, "maximum": max}),
                [count; 2],
            ),
            Points(most, far) => {
                let number = json!({"type": "number", "minimum": -far, "maximum": far});
                list(list(number, [3; 2]), [1, most])
            }
            Ids(most) => list(json!({"type": "integer", "minimum": 1}), [1, most]),
            Any => json!({}),
            Values => json!({"type": "object"}),
            Forms(most, forms) => {
                let forms: Vec<_> = forms.iter().map(Form::schema).collect();
                list(json!({"anyOf": forms}), [1, most])
            }
        };
        schema["description"] = self.about.into();
        schema
    }

    fn check(&self, value: &Value) -> Result<(), String> {
        let (good, wanted) = match self.kind {
            Number(min, max) => (
                is_number(value, min, max),
                format!("a number from {min} to {max}"),
            ),
            Whole(min, max) => (
                is_whole(value, min, max),
                format!("a whole number from {min} to {max}"),
            ),
            Flag => (value.is_boolean(), "true or false".into()),
            Text(most) => (
                value.as_str().is_some_and(|text| text.len() <= most),
                format!("a text with at most {most} bytes"),
            ),
            Choice(words) => {
                let words = words();
                let known = value.as_str().is_some_and(|word| words.contains(&word));
                (known, format!("one of: {}", words.join(", ")))
            }
            Numbers(count, min, max) => (
                is_list(value, [count; 2], |v| is_number(v, min, max)),
                format!("a list of {count} numbers from {min} to {max}"),
            ),
            Points(most, far) => (
                is_list(value, [1, most], |p| {
                    is_list(p, [3; 2], |v| is_number(v, -far, far))
                }),
                format!(
                    "a list of 1 to {most} points [x, y, z] from {} to {far}",
                    -far
                ),
            ),
            Ids(most) => (
                is_list(value, [1, most], |v| is_whole(v, 1, u32::MAX.into())),
                format!("a list of 1 to {most} ids"),
            ),
            Any => (true, String::new()),
            Values => (value.is_object(), "an object".into()),
            Forms(most, forms) => {
                let items = value.as_array().filter(|a| (1..=most).contains(&a.len()));
                for (i, item) in items.into_iter().flatten().enumerate() {
                    let place = |problem| format!("{}[{i}]: {problem}", self.name);
                    check_form(forms, item).map_err(place)?;
                }
                (items.is_some(), format!("a list of 1 to {most} objects"))
            }
        };
        if good {
            return Ok(());
        }
        let given: String = value.to_string().chars().take(60).collect();
        Err(format!("'{}' has to be {wanted}, not {given}", self.name))
    }
}

impl Form {
    fn schema(&self) -> Value {
        let mut schema = object_schema(self.takes);
        schema["description"] = self.about.into();
        schema["properties"]["type"] = json!({"type": "string", "const": self.name});
        if let Some(required) = schema["required"].as_array_mut() {
            required.insert(0, "type".into());
        }
        schema
    }
}

fn check_form(forms: &[Form], item: &Value) -> Result<(), String> {
    let mut given = item.as_object().ok_or("this has to be an object")?.clone();
    let word = given.remove("type").unwrap_or_default();
    let form = forms.iter().find(|form| word == form.name).ok_or_else(|| {
        let known: Vec<_> = forms.iter().map(|form| form.name).collect();
        format!("'type' has to be one of: {}, not {word}", known.join(", "))
    })?;
    check_object(form.takes, &given).map_err(|problem| format!("{}: {problem}", form.name))
}

pub(super) fn object_schema(params: Params) -> Value {
    let all = || params.iter().copied().flatten();
    let properties: Map = all().map(|p| (p.name.into(), p.schema())).collect();
    let required: Vec<_> = all().filter(|p| p.required).map(|p| p.name).collect();
    json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
}

/// # Errors
///
/// A sentence that says which argument is wrong and what it has to be.
pub(super) fn check_object(params: Params, given: &Map) -> Result<(), String> {
    let all = || params.iter().copied().flatten();
    for (name, value) in given {
        let param = all().find(|p| p.name == name).ok_or_else(|| {
            let known: Vec<_> = all().map(|p| p.name).collect();
            format!("unknown argument '{name}'; known are: {}", known.join(", "))
        })?;
        param.check(value)?;
    }
    match all().find(|p| p.required && !given.contains_key(p.name)) {
        Some(missing) => Err(format!("'{}' is missing: {}", missing.name, missing.about)),
        None => Ok(()),
    }
}

/// Arguments that passed [`check_object`].
pub(super) struct Args<'a>(pub(super) &'a Map);

impl<'a> Args<'a> {
    pub(super) fn text(&self, name: &str) -> Option<&'a str> {
        self.0.get(name)?.as_str()
    }

    pub(super) fn whole(&self, name: &str) -> Option<u64> {
        self.0.get(name)?.as_u64()
    }

    pub(super) fn flag(&self, name: &str) -> bool {
        self.0.get(name) == Some(&Value::Bool(true))
    }

    /// The arguments with these names.
    pub(super) fn only(&self, names: &[&str]) -> Map {
        let all = self.0.iter();
        let all = all.filter(|(name, _)| names.contains(&name.as_str()));
        all.map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }

    /// The part of a long list that `first` and `count` ask for.
    pub(super) fn page<'b, T>(&self, list: &'b [T]) -> &'b [T] {
        let first = self.whole("first").unwrap_or(0) as usize;
        let count = self.whole("count").unwrap_or(100) as usize;
        let rest = list.get(first..).unwrap_or(&[]);
        &rest[..count.min(rest.len())]
    }
}
