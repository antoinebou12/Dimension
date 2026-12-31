use algorithms::rendering::shader::{Inputs, Shader};
use algorithms::rendering::vector::{Vec3, vec3};
use algorithms::shapes::field_modeling::{Node, Op, ParseError};
use algorithms::statistic::Pcg32;

fn shape(op: Op, size: &[f64], place: [f64; 3], color: [f64; 3]) -> Node {
    let numbers = [size, &place, &color].concat();
    Node::new(op, &numbers, vec![])
}

fn ball(radius: f64, place: [f64; 3]) -> Node {
    shape(Op::Ball, &[radius], place, [1.0; 3])
}

/// One tree with every operation.
fn everything() -> Node {
    let red = [0.9, 0.2, 0.1];
    let blue = [0.1, 0.3, 0.8];
    let cut = Node::new(
        Op::Difference,
        &[0.1],
        vec![
            shape(Op::Box, &[0.6, 0.5, 0.4, 0.08], [0.1, 0.0, 0.0], red),
            shape(Op::Cylinder, &[0.25, 0.9], [0.0, 0.1, 0.2], blue),
            shape(Op::Ring, &[0.5, 0.12], [0.0, 0.2, 0.0], blue),
        ],
    );
    let twisted = Node::new(Op::Twist, &[-50.0], vec![cut]);
    let copies = Node::new(
        Op::Repeat,
        &[0.7, 0.0, 1.0],
        vec![shape(Op::Capsule, &[0.3, 0.1], [0.0, -0.2, 0.0], blue)],
    );
    let lens = Node::new(
        Op::Intersection,
        &[0.05],
        vec![ball(0.6, [0.3, 0.8, 0.0]), ball(0.6, [-0.3, 0.8, 0.0])],
    );
    let shell = Node::new(Op::Onion, &[0.06], vec![lens]);
    let turned = Node::new(Op::Turn, &[20.0, -35.0, 50.0], vec![twisted, shell]);
    let moved = Node::new(Op::Move, &[0.1, -0.1, 0.2], vec![turned]);
    let rounded = Node::new(Op::Round, &[0.03], vec![copies]);
    Node::new(Op::Union, &[0.25], vec![moved, rounded])
}

fn random_point(random: &mut Pcg32) -> Vec3 {
    let mut one = || 4.0 * random.unit() - 2.0;
    vec3(one(), one(), one())
}

#[test]
fn shapes_know_their_exact_distance() {
    let at_origin = |op, size: &[f64]| shape(op, size, [0.0; 3], [1.0; 3]);
    let cases = [
        (at_origin(Op::Ball, &[1.0]), [3.0, 0.0, 0.0], 2.0),
        // To the corner of a box, and to a ball if the edges are as round as possible.
        (
            at_origin(Op::Box, &[1.0, 1.0, 1.0, 0.0]),
            [2.0, 2.0, 2.0],
            3.0_f64.sqrt(),
        ),
        (
            at_origin(Op::Box, &[1.0, 1.0, 1.0, 1.0]),
            [2.0, 2.0, 2.0],
            12.0_f64.sqrt() - 1.0,
        ),
        (at_origin(Op::Cylinder, &[1.0, 2.0]), [4.0, 6.0, 0.0], 5.0),
        (at_origin(Op::Ring, &[2.0, 0.5]), [0.0, 0.0, 0.0], 1.5),
        (at_origin(Op::Capsule, &[1.0, 0.5]), [0.0, 0.5, 0.0], -0.5),
    ];
    for (node, [x, y, z], expected) in cases {
        let (found, _) = node.sample(vec3(x, y, z));
        assert!((found - expected).abs() < 1e-12, "{node:?}: {found}");
    }
}

#[test]
fn a_ray_can_never_jump_through_a_surface() {
    // The field may not change by more than the way. Only the twist breaks this a little.
    let tree = everything();
    let mut random = Pcg32::new(3);
    for _ in 0..20_000 {
        let p = random_point(&mut random);
        let step = random_point(&mut random) * 0.02;
        let change = (tree.sample(p + step).0 - tree.sample(p).0).abs();
        assert!(change <= 1.1 * step.length(), "{p:?} {step:?} {change}");
    }
}

