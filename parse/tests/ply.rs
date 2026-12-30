//! PLY parser tests.

#[test]
fn parse_ascii_ply() {
    let data = br#"ply
format ascii 1.0
element vertex 3
property float x
property float y
property float z
element face 1
property list uchar int vertex_indices
end_header
0 0 0
1 0 0
0 1 0
3 0 1 2
"#;
    let mesh = parse::ply::parse(data).unwrap();
    assert!(!mesh.vertices.is_empty());
}

/// A square, and a list that the parser does not know.
const HEADER: &str = "comment square
element vertex 4
property float x
property float y
property float z
property double nx
property uchar u
element face 1
property list uchar int vertex_index
element edge 1
property list short uchar ends
end_header
";

fn binary_square(name: &str, order: fn(&mut [u8])) -> Vec<u8> {
    let mut file = format!("ply\nformat {name} 1.0\n{HEADER}").into_bytes();
    let mut put = |bytes: &mut [u8]| {
        order(bytes);
        file.extend_from_slice(bytes);
    };
    for [x, y] in [[0.0_f32, 0.0], [1.5, 0.0], [1.5, 2.0], [0.0, 2.0]] {
        put(&mut x.to_le_bytes());
        put(&mut y.to_le_bytes());
        put(&mut (-1.0_f32).to_le_bytes());
        put(&mut 0.25_f64.to_le_bytes());
        put(&mut [7]);
    }
    put(&mut [4]);
    for i in 0..4_i32 {
        put(&mut i.to_le_bytes());
    }
    put(&mut 2_i16.to_le_bytes());
    put(&mut [0]);
    put(&mut [1]);
    file
}

#[test]
fn text_and_binary_files_give_the_same_mesh() {
    let rows = "0 0 -1 .25 7\n1.5 0 -1 .25 7\n1.5 2 -1 .25 7\n0 2 -1 .25 7\n4 0 1 2 3\n2 0 1\n";
    let text = format!("ply\nformat ascii 1.0\n{HEADER}{rows}").into_bytes();
    let little = binary_square("binary_little_endian", |_| {});
    let big = binary_square("binary_big_endian", <[u8]>::reverse);
    for file in [text, little, big] {
        let mesh = parse::ply::parse(&file).unwrap();
        let corners: Vec<_> = mesh
            .vertices
            .iter()
            .map(|v| (v.position.coords.get(0), v.position.coords.get(1)))
            .collect();
        let [a, b, c, d] = [(0.0, 0.0), (1.5, 0.0), (1.5, 2.0), (0.0, 2.0)];
        assert_eq!(corners, [a, b, c, a, c, d]);
        let vertex = &mesh.vertices[1];
        assert_eq!((vertex.normal.get(0), vertex.normal.get(1)), (0.25, 1.0));
        assert_eq!(
            (vertex.position.coords.get(2), vertex.uv),
            (-1.0, (7.0, 0.0))
        );
    }
}

#[test]
fn a_huge_count_without_data_is_an_error() {
    let start = "ply\nformat binary_little_endian 1.0\nelement vertex 99999999999\n";
    for rest in ["property float x\nend_header\n", "end_header\n"] {
        assert!(parse::ply::parse(format!("{start}{rest}").as_bytes()).is_err());
    }
}
