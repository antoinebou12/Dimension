//! Line and curve primitives demo with gizmo.
//!
//! Creates a scene with LineSegment, Bézier, Hermite, and B-spline entities; one is selected
//! so the transform gizmo is shown. Click another curve to select it; orbit the
//! camera to view the curves.
//!
//! Run with: `cargo run -p render --example curves_gizmo`

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    render::run_demo(render::RunDemo::Curves)
}
