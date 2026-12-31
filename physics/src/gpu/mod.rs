//! Very many bodies and very much water, moved by a graphics card.
//!
//! The work itself is done by compute shaders in the language WGSL, which are part of this crate as
//! text. Everything around them is plain Rust without a graphics library: a [`Plan`] lists the
//! buffers and the kernels, and each step returns the [`Pass`]es to run, in their order. A program
//! that has a graphics card, for example a web page with WebGPU, creates what the plan names and
//! runs the lists.
//!
//! - [`GpuRigid`] moves balls and boxes. Contacts get colors, so that no two of one color share a
//!   body, and then push color by color.
//! - [`GpuFluid`] moves water with the material point method: particles, a grid and back.
//!
//! | Shader | What it does |
//! |--------|--------------|
//! | [`GRID`] | Sorts things by cell with a parallel counting sort. Both solvers use it. |
//! | [`RIGID_PAIRS`] | Rigid bodies: finds pairs that are close |
//! | [`RIGID_CONTACTS`] | Finds where balls and boxes touch, and remembers the pushes of the last step |
//! | [`RIGID_COLORS`] | Colors the contacts |
//! | [`RIGID_SOLVE`] | Small steps with soft contacts and friction, color by color |
//! | [`FLUID`] | Water |

mod fluid;
mod grid;
mod plan;
mod rigid;

pub use fluid::{Block, GpuFluid, GpuTank, TankMotion};
pub use plan::{Binding, Buffer, Kernel, Pass, Plan, Role, Work, Write};
pub use rigid::{GpuFound, GpuRigid, GpuRules};

/// Sorts things by the cell they are in: `clear`, `count`, `sum_block`, `add_above`, `hand_out`.
pub const GRID: &str = include_str!("grid.wgsl");

/// Broad phase of the rigid solver: `enter`, `find_pairs`.
pub const RIGID_PAIRS: &str = concat!(include_str!("rigid.wgsl"), include_str!("rigid_pairs.wgsl"));

/// Narrow phase of the rigid solver: `forget`, `find_contacts`, `remember`.
pub const RIGID_CONTACTS: &str = concat!(
    include_str!("rigid.wgsl"),
    include_str!("rigid_touch.wgsl"),
    include_str!("rigid_contacts.wgsl")
);

/// Parallel coloring of the contacts: `reset`, `call_pairs`, `call_contacts`, `keep`, `bid`,
/// `settle`, `count_colors`, `sum_colors`, `sort_colors`.
pub const RIGID_COLORS: &str = concat!(
    include_str!("rigid.wgsl"),
    include_str!("rigid_colors.wgsl")
);

/// The solver itself: `fall`, `repeat_pushes`, `press`, `travel`, `calm`.
pub const RIGID_SOLVE: &str = concat!(include_str!("rigid.wgsl"), include_str!("rigid_solve.wgsl"));

/// Water: `empty`, `scatter`, `move_nodes`, `collect`, and `find_cell` and `sort_drops` for the
/// order in the memory.
pub const FLUID: &str = include_str!("fluid.wgsl");