#[test]
fn a_repeated_shape_is_the_same_as_many_shapes() {
    let folded = Node::new(Op::Repeat, &[0.7, 0.5, 1.0], vec![ball(0.2, [0.0; 3])]);
    let places = (-1..=1).flat_map(|i| (-1..=1).map(move |k| [i, k].map(f64::from)));
    let all = places.map(|[i, k]| ball(0.2, [0.7 * i, 0.0, 0.5 * k]));
    let many = Node::new(Op::Union, &[0.0], all.collect());
    let mut random = Pcg32::new(8);
    for _ in 0..2000 {
        let p = random_point(&mut random);
        assert!((folded.sample(p).0 - many.sample(p).0).abs() < 1e-12);
    }
}

#[test]
fn the_program_for_the_graphics_card_computes_the_same() {
    let tree = everything();
    let numbers = tree.numbers();
    let field = tree.glsl(|i| format!("({:.6})", numbers[i]));
    let size = [40, 30];
    for z in [-0.35, 0.05, 0.3] {
        let text = format!(
            "{field}\nvoid main() {{\nvec4 seen = field(vec3(gl_FragCoord.xy / 10.0 \
             - vec2(2.0, 1.5), {z:.2}));\nseen = seen;\n}}"
        );
        let line = text.lines().count() - 1;
        let mut shader = Shader::compile(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        let inputs = Inputs {
            size,
            time: 0.0,
            mouse: [0.0; 2],
        };
        let layer = shader.layer(&inputs, line).unwrap();
        for (i, found) in layer.values.chunks(4).enumerate() {
            let x = (i % size[0]) as f64 + 0.5;
            let y = (size[1] - 1 - i / size[0]) as f64 + 0.5;
            let (distance, color) = tree.sample(vec3(x / 10.0 - 2.0, y / 10.0 - 1.5, z));
            for (a, b) in found.iter().zip([color.x, color.y, color.z, distance]) {
                assert!(
                    (f64::from(*a) - b).abs() < 1e-3,
                    "{i}: {found:?} {distance}"
                );
            }
        }
    }
}

#[test]
fn a_list_of_numbers_becomes_a_tree() {
    // The union of a ball and a turned ring.
    let list = [
        [5.0, 2.0, 0.3].as_slice(),
        &[0.0, 0.0, 1.0, 0.1, 0.2, 0.3, 1.0, 0.0, 0.0],
        &[9.0, 1.0, 90.0, 0.0, 0.0],
        &[3.0, 0.0, 0.5, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
    ]
    .concat();
    let tree = Node::parse(&list).unwrap();
    let ring = shape(Op::Ring, &[0.5, 0.1], [0.0; 3], [0.0, 0.0, 1.0]);
    let expected = Node::new(
        Op::Union,
        &[0.3],
        vec![
            shape(Op::Ball, &[1.0], [0.1, 0.2, 0.3], [1.0, 0.0, 0.0]),
            Node::new(Op::Turn, &[90.0, 0.0, 0.0], vec![ring]),
        ],
    );
    assert_eq!(tree, expected);
    assert_eq!(tree.numbers().len(), 1 + 7 + 3 + 8);

    let parse = |list: &[f64]| Node::parse(list).unwrap_err();
    assert_eq!(parse(&list[..20]), ParseError::End);
    assert_eq!(parse(&[list.as_slice(), &[1.0]].concat()), ParseError::Rest);
    assert_eq!(parse(&[99.0, 0.0, 1.0]), ParseError::Code);
    assert_eq!(parse(&[5.0, 0.0, f64::NAN]), ParseError::Number);
    // Unions in unions without an end.
    assert_eq!(parse(&[5.0, 1.0, 0.0].repeat(100)), ParseError::Size);
}
