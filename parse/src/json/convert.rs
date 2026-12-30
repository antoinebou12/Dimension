//! Types that can be written as JSON and read again.

use super::{parse_str, JsonValue, Map};
use crate::error::ParseError;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::{self, Display, Formatter};
use std::hash::{BuildHasher, Hash};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// Can be written as JSON. `#[derive(ToJson)]` needs the feature `derive`.
pub trait ToJson {
    /// The value for this.
    fn to_json(&self) -> JsonValue;
}

/// Can be read from JSON. `#[derive(FromJson)]` needs the feature `derive`.
pub trait FromJson: Sized {
    /// Reads a value.
    ///
    /// # Errors
    /// Tells what does not fit, and where it is.
    fn from_json(value: JsonValue) -> Result<Self, JsonError>;

    /// What a field is that is not in the object, if it may be left out.
    #[must_use]
    fn missing() -> Option<Self> {
        None
    }
}

/// What does not fit, and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonError {
    /// Such as `nodes.0.name`. Empty for the value itself.
    pub path: String,
    /// What is wrong there.
    pub message: String,
}

impl JsonError {
    /// An error in the value itself.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            path: String::new(),
            message: message.into(),
        }
    }

    /// The error of a value that something else should be.
    #[must_use]
    pub fn expected(what: &str, value: &JsonValue) -> Self {
        let found = match value {
            JsonValue::Array(_) => "an array".into(),
            JsonValue::Object(_) => "an object".into(),
            simple => simple.to_string(),
        };
        Self::new(format!("expected {what}, not {found}"))
    }

    /// The same error, seen from what the value is a part of.
    #[must_use]
    pub fn at(mut self, key: impl Display) -> Self {
        self.path = match self.path.as_str() {
            "" => key.to_string(),
            path => format!("{key}.{path}"),
        };
        self
    }
}

impl Display for JsonError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if !self.path.is_empty() {
            write!(f, "{}: ", self.path)?;
        }
        f.write_str(&self.message)
    }
}

impl std::error::Error for JsonError {}

impl From<&str> for JsonError {
    fn from(message: &str) -> Self {
        Self::new(message)
    }
}

impl From<String> for JsonError {
    fn from(message: String) -> Self {
        Self::new(message)
    }
}

impl From<ParseError> for JsonError {
    fn from(error: ParseError) -> Self {
        Self::new(match error {
            ParseError::Syntax { row, col, msg, .. } => format!("line {row}, column {col}: {msg}"),
            ParseError::Eof => "the end is missing".into(),
            other => other.to_string(),
        })
    }
}

/// Reads something from text.
///
/// # Errors
/// Returns what is wrong with the text, or what does not fit in it.
///
/// # Examples
///
/// ```
/// let places: Vec<[f32; 2]> = parse::json::from_str("[[0, 1.5], [2, 3]]").unwrap();
/// assert_eq!(places, [[0.0, 1.5], [2.0, 3.0]]);
/// let error = parse::json::from_str::<Vec<u32>>("[1, 2.5]").unwrap_err();
/// assert_eq!(error.to_string(), "1: expected a whole number from 0 to 4294967295, not 2.5");
/// ```
pub fn from_str<T: FromJson>(text: &str) -> Result<T, JsonError> {
    T::from_json(parse_str(text)?)
}

/// Reads something from the bytes of a text.
///
/// # Errors
/// Returns what is wrong with the text, or what does not fit in it.
pub fn from_slice<T: FromJson>(bytes: &[u8]) -> Result<T, JsonError> {
    T::from_json(super::parse(bytes)?)
}

/// Reads a field and takes it out of the object. None if it is missing.
///
/// # Errors
/// Returns what does not fit.
pub fn take<T: FromJson>(map: &mut Map, key: &str) -> Result<Option<T>, JsonError> {
    let value = map.remove(key).map(T::from_json).transpose();
    value.map_err(|e| e.at(key))
}

/// Reads a field that has to be there, unless its type has a value for a missing one.
///
/// # Errors
/// Returns what does not fit.
pub fn need<T: FromJson>(map: &mut Map, key: &str) -> Result<T, JsonError> {
    match take(map, key)? {
        Some(value) => Ok(value),
        None => T::missing().ok_or_else(|| JsonError::new("this is missing").at(key)),
    }
}

/// The entries of an object.
///
/// # Errors
/// Fails if it is something else.
pub fn entries(value: JsonValue) -> Result<Map, JsonError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        other => Err(JsonError::expected("an object", &other)),
    }
}

/// The error for a name that is not one of the known ones.
#[must_use]
pub fn unknown(name: &str, known: &[&str]) -> JsonError {
    JsonError::new(format!("\"{name}\" is not one of {}", known.join(", ")))
}

impl ToJson for JsonValue {
    fn to_json(&self) -> JsonValue {
        self.clone()
    }
}

impl FromJson for JsonValue {
    fn from_json(value: JsonValue) -> Result<Self, JsonError> {
        Ok(value)
    }
}

impl ToJson for str {
    fn to_json(&self) -> JsonValue {
        self.into()
    }
}

impl ToJson for String {
    fn to_json(&self) -> JsonValue {
        self.as_str().into()
    }
}

impl FromJson for String {
    fn from_json(value: JsonValue) -> Result<Self, JsonError> {
        match value {
            JsonValue::String(text) => Ok(text),
            other => Err(JsonError::expected("a text", &other)),
        }
    }
}

impl ToJson for PathBuf {
    fn to_json(&self) -> JsonValue {
        self.to_string_lossy().into_owned().into()
    }
}

impl ToJson for bool {
    fn to_json(&self) -> JsonValue {
        (*self).into()
    }
}

