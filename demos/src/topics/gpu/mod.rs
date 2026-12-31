//! `physics::gpu` for the pages about rigid bodies and water on the graphics card.
//!
//! All decisions are made here and in the engine. The page only creates what a plan names, runs the
//! passes of each step, and draws.

mod bodies;
mod scenes;
mod small;
mod water;

pub use bodies::GpuBodies;
pub use small::{BallPile, CellSort};
pub use water::GpuWater;

use physics::gpu::{Buffer, Kernel, Pass, Plan, Role, Work, Write};
use wasm_bindgen::prelude::*;

/// The buffers and the kernels of a simulation, which a page creates on the card.
#[wasm_bindgen]
pub struct GpuPlan(Plan);

impl GpuPlan {
    fn buffer(&self, number: usize) -> Result<&Buffer, String> {
        let buffer = self.0.buffers.get(number);
        buffer.ok_or_else(|| format!("no buffer {number}"))
    }

    fn kernel(&self, number: usize) -> Result<&Kernel, String> {
        let kernel = self.0.kernels.get(number);
        kernel.ok_or_else(|| format!("no kernel {number}"))
    }
}

#[wasm_bindgen]
impl GpuPlan {
    /// How many buffers there are.
    #[wasm_bindgen(getter)]
    pub fn buffers(&self) -> usize {
        self.0.buffers.len()
    }

    /// `storage`, `calls` or `uniform`.
    pub fn role(&self, buffer: usize) -> Result<String, String> {
        let role = match self.buffer(buffer)?.role {
            Role::Storage => "storage",
            Role::Calls => "calls",
            Role::Uniform => "uniform",
        };
        Ok(role.to_owned())
    }

    /// Size of a buffer.
    pub fn bytes(&self, buffer: usize) -> Result<usize, String> {
        Ok(4 * self.buffer(buffer)?.words)
    }

    /// What a buffer starts with. If this is empty, it starts with zeros.
    pub fn content(&self, buffer: usize) -> Result<Vec<u32>, String> {
        Ok(self.buffer(buffer)?.content.clone())
    }

    /// How many kernels there are.
    #[wasm_bindgen(getter)]
    pub fn kernels(&self) -> usize {
        self.0.kernels.len()
    }

    /// The text of the shader of a kernel.
    pub fn shader(&self, kernel: usize) -> Result<String, String> {
        Ok(self.kernel(kernel)?.shader.to_owned())
    }

    /// The function in the shader.
    pub fn entry(&self, kernel: usize) -> Result<String, String> {
        Ok(self.kernel(kernel)?.entry.to_owned())
    }

    /// For each binding its group, its place, how many buffers take turns there, and their numbers.
    pub fn bindings(&self, kernel: usize) -> Result<Vec<u32>, String> {
        let mut all = Vec::new();
        for binding in &self.kernel(kernel)?.bindings {
            all.extend([binding.group, binding.at, binding.buffers.len() as u32]);
            all.extend(binding.buffers.iter().map(|&b| b as u32));
        }
        Ok(all)
    }
}

/// Five numbers for each pass: the kernel, 1 if the card knows how many teams of workers it needs,
/// their number or the place where it is, the turn, and the round.
fn pass_words(passes: &[Pass]) -> Vec<u32> {
    let words = |pass: &Pass| {
        let (call, number) = match pass.work {
            Work::Teams(teams) => (0, teams),
            Work::Call(place) => (1, place),
        };
        let [kernel, turn, round] = [pass.kernel, pass.turn, pass.round].map(|x| x as u32);
        [kernel, call, number, turn, round]
    };
    passes.iter().flat_map(words).collect()
}

/// For each write the buffer, the first word that changes, how many of them, and the new ones.
fn write_words(writes: Vec<Write>) -> Vec<u32> {
    let mut all = Vec::new();
    for write in writes {
        all.extend([write.buffer, write.at, write.words.len()].map(|x| x as u32));
        all.extend(write.words);
    }
    all
}
