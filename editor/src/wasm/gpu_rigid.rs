//! WebGPU runner bindings for the live 3D desk.

use super::Studio;
use physics::gpu::{Buffer, GpuRigid, Kernel, Pass, Plan, Role, Work};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct StudioRigid {
    world: GpuRigid,
    stamp: (u64, u64),
}

#[wasm_bindgen]
impl Studio {
    #[wasm_bindgen(js_name = gpuRigid)]
    pub fn gpu_rigid(&self) -> Result<StudioRigid, String> {
        let mut studio = self.inner.borrow_mut();
        let solid = &studio.gpu_desk()?.space;
        Ok(StudioRigid {
            world: solid.gpu_world()?,
            stamp: solid.gpu_stamp(),
        })
    }

    #[wasm_bindgen(js_name = gpuDue)]
    pub fn gpu_due(&self, ms: f32) -> Result<bool, String> {
        self.inner.borrow_mut().gpu_desk()?.gpu_due(ms)
    }

    #[wasm_bindgen(js_name = gpuAccept)]
    pub fn gpu_accept(
        &self,
        lab: &mut StudioRigid,
        data: &[f32],
        found: &[u32],
    ) -> Result<u32, String> {
        let mut studio = self.inner.borrow_mut();
        let desk = studio.gpu_desk()?;
        desk.gpu_due(0.)?;
        desk.space.check_gpu(lab.stamp, data)?;
        desk.gpu_step(|solid| solid.apply_gpu(data));
        lab.stamp = desk.space.gpu_stamp();
        Ok(lab.world.learn(found, lab.world.steps()).contacts)
    }
}

#[wasm_bindgen]
impl StudioRigid {
    pub fn plan(&mut self) -> StudioPlan {
        StudioPlan(self.world.take_plan())
    }

    pub fn step(&mut self) -> Vec<u32> {
        pass_words(&self.world.step())
    }

    pub fn writes(&self) -> Vec<u32> {
        Vec::new()
    }

    pub fn results(&self) -> Vec<usize> {
        let [bodies, _, found] = self.world.results();
        vec![bodies, found]
    }
}

/// The buffers and the kernels of a simulation, which a page creates on the card.
#[wasm_bindgen]
pub struct StudioPlan(Plan);

impl StudioPlan {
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
impl StudioPlan {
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
