//! Choosing an IK solver at run time.

use mathlib::Vector3f;
use mathlib::cg::new_translation;

use super::{CcdIk, FabrikIk, FabrikSqpIk, HalleyIk, HessianIk, JacobianIk};
use crate::armature::Armature;

/// The available IK methods, for menus and comparisons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum IkMethod {
    /// Drags points along the links. Cheap and smooth. ([`FabrikIk`])
    #[default]
    Fabrik,
    /// FABRIK, then least squares with joint limits. ([`FabrikSqpIk`])
    FabrikSqp,
    /// Turns one joint at a time. Very robust. ([`CcdIk`])
    Ccd,
    /// Damped least squares with the Jacobian. ([`JacobianIk`])
    Jacobian,
    /// Third-order method. ([`HalleyIk`], here for positions only)
    Halley,
    /// Newton's method with the exact Hessian. ([`HessianIk`])
    Hessian,
}

impl IkMethod {
    /// All methods.
    pub const ALL: [Self; 6] = [
        Self::Fabrik,
        Self::FabrikSqp,
        Self::Ccd,
        Self::Jacobian,
        Self::Halley,
        Self::Hessian,
    ];

    /// Short lowercase name, such as `"fabrik"` or `"fabrik-sqp"`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fabrik => "fabrik",
            Self::FabrikSqp => "fabrik-sqp",
            Self::Ccd => "ccd",
            Self::Jacobian => "jacobian",
            Self::Halley => "halley",
            Self::Hessian => "hessian",
        }
    }

    /// The method with the given [`name`](Self::name).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|method| method.name() == name)
    }

    /// Moves node `tip` toward `target` with at most `max_iters` iterations. Returns the
    /// remaining distance.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinematics::{Armature, IkMethod, JointData, JointVariant, Revolute2dJoint};
    /// use mathlib::cg::vector3;
    ///
    /// for method in IkMethod::ALL {
    ///     let hinge = |x| JointData::new(JointVariant::Revolute2d(Revolute2dJoint::at(x, 0.0, 0.3)));
    ///     let mut arm = Armature::new(hinge(0.0));
    ///     arm.add_child(0, 1, hinge(1.0));
    ///     arm.add_child(1, 2, hinge(1.0));
    ///     let left = method.solve(&mut arm, 2, vector3(0.5, 1.2, 0.0), 60);
    ///     assert!(left < 1e-2, "{method:?}: {left}");
    /// }
    /// ```
    pub fn solve(
        self,
        armature: &mut Armature,
        tip: usize,
        target: Vector3f,
        max_iters: usize,
    ) -> f32 {
        match self {
            Self::Fabrik => FabrikIk::new(armature, tip, target)
                .with_max_iters(max_iters)
                .solve(),
            Self::FabrikSqp => {
                let first = max_iters.min(10);
                FabrikSqpIk::new(armature, tip, target)
                    .with_nl(first)
                    .with_max_iters_fallback(max_iters - first)
                    .solve()
            }
            Self::Ccd => CcdIk::new(armature, tip, target)
                .with_max_iters(max_iters)
                .solve(),
            Self::Jacobian => JacobianIk::new(armature, tip, target)
                .with_max_iters(max_iters)
                .solve(),
            Self::Halley => HalleyIk::new(armature, tip, new_translation(&target))
                .with_position_only(true)
                .with_max_iters(max_iters)
                .solve(),
            Self::Hessian => HessianIk::new(armature, tip, target)
                .with_max_iters(max_iters)
                .solve(),
        }
    }
}
