//! glTF parser tests. Uses minimal embedded GLB.

#[test]
fn parse_minimal_glb() {
    // Minimal valid GLB: 12-byte header + JSON chunk (no meshes)
    let json = br#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{}]}"#;
    let json_len = json.len();
    let total = 12 + 8 + json_len; // header + chunk header + json
    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(b"glTF"); // magic
    glb.extend_from_slice(&2u32.to_le_bytes()); // version
    glb.extend_from_slice(&(total as u32).to_le_bytes()); // length
    glb.extend_from_slice(&(json_len as u32).to_le_bytes()); // chunk length
    glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes()); // JSON chunk type
    glb.extend_from_slice(json);
    let data = parse::gltf::parse(&glb).unwrap();
    assert!(data.is_empty()); // no meshes in minimal
}

/// Two triangles over four corners. The third corner comes from a sparse list.
const SQUARE: &[u8] = include_bytes!("fixtures/square.glb");
const SQUARE_AS_TEXT: &str = include_str!("fixtures/square.gltf");

#[test]
fn both_kinds_of_files_give_the_same_mesh() {
    for file in [SQUARE, SQUARE_AS_TEXT.as_bytes()] {
        let meshes = parse::gltf::parse(file).unwrap();
        let vertices = &meshes["mesh_0"].vertices;
        let corners: Vec<_> = vertices
            .iter()
            .map(|v| {
                (
                    v.position.coords.get(0),
                    v.position.coords.get(1),
                    v.position.coords.get(2),
                    v.uv,
                )
            })
            .collect();
        let [a, b, c, d] = [
            (0.0, 0.0, 0.5, (0.0, 0.0)),
            (1.0, 0.0, 0.5, (1.0, 0.0)),
            (2.0, 3.0, 4.0, (1.0, 1.0)),
            (0.0, 1.0, 0.5, (0.0, 0.2)),
        ];
        assert_eq!(corners, [a, b, c, a, c, d]);
        assert_eq!(vertices[0].normal.get(1), 1.0);
    }
}

#[test]
fn wrong_files_are_errors() {
    assert!(parse::gltf::parse(&SQUARE[..SQUARE.len() - 4]).is_err());
    for (from, to) in [
        ("\"count\": 6", "\"count\": 9"),
        ("\"count\": 6", "\"count\": 1e15"),
        ("\"buffer\": 0", "\"buffer\": 1"),
        ("VEC2", "VEC3"),
        ("\"2.0\"", "\"1.0\""),
        ("data:application/octet-stream;base64,", "square.bin?"),
    ] {
        let text = SQUARE_AS_TEXT.replace(from, to);
        assert_ne!(text, SQUARE_AS_TEXT);
        assert!(parse::gltf::parse(text.as_bytes()).is_err(), "{to}");
    }
}
