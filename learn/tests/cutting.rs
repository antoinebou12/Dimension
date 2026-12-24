//! What the page about cutting does: cut real shapes, and let the pieces fall with every solver.

use geometry::wasm::WasmTriMesh;
use learn::mesh::duck;
use physics::wasm::PhysicsWorld;

const DT: f32 = 1.0 / 60.0;
const SOLVERS: [&str; 3] = ["soft-step", "avbd", "xpbd"];

/// Cuts all pieces along planes in different directions.
fn pieces(shape: &WasmTriMesh, cuts: usize) -> Vec<WasmTriMesh> {
    let least = 1e-5 * shape.volume();
    let mut pieces = shape.loose_parts();
    for i in 0..cuts {
        let turn = 2.4 * i as f32;
        let normal = [turn.cos(), 0.7 * (1.7 * turn).sin(), turn.sin()];
        let offset = 0.3 * (3.1 * turn).sin();
        pieces = pieces
            .iter()
            .flat_map(|piece| piece.split_by_plane(&normal, offset).unwrap())
            .flat_map(|side| side.loose_parts())
            .filter(|part| part.volume() > least)
            .collect();
    }
    pieces
}

fn shapes() -> [(&'static str, WasmTriMesh); 3] {
    [
        ("block", WasmTriMesh::cuboid(&[0.8, 0.8, 0.8]).unwrap()),
        ("duck", duck(20)),
        ("ring", WasmTriMesh::ring(0.9, 0.3, 32, 14)),
    ]
}

#[test]
fn all_pieces_are_closed_and_nothing_is_lost() {
    for (name, shape) in shapes() {
        let pieces = pieces(&shape, 7);
        assert!(pieces.len() > 12, "{name}: {}", pieces.len());
        assert!(pieces.iter().all(|p| p.open_edges() == 0), "{name}");
        let volume: f32 = pieces.iter().map(WasmTriMesh::volume).sum();
        assert!((volume / shape.volume() - 1.0).abs() < 1e-3, "{name}");
    }
}

#[test]
fn the_pieces_fall_apart_and_come_to_rest() {
    for (name, shape) in shapes() {
        let pieces = pieces(&shape, 5);
        for solver in SOLVERS {
            let mut world = PhysicsWorld::new();
            world.set_solver(solver).unwrap();
            world.add_ground(-1.0);
            for piece in &pieces {
                world
                    .add_mesh(&piece.positions(), &piece.indices(), 400.0)
                    .unwrap();
            }
            let speeds = |world: &PhysicsWorld| -> Vec<f32> {
                let all = world.velocities();
                let speed = |v: &[f32]| v[..3].iter().map(|c| c * c).sum::<f32>().sqrt();
                all.chunks(6).skip(1).map(speed).collect()
            };
            for _ in 0..300 {
                world.step(DT).unwrap();
                let fastest = speeds(&world).into_iter().fold(0.0, f32::max);
                // The whole shape is only 1.6 m high, so nothing can fall much faster.
                assert!(fastest < 9.0, "{name}, {solver}: {fastest} m/s");
            }
            let mut last = speeds(&world);
            last.sort_by(f32::total_cmp);
            let middle = last[last.len() / 2];
            assert!(
                middle < 0.05,
                "{name}, {solver}: half still move, {middle} m/s"
            );
            for place in world.transforms().chunks(7).skip(1) {
                assert!(place[1] > -1.02, "{name}, {solver}: a piece sank");
                assert!(
                    place[0].hypot(place[2]) < 8.0,
                    "{name}, {solver}: a piece flew away"
                );
            }
        }
    }
}

#[test]
fn a_moving_body_can_be_cut() {
    let mut world = PhysicsWorld::new();
    world.set_gravity(&[0.0; 3]).unwrap();
    let block = WasmTriMesh::cuboid(&[0.5; 3]).unwrap();
    let body = world
        .add_mesh(&block.positions(), &block.indices(), 1.0)
        .unwrap();
    world
        .set_velocity(body, &[1.0, 0.0, 0.0], &[0.0, 2.0, 0.0])
        .unwrap();
    let before = world.kinetic_energy();
    let sides = block.split_by_plane(&[1.0, 0.2, 0.0], 0.1).unwrap();
    let other = world
        .add_piece(body, &sides[1].positions(), &sides[1].indices(), 1.0)
        .unwrap();
    world
        .become_piece(body, &sides[0].positions(), &sides[0].indices(), 1.0)
        .unwrap();
    assert_eq!((other, world.body_count()), (body + 1, 2));
    assert!((world.kinetic_energy() / before - 1.0).abs() < 1e-3);
    let edges = world.solid_edges(body);
    // A cut box has six sides and twelve edges.
    assert_eq!(edges.len(), 12 * 6);
}
