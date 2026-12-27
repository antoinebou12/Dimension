//! Trains the small language model and writes its weights for the page about it.
//!
//! Run it from the root of the repository after a change of the model or of the story:
//! `cargo run --release -p learn --example train_story`

use demos::topics::language::model::StoryModel;

fn main() -> std::io::Result<()> {
    let steps = 1600;
    let mut model = StoryModel::new();
    println!("a table of pairs: {:.3}", model.pair_loss());
    while model.steps() < steps {
        let loss = model.study();
        if model.letters_read().is_multiple_of(51_200) {
            let (step, unseen) = (model.steps(), model.unseen_loss());
            println!("step {step}: loss {loss:.3}, unseen text {unseen:.3}");
        }
    }
    let text = model.write("The ", 300, 0.6, 1);
    println!("The {}", text.expect("these letters are in the story"));
    let path = "learn/wasm-demo/language-model/weights.bin";
    let bytes = model.store();
    std::fs::write(path, &bytes)?;
    println!("{} bytes in {path}", bytes.len());
    Ok(())
}
