//! VRM parser (GLB with VRM 0.x / VRMC_vrm 1.0 extensions).
//!
//! Parses `.vrm` or GLB bytes, extracts meshes (same as glTF), and reads
//! `extensions.VRM` (0.x) and `extensions.VRMC_vrm` (1.0) for humanoid bone
//! mapping, meta, and optional blend shapes / first-person / secondary animation.

use crate::error::ParseError;
use crate::gltf::GltfData;
use crate::mesh::{Mesh, Vertex};
use gltf::mesh::util::ReadIndices;
use mathlib::{Point3, Vector3f};
use std::collections::HashMap;

/// Humanoid bone name to glTF node index.
pub type HumanoidBones = HashMap<String, u32>;

/// Top-level VRM parse result.
#[derive(Clone, Debug, Default)]
pub struct VrmData {
    /// Meshes (same as glTF extraction).
    pub meshes: GltfData,
    /// Humanoid bone name → node index (merged from VRM 0.x and VRMC_vrm 1.0; 1.0 overwrites).
    pub humanoid: HumanoidBones,
    /// Model meta (title, author, license, etc.) if present.
    pub meta: Option<VrmMeta>,
    /// VRM 0.x exporter version (e.g. "UniVRM-0.42").
    pub vrm_version: Option<String>,
    /// VRMC_vrm 1.0 spec version (e.g. "1.0").
    pub spec_version: Option<String>,
    /// Raw blendShapeMaster extension payload (VRM 0.x / VRMC_vrm 1.0).
    pub blend_shape_master: Option<serde_json::Value>,
    /// Raw firstPerson extension payload.
    pub first_person: Option<serde_json::Value>,
    /// Raw secondaryAnimation (spring bone) extension payload.
    pub secondary_animation: Option<serde_json::Value>,
    /// Raw materialProperties extension payload.
    pub material_properties: Option<serde_json::Value>,
}

/// VRM model meta (VRM 0.x / VRMC_vrm 1.0).
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VrmMeta {
    /// Title of VRM model.
    pub title: Option<String>,
    /// Version of VRM model.
    pub version: Option<String>,
    /// Author of VRM model.
    pub author: Option<String>,
    /// Contact information of the author.
    pub contact_information: Option<String>,
    /// Reference / related works (URL).
    pub reference: Option<String>,
    /// Thumbnail texture index.
    pub texture: Option<u32>,
    /// Who can perform with this avatar.
    pub allowed_user_name: Option<String>,
    /// Permission for violent acts.
    #[serde(rename = "violentUssageName")]
    pub violent_usage_name: Option<String>,
    /// Permission for sexual acts.
    #[serde(rename = "sexualUssageName")]
    pub sexual_usage_name: Option<String>,
    /// Commercial use permission.
    #[serde(rename = "commercialUssageName")]
    pub commercial_usage_name: Option<String>,
    /// URL for other permission terms.
    pub other_permission_url: Option<String>,
    /// License type.
    pub license_name: Option<String>,
    /// URL for other license.
    pub other_license_url: Option<String>,
}

/// VRM 0.x extension root (for deserializing humanoid array).
#[derive(Debug, serde::Deserialize)]
struct Vrm0Extension {
    #[serde(rename = "exporterVersion")]
    exporter_version: Option<String>,
    humanoid: Option<Vec<Vrm0HumanBone>>,
    meta: Option<VrmMeta>,
    #[serde(rename = "blendShapeMaster")]
    blend_shape_master: Option<serde_json::Value>,
    #[serde(rename = "firstPerson")]
    first_person: Option<serde_json::Value>,
    #[serde(rename = "secondaryAnimation")]
    secondary_animation: Option<serde_json::Value>,
    #[serde(rename = "materialProperties")]
    material_properties: Option<serde_json::Value>,
}

/// VRM 0.x humanoid bone entry.
#[derive(Debug, serde::Deserialize)]
struct Vrm0HumanBone {
    bone: String,
    node: u32,
}

/// VRMC_vrm 1.0 extension root.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct VrmcExtension {
    spec_version: Option<String>,
    humanoid: Option<VrmcHumanoid>,
    meta: Option<VrmMeta>,
    #[serde(rename = "blendShapeMaster")]
    blend_shape_master: Option<serde_json::Value>,
    #[serde(rename = "firstPerson")]
    first_person: Option<serde_json::Value>,
    #[serde(rename = "secondaryAnimation")]
    secondary_animation: Option<serde_json::Value>,
    #[serde(rename = "materialProperties")]
    material_properties: Option<serde_json::Value>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct VrmcHumanoid {
    human_bones: Option<HashMap<String, VrmcHumanBoneEntry>>,
}

#[derive(Debug, serde::Deserialize)]
struct VrmcHumanBoneEntry {
    node: u32,
}

