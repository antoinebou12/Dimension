//! Looking into values, changing them and making them from others.

use super::JsonValue;
use std::collections::BTreeMap;
use std::ops::{Index, IndexMut};

/// Short name of [`JsonValue`].
pub type Value = JsonValue;
/// What an object is made of.
pub type Map = BTreeMap<String, JsonValue>;

/// Up to here, an `f64` has all whole numbers.
const EXACT: f64 = 9_007_199_254_740_992.0;

impl JsonValue {
    /// Whether this is null.
    #[must_use]
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Whether this is true or false.
    #[must_use]
    pub fn is_boolean(&self) -> bool {
        matches!(self, Self::Bool(_))
    }

    /// Whether this is a number.
    #[must_use]
    pub fn is_number(&self) -> bool {
        matches!(self, Self::Number(_))
    }

    /// Whether this is a string.
    #[must_use]
    pub fn is_string(&self) -> bool {
        matches!(self, Self::String(_))
    }

    /// Whether this is an array.
    #[must_use]
    pub fn is_array(&self) -> bool {
        matches!(self, Self::Array(_))
    }

    /// Whether this is an object.
    #[must_use]
    pub fn is_object(&self) -> bool {
        matches!(self, Self::Object(_))
    }

    /// The truth value, if this is one.
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// The number, if this is one.
    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// The number, if this is a whole one that is exact.
    #[must_use]
    pub fn as_i64(&self) -> Option<i64> {
        self.as_f64()
            .filter(|n| n.fract() == 0.0 && n.abs() <= EXACT)
            .map(|n| n as i64)
    }

    /// The number, if this is a whole one from 0 up that is exact.
    #[must_use]
    pub fn as_u64(&self) -> Option<u64> {
        self.as_i64().and_then(|n| u64::try_from(n).ok())
    }

    /// The values of an array, to change them.
    pub fn as_array_mut(&mut self) -> Option<&mut Vec<JsonValue>> {
        match self {
            Self::Array(values) => Some(values),
            _ => None,
        }
    }

    /// The entries, if this is an object.
    #[must_use]
    pub fn as_object(&self) -> Option<&Map> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    /// The entries of an object, to change them.
    pub fn as_object_mut(&mut self) -> Option<&mut Map> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    /// The value of a key, to change it.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut JsonValue> {
        self.as_object_mut()?.get_mut(key)
    }

    /// Leaves null in its place.
    pub fn take(&mut self) -> JsonValue {
        std::mem::take(self)
    }

    /// What is at a path such as `/nodes/0/name` (RFC 6901).
    #[must_use]
    pub fn pointer(&self, path: &str) -> Option<&JsonValue> {
        steps(path)?.try_fold(self, |at, key| match at {
            Self::Object(map) => map.get(&key),
            Self::Array(values) => values.get(key.parse::<usize>().ok()?),
            _ => None,
        })
    }

    /// What is at a path such as `/nodes/0/name`, to change it.
    pub fn pointer_mut(&mut self, path: &str) -> Option<&mut JsonValue> {
        steps(path)?.try_fold(self, |at, key| match at {
            Self::Object(map) => map.get_mut(&key),
            Self::Array(values) => values.get_mut(key.parse::<usize>().ok()?),
            _ => None,
        })
    }
}

fn steps(path: &str) -> Option<impl Iterator<Item = String> + '_> {
    if !path.is_empty() && !path.starts_with('/') {
        return None;
    }
    let parts = path.split('/').skip(1);
    Some(parts.map(|p| p.replace("~1", "/").replace("~0", "~")))
}

/// Null if the key is missing.
impl Index<&str> for JsonValue {
    type Output = JsonValue;

    fn index(&self, key: &str) -> &JsonValue {
        self.get(key).unwrap_or(&JsonValue::Null)
    }
}

impl Index<&String> for JsonValue {
    type Output = JsonValue;

    fn index(&self, key: &String) -> &JsonValue {
        &self[key.as_str()]
    }
}

/// Null beyond the end.
impl Index<usize> for JsonValue {
    type Output = JsonValue;

    fn index(&self, index: usize) -> &JsonValue {
        let value = self.as_array().and_then(|values| values.get(index));
        value.unwrap_or(&JsonValue::Null)
    }
}

/// Adds the key if it is missing. Null becomes an object.
///
/// # Panics
/// If this is something else than an object or null.
impl IndexMut<&str> for JsonValue {
    fn index_mut(&mut self, key: &str) -> &mut JsonValue {
        if self.is_null() {
            *self = Self::Object(Map::new());
        }
        match self {
            Self::Object(map) => map.entry(key.into()).or_default(),
            _ => panic!("only an object has a key {key:?}"),
        }
    }
}

impl IndexMut<&String> for JsonValue {
    fn index_mut(&mut self, key: &String) -> &mut JsonValue {
        &mut self[key.as_str()]
    }
}

/// # Panics
/// If this is not an array, or one that is too short.
impl IndexMut<usize> for JsonValue {
    fn index_mut(&mut self, index: usize) -> &mut JsonValue {
        match self {
            Self::Array(values) => &mut values[index],
            _ => panic!("only an array has an index {index}"),
        }
    }
}

/// With as few digits as an `f32` needs: 0.1 and not 0.10000000149011612.
impl From<f32> for JsonValue {
    fn from(x: f32) -> Self {
        let exact = f64::from(x);
        if x.fract() == 0.0 || !x.is_finite() {
            return exact.into();
        }
        x.to_string().parse().unwrap_or(exact).into()
    }
}

/// JSON has no infinity and nothing that is not a number, so these become null.
impl From<f64> for JsonValue {
    fn from(x: f64) -> Self {
        if x.is_finite() {
            Self::Number(x)
        } else {
            Self::Null
        }
    }
}

impl From<bool> for JsonValue {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

impl From<&str> for JsonValue {
    fn from(text: &str) -> Self {
        Self::String(text.into())
    }
}

impl From<String> for JsonValue {
    fn from(text: String) -> Self {
        Self::String(text)
    }
}

impl From<Map> for JsonValue {
    fn from(map: Map) -> Self {
        Self::Object(map)
    }
}

impl<T: Into<JsonValue>> From<Vec<T>> for JsonValue {
    fn from(values: Vec<T>) -> Self {
        values.into_iter().collect()
    }
}

impl<T: Into<JsonValue>> From<Option<T>> for JsonValue {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

impl<T: Into<JsonValue>> FromIterator<T> for JsonValue {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Self {
        Self::Array(values.into_iter().map(Into::into).collect())
    }
}

impl PartialEq<str> for JsonValue {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == Some(other)
    }
}

impl PartialEq<&str> for JsonValue {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == Some(*other)
    }
}

impl PartialEq<String> for JsonValue {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == Some(other)
    }
}

impl PartialEq<bool> for JsonValue {
    fn eq(&self, other: &bool) -> bool {
        self.as_bool() == Some(*other)
    }
}

macro_rules! compare_with {
    ($($number:ty)*) => { $(
        impl PartialEq<$number> for JsonValue {
            fn eq(&self, other: &$number) -> bool {
                self.is_number() && *self == JsonValue::from(*other)
            }
        }
    )* };
}
macro_rules! from_whole {
    ($($number:ty)*) => { $(
        impl From<$number> for JsonValue {
            fn from(n: $number) -> Self {
                Self::Number(n as f64)
            }
        }
    )* };
}
from_whole!(i8 i16 i32 i64 isize u8 u16 u32 u64 usize);
compare_with!(f32 f64 i8 i16 i32 i64 isize u8 u16 u32 u64 usize);
