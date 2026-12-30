//! glTF / GLB parser.
//!
//! Extracts meshes with POSITION, NORMAL, TEXCOORD_0, indices.
//! TRIANGLES mode only; non-indexed meshes get sequential indices.

mod accessor;
mod base64;
pub(crate) mod document;

use crate::bytes::damaged;
use crate::error::ParseError;
use crate::json::JsonValue;
use crate::mesh::{Mesh, Vertex};
use document::{list, number, Document};
use std::collections::HashMap;

/// glTF parse result: meshes keyed by name.
pub type GltfData = HashMap<String, Mesh>;

/// The code for triangles without shared corners.
const TRIANGLES: usize = 4;

/// Parses glTF or GLB from bytes.
///
/// TRIANGLES primitives only. Non-indexed meshes generate sequential indices.
/// Missing normals default to (0,1,0). Missing UVs default to (0,0).
///
/// Buffers must be inside of the file, as the binary part of a GLB or as base64. Images are not
/// read, and it does not matter where they are.
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) on invalid glTF, and if a mesh is packed with Draco or
/// meshopt.
pub fn parse(data: &[u8]) -> Result<GltfData, ParseError> {
    Document::read(data)?.meshes()
}

impl Document<'_> {
    pub(crate) fn meshes(&self) -> Result<GltfData, ParseError> {
        let mut result = GltfData::new();
        // Meshes may share their numbers, but not so often that a small file fills the memory.
        let mut left = self.file_size.saturating_mul(4);
        for mesh in list(&self.json, "meshes") {
            let mut vertices = Vec::new();
            for primitive in list(mesh, "primitives") {
                self.read_primitive(primitive, &mut vertices, &mut left)?;
            }
            if vertices.is_empty() {
                continue;
            }
            let name = match mesh.get("name").and_then(JsonValue::as_str) {
                None | Some("") => format!("mesh_{}", result.len()),
                Some(name) => name.to_string(),
            };
            result.insert(
                name.clone(),
                Mesh {
                    name,
                    vertices,
                    material: None,
                },
            );
        }
        Ok(result)
    }

    /// Adds three vertices for each triangle, at most `left` in total.
    fn read_primitive(
        &self,
        primitive: &JsonValue,
        vertices: &mut Vec<Vertex>,
        left: &mut usize,
    ) -> Result<(), ParseError> {
        let attribute = |name| match primitive.get("attributes") {
            Some(attributes) => number(attributes, name),
            None => Ok(None),
        };
        if number(primitive, "mode")?.unwrap_or(TRIANGLES) != TRIANGLES {
            return Ok(());
        }
        let Some(positions) = attribute("POSITION")? else {
            return Ok(());
        };
        let positions = self.accessor::<3>(positions)?;
        let normals = attribute("NORMAL")?.map(|i| self.accessor::<3>(i));
        let normals = normals.transpose()?;
        let uvs = attribute("TEXCOORD_0")?.map(|i| self.accessor::<2>(i));
        let uvs = uvs.transpose()?;
        let indices = number(primitive, "indices")?.map(|i| self.accessor::<1>(i));
        let indices = indices.transpose()?;

        let count = indices.as_ref().map_or(positions.count, |list| list.count);
        let count = count / 3 * 3;
        let rest = left.checked_sub(count);
        *left = rest.ok_or_else(|| damaged("gltf: too many vertices for the size of the file"))?;
        for i in 0..count {
            let i = match &indices {
                Some(list) => list.index(i).unwrap_or(usize::MAX),
                None => i,
            };
            let normal = normals.as_ref().and_then(|list| list.vector(i));
            let uv = uvs.as_ref().and_then(|list| list.vector(i));
            vertices.push(Vertex::from_arrays(
                positions.vector(i).unwrap_or([0.0; 3]),
                normal.unwrap_or([0.0, 1.0, 0.0]),
                uv.unwrap_or([0.0; 2]),
            ));
        }
        Ok(())
    }
}