/// Parses VRM or GLB from bytes.
///
/// Extracts meshes (TRIANGLES only, same as [`crate::gltf::parse`]) and VRM/VRMC_vrm
/// extensions. Humanoid map merges both extensions with VRMC_vrm 1.0 overwriting
/// VRM 0.x for the same bone name.
///
/// # Errors
///
/// Returns [`ParseError`](crate::ParseError) on invalid glTF/GLB.
pub fn parse(data: &[u8]) -> Result<VrmData, ParseError> {
    let (document, buffers, _images) =
        gltf::import_slice(data).map_err(|e| ParseError::Io(e.to_string()))?;

    let meshes = extract_meshes(&document, &buffers);
    let mut humanoid = HumanoidBones::new();
    let mut meta: Option<VrmMeta> = None;
    let mut vrm_version: Option<String> = None;
    let mut spec_version: Option<String> = None;
    let mut blend_shape_master: Option<serde_json::Value> = None;
    let mut first_person: Option<serde_json::Value> = None;
    let mut secondary_animation: Option<serde_json::Value> = None;
    let mut material_properties: Option<serde_json::Value> = None;

    if let Some(value) = document.extension_value("VRM") {
        if let Ok(ext) = serde_json::from_value::<Vrm0Extension>(value.clone()) {
            vrm_version = ext.exporter_version;
            if let Some(arr) = ext.humanoid {
                for entry in arr {
                    humanoid.insert(entry.bone, entry.node);
                }
            }
            if meta.is_none() {
                meta = ext.meta;
            }
            blend_shape_master = ext.blend_shape_master;
            first_person = ext.first_person;
            secondary_animation = ext.secondary_animation;
            material_properties = ext.material_properties;
        }
    }

    if let Some(value) = document.extension_value("VRMC_vrm") {
        if let Ok(ext) = serde_json::from_value::<VrmcExtension>(value.clone()) {
            spec_version = ext.spec_version;
            if let Some(h) = ext.humanoid {
                if let Some(bones) = h.human_bones {
                    for (name, entry) in bones {
                        humanoid.insert(name, entry.node);
                    }
                }
            }
            if ext.meta.is_some() {
                meta = ext.meta;
            }
            if blend_shape_master.is_none() {
                blend_shape_master = ext.blend_shape_master;
            }
            if first_person.is_none() {
                first_person = ext.first_person;
            }
            if secondary_animation.is_none() {
                secondary_animation = ext.secondary_animation;
            }
            if material_properties.is_none() {
                material_properties = ext.material_properties;
            }
        }
    }

    Ok(VrmData {
        meshes,
        humanoid,
        meta,
        vrm_version,
        spec_version,
        blend_shape_master,
        first_person,
        secondary_animation,
        material_properties,
    })
}

/// Extracts meshes from a glTF document (same logic as gltf::parse).
fn extract_meshes(document: &gltf::Document, buffers: &[gltf::buffer::Data]) -> GltfData {
    let mut result = GltfData::new();

    for mesh in document.meshes() {
        let mesh_name = mesh.name().unwrap_or("").to_string();
        let mut vertices = Vec::new();

        for primitive in mesh.primitives() {
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }

            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));

            let positions: Vec<[f32; 3]> = reader
                .read_positions()
                .map(|it| it.collect())
                .unwrap_or_default();
            let normals: Vec<[f32; 3]> = reader
                .read_normals()
                .map(|it| it.collect())
                .unwrap_or_default();
            let uvs: Vec<[f32; 2]> = reader
                .read_tex_coords(0)
                .map(|iter| iter.into_f32().collect())
                .unwrap_or_default();

            let indices: Vec<u32> = match reader.read_indices() {
                Some(ReadIndices::U8(it)) => it.map(u32::from).collect(),
                Some(ReadIndices::U16(it)) => it.map(u32::from).collect(),
                Some(ReadIndices::U32(it)) => it.collect(),
                None => (0..positions.len() as u32).collect(),
            };

            for tri in indices.chunks_exact(3) {
                let [i0, i1, i2] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
                for &i in &[i0, i1, i2] {
                    let pos = positions.get(i).copied().unwrap_or([0.0, 0.0, 0.0]);
                    let n = normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
                    let uv = uvs.get(i).copied().unwrap_or([0.0, 0.0]);

                    let mut normal_vec = Vector3f::with_capacity(3);
                    normal_vec.set(0, n[0]);
                    normal_vec.set(1, n[1]);
                    normal_vec.set(2, n[2]);

                    vertices.push(Vertex {
                        position: Point3::new(pos[0], pos[1], pos[2]),
                        normal: normal_vec,
                        uv: (uv[0], uv[1]),
                        tangent: None,
                    });
                }
            }
        }

        if !vertices.is_empty() {
            let name = if mesh_name.is_empty() {
                format!("mesh_{}", result.len())
            } else {
                mesh_name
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
    }

    result
}
