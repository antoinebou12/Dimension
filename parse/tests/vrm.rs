//! VRM parser tests. Uses minimal embedded GLB with VRMC_vrm and optional VRM 0.x extensions.

fn minimal_glb_with_vrmc_vrm() -> Vec<u8> {
    let json = br#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{}],"extensionsUsed":["VRMC_vrm"],"extensions":{"VRMC_vrm":{"specVersion":"1.0","humanoid":{"humanBones":{"hips":{"node":0},"spine":{"node":1}}}}}}"#;
    let json_len = json.len();
    let total = 12 + 8 + json_len;
    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total as u32).to_le_bytes());
    glb.extend_from_slice(&(json_len as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    glb.extend_from_slice(json);
    glb
}

#[test]
fn parse_vrmc_vrm_humanoid() {
    let glb = minimal_glb_with_vrmc_vrm();
    let data = parse::vrm::parse(&glb).unwrap();
    assert!(data.meshes.is_empty());
    assert_eq!(data.spec_version.as_deref(), Some("1.0"));
    assert_eq!(data.humanoid.get("hips"), Some(&0));
    assert_eq!(data.humanoid.get("spine"), Some(&1));
    assert_eq!(data.humanoid.len(), 2);
}

fn minimal_glb_with_vrm_0x() -> Vec<u8> {
    let json = br#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{}],"extensionsUsed":["VRM"],"extensions":{"VRM":{"exporterVersion":"UniVRM-0.42","humanoid":[{"bone":"hips","node":0},{"bone":"head","node":2}]}}}"#;
    let json_len = json.len();
    let total = 12 + 8 + json_len;
    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total as u32).to_le_bytes());
    glb.extend_from_slice(&(json_len as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    glb.extend_from_slice(json);
    glb
}

#[test]
fn parse_vrm_0x_humanoid() {
    let glb = minimal_glb_with_vrm_0x();
    let data = parse::vrm::parse(&glb).unwrap();
    assert!(data.meshes.is_empty());
    assert_eq!(data.vrm_version.as_deref(), Some("UniVRM-0.42"));
    assert_eq!(data.humanoid.get("hips"), Some(&0));
    assert_eq!(data.humanoid.get("head"), Some(&2));
    assert_eq!(data.humanoid.len(), 2);
}

#[test]
fn parse_glb_without_vrm_extensions() {
    // Plain GLB (no VRM/VRMC_vrm) still parses; humanoid is empty.
    let json = br#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{}]}"#;
    let json_len = json.len();
    let total = 12 + 8 + json_len;
    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total as u32).to_le_bytes());
    glb.extend_from_slice(&(json_len as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    glb.extend_from_slice(json);
    let data = parse::vrm::parse(&glb).unwrap();
    assert!(data.meshes.is_empty());
    assert!(data.humanoid.is_empty());
    assert!(data.meta.is_none());
}

#[test]
fn parse_vrm_merge_1_0_overwrites_0x() {
    // Both extensions present; VRMC_vrm overwrites same bone.
    let json = br#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{}],"extensionsUsed":["VRM","VRMC_vrm"],"extensions":{"VRM":{"humanoid":[{"bone":"hips","node":99}]},"VRMC_vrm":{"specVersion":"1.0","humanoid":{"humanBones":{"hips":{"node":0}}}}}}"#;
    let json_len = json.len();
    let total = 12 + 8 + json_len;
    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total as u32).to_le_bytes());
    glb.extend_from_slice(&(json_len as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    glb.extend_from_slice(json);
    let data = parse::vrm::parse(&glb).unwrap();
    // VRMC_vrm overwrites: hips should be 0, not 99.
    assert_eq!(data.humanoid.get("hips"), Some(&0));
}
