//! VRM parser (GLB with VRM 0.x / VRMC_vrm 1.0 extensions).
//!
//! Parses `.vrm` or GLB bytes, extracts meshes (same as glTF), and reads
//! `extensions.VRM` (0.x) and `extensions.VRMC_vrm` (1.0) for humanoid bone
//! mapping, meta, and optional blend shapes / first-person / secondary animation.

use crate::error::ParseError;
use crate::gltf::document::Document;
use crate::gltf::GltfData;
use crate::json::JsonValue;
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
    pub blend_shape_master: Option<JsonValue>,
    /// Raw firstPerson extension payload.
    pub first_person: Option<JsonValue>,
    /// Raw secondaryAnimation (spring bone) extension payload.
    pub secondary_animation: Option<JsonValue>,
    /// Raw materialProperties extension payload.
    pub material_properties: Option<JsonValue>,
}

/// VRM model meta (VRM 0.x / VRMC_vrm 1.0).
#[derive(Clone, Debug, Default)]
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
    pub violent_usage_name: Option<String>,
    /// Permission for sexual acts.
    pub sexual_usage_name: Option<String>,
    /// Commercial use permission.
    pub commercial_usage_name: Option<String>,
    /// URL for other permission terms.
    pub other_permission_url: Option<String>,
    /// License type.
    pub license_name: Option<String>,
    /// URL for other license.
    pub other_license_url: Option<String>,
}

impl VrmMeta {
    fn new(meta: &JsonValue) -> Self {
        Self {
            title: text(meta, "title"),
            version: text(meta, "version"),
            author: text(meta, "author"),
            contact_information: text(meta, "contactInformation"),
            reference: text(meta, "reference"),
            texture: index(meta, "texture"),
            allowed_user_name: text(meta, "allowedUserName"),
            // The standard spells these three with a double s.
            violent_usage_name: text(meta, "violentUssageName"),
            sexual_usage_name: text(meta, "sexualUssageName"),
            commercial_usage_name: text(meta, "commercialUssageName"),
            other_permission_url: text(meta, "otherPermissionUrl"),
            license_name: text(meta, "licenseName"),
            other_license_url: text(meta, "otherLicenseUrl"),
        }
    }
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
    let document = Document::read(data)?;
    let mut result = VrmData {
        meshes: document.meshes()?,
        ..VrmData::default()
    };
    let Some(extensions) = document.json.get("extensions") else {
        return Ok(result);
    };
    if let Some(vrm) = extensions.get("VRM") {
        result.vrm_version = text(vrm, "exporterVersion");
        // Exporters write the bones into an object, but some files have only the list.
        let humanoid = vrm.get("humanoid");
        let bones = humanoid.and_then(|h| h.get("humanBones").or(Some(h)));
        for bone in bones.and_then(JsonValue::as_array).unwrap_or_default() {
            if let (Some(name), Some(node)) = (text(bone, "bone"), index(bone, "node")) {
                result.humanoid.insert(name, node);
            }
        }
        result.add_common(vrm);
    }
    if let Some(vrm) = extensions.get("VRMC_vrm") {
        result.spec_version = text(vrm, "specVersion");
        let bones = vrm.get("humanoid").and_then(|h| h.get("humanBones"));
        if let Some(JsonValue::Object(bones)) = bones {
            for (name, bone) in bones {
                if let Some(node) = index(bone, "node") {
                    result.humanoid.insert(name.clone(), node);
                }
            }
        }
        result.add_common(vrm);
    }
    Ok(result)
}

impl VrmData {
    /// Reads what both versions have. A new meta replaces the old one, the rest fills gaps.
    fn add_common(&mut self, vrm: &JsonValue) {
        let find = |key| vrm.get(key).filter(|&value| *value != JsonValue::Null);
        if let Some(meta) = find("meta") {
            self.meta = Some(VrmMeta::new(meta));
        }
        for (value, key) in [
            (&mut self.blend_shape_master, "blendShapeMaster"),
            (&mut self.first_person, "firstPerson"),
            (&mut self.secondary_animation, "secondaryAnimation"),
            (&mut self.material_properties, "materialProperties"),
        ] {
            if value.is_none() {
                *value = find(key).cloned();
            }
        }
    }
}

fn text(object: &JsonValue, key: &str) -> Option<String> {
    Some(object.get(key)?.as_str()?.to_string())
}

fn index(object: &JsonValue, key: &str) -> Option<u32> {
    object.get(key)?.as_index()?.try_into().ok()
}
