//! Trains the small model that makes shapes and writes its weights for the page `mesh-generation`.
//!
//! Run it from the root of the repository after a change of the model or of the examples:
//! `cargo run --release -p demos --example train_shapes`

use algorithms::learning::shape_model::{FLOW_STEPS, SHAPE_STEPS, ShapeModel};

fn main() -> std::io::Result<()> {
    let mut model = ShapeModel::new(1);
    let mut lesson = |name: &str, all: u32, study: fn(&mut ShapeModel) -> f32| {
        let mut sum = 0.0;
        for step in 1..=all {
            sum += study(&mut model);
            if step.is_multiple_of(all / 6) {
                println!("{name}, step {step}: error {:.4}", sum / (all / 6) as f32);
                sum = 0.0;
            }
        }
    };
    lesson("shapes", SHAPE_STEPS, ShapeModel::study_shapes);
    lesson("flow", FLOW_STEPS, ShapeModel::study_flow);
    let path = "demos/wasm-demo/mesh-generation/weights.bin";
    let bytes = model.store();
    std::fs::write(path, &bytes)?;
    println!("{} bytes in {path}", bytes.len());
    Ok(())
}
