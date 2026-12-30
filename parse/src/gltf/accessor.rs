//! Accessors: how glTF finds a list of vectors in the bytes of a buffer.

use super::document::{list, needed, number, Document};
use crate::bytes::{damaged, take};
use crate::error::ParseError;
use crate::json::JsonValue;
use std::cmp::Ordering;

/// The kinds of numbers, with the codes of OpenGL.
#[derive(Clone, Copy)]
enum Number {
    I8,
    U8,
    I16,
    U16,
    U32,
    F32,
}

impl Number {
    fn new(code: usize) -> Result<Self, ParseError> {
        Ok(match code {
            5120 => Self::I8,
            5121 => Self::U8,
            5122 => Self::I16,
            5123 => Self::U16,
            5125 => Self::U32,
            5126 => Self::F32,
            _ => return Err(damaged("gltf: unknown kind of number")),
        })
    }

    fn size(self) -> usize {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::U32 | Self::F32 => 4,
        }
    }

    /// The largest value, which stands for 1 in a normalized accessor.
    fn largest(self) -> f64 {
        match self {
            Self::I8 => 127.0,
            Self::U8 => 255.0,
            Self::I16 => 32767.0,
            Self::U16 => 65535.0,
            Self::U32 => 4_294_967_295.0,
            Self::F32 => 1.0,
        }
    }

    fn read(self, data: &[u8], at: usize) -> Result<f64, ParseError> {
        Ok(match self {
            Self::I8 => i8::from_le_bytes(take(data, at)?).into(),
            Self::U8 => u8::from_le_bytes(take(data, at)?).into(),
            Self::I16 => i16::from_le_bytes(take(data, at)?).into(),
            Self::U16 => u16::from_le_bytes(take(data, at)?).into(),
            Self::U32 => u32::from_le_bytes(take(data, at)?).into(),
            Self::F32 => f32::from_le_bytes(take(data, at)?).into(),
        })
    }
}

/// Bytes with the same number of them from one vector to the next.
struct Rows<'a> {
    data: &'a [u8],
    stride: usize,
}

/// Vectors that replace some of the others.
struct Changes<'a> {
    count: usize,
    kind: Number,
    /// The places of the changed vectors, sorted.
    places: Rows<'a>,
    values: Rows<'a>,
}

impl Changes<'_> {
    /// Finds the row in `values` for a place, by cutting the list in halves.
    fn find(&self, place: usize) -> Option<usize> {
        let (mut low, mut high) = (0, self.count);
        while low < high {
            let middle = (low + high) / 2;
            let at = middle * self.places.stride;
            let found = self.kind.read(self.places.data, at).ok()? as usize;
            match found.cmp(&place) {
                Ordering::Less => low = middle + 1,
                Ordering::Equal => return Some(middle),
                Ordering::Greater => high = middle,
            }
        }
        None
    }
}

/// A list of vectors with `N` numbers each.
pub(super) struct Accessor<'a, const N: usize> {
    pub(super) count: usize,
    kind: Number,
    normalized: bool,
    /// Without it, all vectors are 0.
    rows: Option<Rows<'a>>,
    changes: Option<Changes<'a>>,
}

