//! PLY parser for text files and for both kinds of binary files.
//!
//! Extracts vertex positions, normals, UVs and faces into Mesh/Vertex.

mod header;
mod numbers;

use crate::bytes::damaged;
use crate::error::ParseError;
use crate::mesh::{Mesh, Vertex};
use header::Element;
use numbers::Numbers;

/// Parses PLY from bytes.
///
/// Extracts vertex element (x, y, z; nx, ny, nz; s, t) and face element (vertex_indices).
/// Triangulates faces (triangle fan from first vertex).
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) on invalid PLY.
pub fn parse(data: &[u8]) -> Result<Mesh, ParseError> {
    let (encoding, elements, start) = header::read(data)?;
    let mut numbers = Numbers::new(&data[start..], encoding);
    let mut points = None;
    let mut corners = None;
    for element in &elements {
        if element.properties.is_empty() && element.count > 0 {
            return Err(damaged("ply: an element has no properties"));
        }
        match element.name.as_str() {
            "vertex" | "Vertex" => points = Some(read_points(element, &mut numbers)?),
            "face" | "Face" => corners = Some(read_corners(element, &mut numbers)?),
            _ => {
                for _ in 0..element.count {
                    read_row(element, &mut numbers, |_, _| {})?;
                }
            }
        }
    }

    let points = points.ok_or_else(|| ParseError::Syntax {
        filename: None,
        row: 0,
        col: 0,
        msg: "PLY has no vertex element".to_string(),
    })?;
    let vertex = |i: usize| {
        let [x, y, z, nx, ny, nz, s, t] = *points.get(i).unwrap_or(&DEFAULTS);
        Vertex::from_arrays([x, y, z], [nx, ny, nz], [s, t])
    };
    Ok(Mesh {
        name: "ply_mesh".to_string(),
        vertices: match corners {
            Some(corners) => corners.into_iter().map(vertex).collect(),
            None => (0..points.len()).map(vertex).collect(),
        },
        material: None,
    })
}

/// Names of the properties of a vertex. The second name counts if the first one is missing.
const COLUMNS: [[&str; 2]; 8] = [
    ["x", ""],
    ["y", ""],
    ["z", ""],
    ["nx", ""],
    ["ny", ""],
    ["nz", ""],
    ["s", "u"],
    ["t", "v"],
];
const DEFAULTS: [f32; 8] = [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];

/// Reads a row and calls `visit` with the number of the property for each value.
fn read_row(
    element: &Element,
    numbers: &mut Numbers<'_>,
    mut visit: impl FnMut(usize, f64),
) -> Result<(), ParseError> {
    numbers.next_row()?;
    for (i, property) in element.properties.iter().enumerate() {
        let count = match property.length {
            Some(kind) => numbers.next(kind)? as usize,
            None => 1,
        };
        for _ in 0..count {
            visit(i, numbers.next(property.kind)?);
        }
    }
    Ok(())
}

fn read_points(element: &Element, numbers: &mut Numbers<'_>) -> Result<Vec<[f32; 8]>, ParseError> {
    let find = |name: &str| {
        let mut properties = element.properties.iter();
        properties.position(|p| p.name == name && p.length.is_none())
    };
    let columns = COLUMNS.map(|[name, other]| find(name).or_else(|| find(other)));
    let mut points = Vec::new();
    for _ in 0..element.count {
        let mut point = DEFAULTS;
        read_row(element, numbers, |i, value| {
            for (slot, column) in point.iter_mut().zip(columns) {
                if column == Some(i) {
                    *slot = value as f32;
                }
            }
        })?;
        points.push(point);
    }
    Ok(points)
}

/// Reads the faces and cuts them into triangles. Returns three vertex numbers for each.
fn read_corners(element: &Element, numbers: &mut Numbers<'_>) -> Result<Vec<usize>, ParseError> {
    let find = |name: &str| {
        let mut properties = element.properties.iter();
        properties.position(|p| p.name == name && p.length.is_some())
    };
    let column = find("vertex_indices").or_else(|| find("vertex_index"));
    let mut corners = Vec::new();
    let mut face = Vec::new();
    for _ in 0..element.count {
        face.clear();
        read_row(element, numbers, |i, value| {
            if column == Some(i) {
                // A negative number is no vertex, and neither is the largest one.
                face.push(if value < 0.0 {
                    usize::MAX
                } else {
                    value as usize
                });
            }
        })?;
        for i in 2..face.len() {
            corners.extend([face[0], face[i - 1], face[i]]);
        }
    }
    Ok(corners)
}