impl FromJson for bool {
    fn from_json(value: JsonValue) -> Result<Self, JsonError> {
        let read = value.as_bool();
        read.ok_or_else(|| JsonError::expected("true or false", &value))
    }
}

macro_rules! numbers {
    ($($number:ty)*) => { $(
        impl ToJson for $number {
            fn to_json(&self) -> JsonValue {
                (*self).into()
            }
        }
        impl FromJson for $number {
            fn from_json(value: JsonValue) -> Result<Self, JsonError> {
                let read = value.as_f64().map(|n| n as Self);
                read.ok_or_else(|| JsonError::expected("a number", &value))
            }
        }
    )* };
}
numbers!(f32 f64);

macro_rules! whole_numbers {
    ($($number:ty)*) => { $(
        impl ToJson for $number {
            fn to_json(&self) -> JsonValue {
                (*self).into()
            }
        }
        impl FromJson for $number {
            fn from_json(value: JsonValue) -> Result<Self, JsonError> {
                let read = value.as_i64().and_then(|n| Self::try_from(n).ok());
                read.ok_or_else(|| {
                    let range = format!("a whole number from {} to {}", Self::MIN, Self::MAX);
                    JsonError::expected(&range, &value)
                })
            }
        }
    )* };
}
whole_numbers!(i8 i16 i32 i64 isize u8 u16 u32 u64 usize);

impl<T: ToJson> ToJson for Option<T> {
    fn to_json(&self) -> JsonValue {
        self.as_ref().map_or(JsonValue::Null, T::to_json)
    }
}

impl<T: FromJson> FromJson for Option<T> {
    fn from_json(value: JsonValue) -> Result<Self, JsonError> {
        match value {
            JsonValue::Null => Ok(None),
            value => T::from_json(value).map(Some),
        }
    }

    fn missing() -> Option<Self> {
        Some(None)
    }
}

impl<T: ToJson> ToJson for [T] {
    fn to_json(&self) -> JsonValue {
        self.iter().map(T::to_json).collect()
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    fn to_json(&self) -> JsonValue {
        self.as_slice().to_json()
    }
}

impl<T: FromJson> FromJson for Vec<T> {
    fn from_json(value: JsonValue) -> Result<Self, JsonError> {
        let JsonValue::Array(values) = value else {
            return Err(JsonError::expected("an array", &value));
        };
        let read = |(k, value)| T::from_json(value).map_err(|e| e.at(k));
        values.into_iter().enumerate().map(read).collect()
    }
}

impl<T: ToJson> ToJson for BTreeSet<T> {
    fn to_json(&self) -> JsonValue {
        self.iter().map(T::to_json).collect()
    }
}

impl<T: ToJson, const N: usize> ToJson for [T; N] {
    fn to_json(&self) -> JsonValue {
        self.as_slice().to_json()
    }
}

impl<T: FromJson, const N: usize> FromJson for [T; N] {
    fn from_json(value: JsonValue) -> Result<Self, JsonError> {
        let values: Vec<T> = Vec::from_json(value)?;
        let count = values.len();
        let error = || JsonError::new(format!("expected {N} values, not {count}"));
        values.try_into().map_err(|_| error())
    }
}

macro_rules! pointers {
    ($($pointer:ident)*) => { $(
        impl<T: ToJson + ?Sized> ToJson for $pointer<T> {
            fn to_json(&self) -> JsonValue {
                (**self).to_json()
            }
        }
        impl<T: FromJson> FromJson for $pointer<T> {
            fn from_json(value: JsonValue) -> Result<Self, JsonError> {
                T::from_json(value).map(Self::new)
            }
        }
    )* };
}
pointers!(Arc Box Rc);

impl<T: ToJson + ?Sized> ToJson for &T {
    fn to_json(&self) -> JsonValue {
        (**self).to_json()
    }
}

macro_rules! tuples {
    ($($count:literal: $($name:ident $k:tt)*;)*) => { $(
        impl<$($name: ToJson),*> ToJson for ($($name,)*) {
            fn to_json(&self) -> JsonValue {
                JsonValue::Array(vec![$(self.$k.to_json()),*])
            }
        }
        impl<$($name: FromJson),*> FromJson for ($($name,)*) {
            fn from_json(value: JsonValue) -> Result<Self, JsonError> {
                let mut values = <[JsonValue; $count]>::from_json(value)?;
                Ok(($($name::from_json(values[$k].take()).map_err(|e| e.at($k))?,)*))
            }
        }
    )* };
}
tuples! {
    2: A 0 B 1;
    3: A 0 B 1 C 2;
    4: A 0 B 1 C 2 D 3;
}

impl<K: ToString, T: ToJson> ToJson for BTreeMap<K, T> {
    fn to_json(&self) -> JsonValue {
        let entries = self.iter().map(|(k, v)| (k.to_string(), v.to_json()));
        JsonValue::Object(entries.collect())
    }
}

impl<T: FromJson> FromJson for BTreeMap<String, T> {
    fn from_json(value: JsonValue) -> Result<Self, JsonError> {
        let read = |(k, v)| match T::from_json(v) {
            Ok(value) => Ok((k, value)),
            Err(e) => Err(e.at(k)),
        };
        entries(value)?.into_iter().map(read).collect()
    }
}

impl<K: ToString + Eq + Hash, T: ToJson, S: BuildHasher> ToJson for HashMap<K, T, S> {
    fn to_json(&self) -> JsonValue {
        let entries = self.iter().map(|(k, v)| (k.to_string(), v.to_json()));
        JsonValue::Object(entries.collect())
    }
}
