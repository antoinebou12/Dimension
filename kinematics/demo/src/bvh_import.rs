//! Turns the skeleton of a BVH motion capture file into an [`Armature`] that the solvers can move.

use kinematics::{Armature, FixedJoint, JointData, JointVariant, SphericalJoint};
use mathlib::cg::vector3;
use mathlib::{Quat4f, Vector3f};
use parse::bvh::{BvhData, BvhJoint};

/// Meters per BVH unit. Most files use centimeters.
const BVH_SCALE: f32 = 0.01;

fn joint_data(joint: &BvhJoint) -> JointData {
    let [x, y, z] = [0, 1, 2].map(|i| joint.offset.get(i) * BVH_SCALE);
    let offset: Vector3f = vector3(x, y, z);
    // The end of a hand or foot has no motion of its own.
    JointData::new(if joint.end_site {
        JointVariant::Fixed(FixedJoint::new(offset, (0.0, 0.0, 0.0)))
    } else {
        JointVariant::Spherical(SphericalJoint::new(offset, Quat4f::identity()))
    })
}

/// Builds an armature with one ball joint per BVH joint, in the rest pose of the file.
///
/// Returns `None` if there are no joints or a joint comes before its parent.
#[must_use]
pub fn armature_from_bvh(bvh: &BvhData) -> Option<Armature> {
    let (root, others) = bvh.joints.split_first()?;
    let mut armature = Armature::new(joint_data(root));
    for (i, joint) in (1..).zip(others) {
        let parent = usize::try_from(joint.parent).ok().filter(|&p| p < i)?;
        armature.add_child(parent, i, joint_data(joint));
    }
    armature.update_kinematics();
    Some(armature)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kinematics::FabrikIk;

    const ARM: &str = "HIERARCHY
ROOT Shoulder
{
  OFFSET 0 0 0
  CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation
  JOINT Elbow
  {
    OFFSET 0 100 0
    CHANNELS 3 Zrotation Xrotation Yrotation
    End Site
    {
      OFFSET 0 100 0
    }
  }
}
MOTION
Frames: 1
Frame Time: 0.033333
0 0 0 0 0 0 0 0 0
";

    #[test]
    fn a_loaded_arm_reaches_a_target() {
        let bvh = parse::bvh::parse_str(ARM).unwrap();
        let mut arm = armature_from_bvh(&bvh).unwrap();
        let hand = arm.tree().num_nodes() - 1;
        assert!((arm.end_effector_position(hand).get(1) - 2.0).abs() < 1e-5);

        let target = vector3(1.0, 0.8, 0.3);
        FabrikIk::new(&mut arm, hand, target.clone()).solve();
        let left = &arm.end_effector_position(hand) - &target;
        assert!(left.norm() < 1e-2, "{} m away", left.norm());
    }

    #[test]
    fn a_file_without_joints_gives_no_arm() {
        let mut bvh = parse::bvh::parse_str(ARM).unwrap();
        bvh.joints.clear();
        assert!(armature_from_bvh(&bvh).is_none());
    }
}
