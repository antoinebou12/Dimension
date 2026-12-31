//! Convex pieces of shapes whose best pieces are known.

mod common;

use common::{assert_near, moved};
use geometry::{
    convex_pieces, csg_union, ConvexPiece, ConvexSettings, GeometryError, InsideTest, TriMesh,
};

/// Boxes from one corner to the other, as one solid.
fn boxes(all: &[[[f32; 3]; 2]]) -> TriMesh {
    let solids = all.iter().map(|[low, high]| {
        let half = [0, 1, 2].map(|k| 0.5 * (high[k] - low[k]));
        moved(&TriMesh::cuboid(half), [0, 1, 2].map(|k| low[k] + half[k]))
    });
    let join = |a, b| csg_union(&a, &b).expect("two boxes");
    solids.reduce(join).expect("at least one box")
}

fn volume(pieces: &[ConvexPiece]) -> f32 {
    pieces.iter().map(|p| p.volume).sum()
}

/// How far a point is outside of the nearest piece.
fn outside(pieces: &[ConvexPiece], p: [f32; 3]) -> f32 {
    let above = |piece: &ConvexPiece| {
        let faces = piece.hull.faces().map(|f| {
            let n = f.plane.normal;
            n[0] * p[0] + n[1] * p[1] + n[2] * p[2] - f.plane.offset
        });
        faces.fold(f32::MIN, f32::max)
    };
    pieces.iter().map(above).fold(f32::MAX, f32::min)
}

#[test]
fn a_convex_solid_stays_whole() {
    for solid in [
        TriMesh::cuboid([1.0, 0.6, 0.37]),
        TriMesh::icosphere(1.0, 3),
    ] {
        let pieces = convex_pieces(&solid, &ConvexSettings::default()).unwrap();
        assert_eq!((pieces.len(), pieces[0].air), (1, 0));
        assert_near("volume", volume(&pieces) / solid.volume(), 1.0, 1e-3);
    }
}

#[test]
fn joined_boxes_come_apart_again() {
    let l = [[[0.0; 3], [2.0, 1.0, 1.0]], [[0.0; 3], [1.0, 2.0, 1.0]]];
    let u = [
        [[0.0; 3], [3.0, 1.0, 1.0]],
        [[0.0; 3], [1.0, 3.0, 1.0]],
        [[2.0, 0.0, 0.0], [3.0, 3.0, 1.0]],
    ];
    for (solid, count, want) in [(boxes(&l), 2, 3.0), (boxes(&u), 3, 7.0)] {
        // Voxels that do not line up with the boxes would leave a little air.
        let settings = ConvexSettings {
            cells: 30,
            ..Default::default()
        };
        let pieces = convex_pieces(&solid, &settings).unwrap();
        assert_eq!(pieces.len(), count);
        assert_near("volume", volume(&pieces), want, 1e-3);
        assert!(pieces.iter().all(|p| p.air == 0 && p.mesh().is_closed()));
    }
}

#[test]
fn more_pieces_follow_a_ring_more_closely_and_always_cover_it() {
    let ring = TriMesh::torus(1.0, 0.25, 48, 16);
    let inside = InsideTest::new(&ring);
    let mut last = f32::INFINITY;
    for most in [1, 4, 8, 16] {
        let settings = ConvexSettings {
            most,
            air: 0.0,
            ..Default::default()
        };
        let pieces = convex_pieces(&ring, &settings).unwrap();
        assert!(pieces.len() <= most);
        let extra = volume(&pieces) / ring.volume() - 1.0;
        assert!(extra < last, "{extra} of {most} pieces, {last} before");
        last = extra;

        let grid = (0..32_000).map(|i| [i % 40, i / 40 % 40, i / 1600]);
        let points = grid.map(|p| p.map(|v| 0.0651 * (v as f32 - 19.5)));
        let solid: Vec<_> = points.filter(|p| inside.contains(*p)).collect();
        assert!(solid.len() > 1000);
        for p in solid {
            assert!(outside(&pieces, p) < 2e-3, "{p:?} is not covered");
        }
        assert_eq!(outside(&pieces, [0.0; 3]) > 0.3, most > 1, "the hole");
    }
    assert!(last < 0.06, "{last}");
}

#[test]
fn what_has_no_inside_is_refused() {
    let settings = ConvexSettings::default();
    let mut open = TriMesh::cuboid([1.0; 3]);
    open.indices.pop();
    let of_open = convex_pieces(&open, &settings);
    assert!(matches!(of_open, Err(GeometryError::NonManifold(_))));
    let of_nothing = convex_pieces(&TriMesh::default(), &settings);
    assert!(matches!(of_nothing, Err(GeometryError::EmptyInput)));
    let none = ConvexSettings {
        most: 0,
        ..settings
    };
    let no_pieces = convex_pieces(&TriMesh::cuboid([1.0; 3]), &none);
    assert!(matches!(no_pieces, Err(GeometryError::InvalidParameter(_))));
}