impl Document<'_> {
    pub(super) fn accessor<const N: usize>(
        &self,
        index: usize,
    ) -> Result<Accessor<'_, N>, ParseError> {
        let accessor = list(&self.json, "accessors").get(index);
        let accessor = accessor.ok_or_else(|| damaged("gltf: unknown accessor"))?;
        let shape = accessor.get("type").and_then(JsonValue::as_str);
        if shape != Some(["SCALAR", "VEC2", "VEC3", "VEC4"][N - 1]) {
            return Err(damaged("gltf: an accessor has the wrong type"));
        }
        let kind = Number::new(needed(accessor, "componentType")?)?;
        let count = needed(accessor, "count")?;
        let size = N * kind.size();
        let rows = match accessor.get("bufferView") {
            Some(_) => Some(self.rows(accessor, count, size)?),
            None => None,
        };
        let changes = match accessor.get("sparse") {
            Some(sparse) => Some(self.changes(sparse, size)?),
            None => None,
        };
        Ok(Accessor {
            count,
            kind,
            normalized: accessor.get("normalized") == Some(&JsonValue::Bool(true)),
            rows,
            changes,
        })
    }

    /// Finds `count` rows of `size` bytes, and tests that all of them are in the buffer.
    fn rows(&self, place: &JsonValue, count: usize, size: usize) -> Result<Rows<'_>, ParseError> {
        let view = list(&self.json, "bufferViews").get(needed(place, "bufferView")?);
        let view = view.ok_or_else(|| damaged("gltf: unknown buffer view"))?;
        let buffer = self.buffers.get(needed(view, "buffer")?);
        let buffer = buffer.ok_or_else(|| damaged("gltf: unknown buffer"))?;
        let part = |data: &'_ [u8], start: usize, length: usize| {
            let end = start.checked_add(length)?;
            (end <= data.len()).then_some(start..end)
        };
        let start = number(view, "byteOffset")?.unwrap_or(0);
        let view_range = part(buffer, start, needed(view, "byteLength")?);
        let data = &buffer[view_range.ok_or(ParseError::Eof)?];

        let stride = number(view, "byteStride")?.unwrap_or(size);
        if stride < size {
            return Err(damaged("gltf: the rows of a buffer view overlap"));
        }
        let start = number(place, "byteOffset")?.unwrap_or(0);
        let length = match count {
            0 => Some(0),
            _ => (count - 1)
                .checked_mul(stride)
                .and_then(|v| v.checked_add(size)),
        };
        let range = length.and_then(|length| part(data, start, length));
        Ok(Rows {
            data: &data[range.ok_or(ParseError::Eof)?],
            stride,
        })
    }

    /// Finds the changes of a sparse accessor. Its vectors have `size` bytes.
    fn changes(&self, sparse: &JsonValue, size: usize) -> Result<Changes<'_>, ParseError> {
        let missing = || damaged("gltf: a sparse accessor has no values");
        let count = needed(sparse, "count")?;
        let indices = sparse.get("indices").ok_or_else(missing)?;
        let kind = Number::new(needed(indices, "componentType")?)?;
        let values = sparse.get("values").ok_or_else(missing)?;
        Ok(Changes {
            count,
            kind,
            places: self.rows(indices, count, kind.size())?,
            values: self.rows(values, count, size)?,
        })
    }
}

impl<const N: usize> Accessor<'_, N> {
    /// The numbers of a vector, exactly as they are in the file.
    fn read(&self, i: usize) -> Option<[f64; N]> {
        if i >= self.count {
            return None;
        }
        let change = self.changes.as_ref();
        let change = change.and_then(|changes| Some((changes.find(i)?, &changes.values)));
        let Some((i, rows)) = change.or(self.rows.as_ref().map(|rows| (i, rows))) else {
            return Some([0.0; N]);
        };
        let mut values = [0.0; N];
        for (k, value) in values.iter_mut().enumerate() {
            let at = i * rows.stride + k * self.kind.size();
            *value = self.kind.read(rows.data, at).ok()?;
        }
        Some(values)
    }

    pub(super) fn vector(&self, i: usize) -> Option<[f32; N]> {
        let values = self.read(i)?;
        // The lowest number of a kind with a sign is a bit further from 0 than the largest one.
        let scale = |value: f64| (value / self.kind.largest()).max(-1.0) as f32;
        Some(if self.normalized {
            values.map(scale)
        } else {
            values.map(|value| value as f32)
        })
    }
}

impl Accessor<'_, 1> {
    pub(super) fn index(&self, i: usize) -> Option<usize> {
        self.read(i).map(|[value]| value as usize)
    }
}
