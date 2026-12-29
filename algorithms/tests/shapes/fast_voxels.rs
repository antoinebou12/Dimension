use algorithms::shapes::fast_voxels::{FastVoxelGrid, VoxelOp};

#[test]
fn fast_voxels_csg_smoothing_and_collapse_work() {
    let union = FastVoxelGrid::build_csg(VoxelOp::Union, "sphere", "box", 0);
    let sub = FastVoxelGrid::build_csg(VoxelOp::Subtract, "sphere", "box", 0);
    let inter = FastVoxelGrid::build_csg(VoxelOp::Intersect, "sphere", "box", 0);
    assert!(union.solid_count() > inter.solid_count());
    assert!(union.solid_count() > sub.solid_count());
    assert!(!union.surface_voxels().is_empty());

    let smoothed = FastVoxelGrid::build_csg(VoxelOp::Union, "sphere", "box", 2);
    assert!(smoothed.solid_count() > 0);

    let mut falling = union;
    let moved = falling.collapse_step();
    assert!(moved > 0);
}
