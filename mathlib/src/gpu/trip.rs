//! A trip to the graphics card and back, with a clock at each stop.

use super::context::GpuContext;
use super::{GPU_CONTEXT, MAX_DOT_LENGTH, oneshot};

/// Numbers that one group of the shader for adding takes: 256 workers with 4 numbers each.
const NUMBERS_PER_GROUP: u32 = 1024;

/// What a trip brought back, and how long each part took, in the unit of the clock.
#[derive(Clone, Debug)]
pub struct Trip {
    /// The result.
    pub numbers: Vec<f32>,
    /// Until both vectors were on the card.
    pub there: f64,
    /// Until the card had done all rounds.
    pub work: f64,
    /// Until the result was back.
    pub back: f64,
}

/// What a trip needs of the context, so that nothing stays borrowed while it waits.
struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
}

impl Card {
    fn new() -> Option<Self> {
        let take = |context: &GpuContext| Self {
            device: context.device.clone(),
            queue: context.queue.clone(),
            pipeline: context.add_vec4_pipeline.clone(),
            layout: context.add_bind_group_layout.clone(),
        };
        #[cfg(not(target_arch = "wasm32"))]
        return GPU_CONTEXT.get().map(take);
        #[cfg(target_arch = "wasm32")]
        GPU_CONTEXT.with(|context| context.borrow().as_ref().map(take))
    }

    fn buffer(&self, bytes: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("trip"),
            size: bytes,
            usage,
            mapped_at_creation: false,
        })
    }

    /// Lets the driver call back. On the web, this happens by itself.
    fn poll(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = self.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        });
    }

    /// Waits until the card has done everything so far.
    async fn finish(&self) -> Option<()> {
        let (sender, receiver) = oneshot::channel();
        self.queue.on_submitted_work_done(move || {
            let _ = sender.send(());
        });
        self.poll();
        receiver.await.ok()
    }

    /// The buffers of one round: numbers, what is added to them, where they go, and the length.
    fn round(&self, buffers: [&wgpu::Buffer; 4]) -> wgpu::BindGroup {
        let entries = [0, 1, 2, 3].map(|i| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: buffers[i].as_entire_binding(),
        });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("trip"),
            layout: &self.layout,
            entries: &entries,
        })
    }
}

fn bytes_of(numbers: &[f32]) -> &[u8] {
    // SAFETY: Same memory and lifetime, and `f32` has no gaps.
    unsafe { std::slice::from_raw_parts(numbers.as_ptr().cast(), size_of_val(numbers)) }
}

/// Copies `start` and `step` to the graphics card, adds `step` there `rounds` times, and copies the
/// result back. This uses the same shader as [`try_add_f32_async`](super::try_add_f32_async).
///
/// With `stops`, it waits after each part and reads `clock`. The waiting takes a little time as well.
/// Without them, it waits only once at the end, and `back` holds the time of the whole trip.
///
/// Returns `None` if the card is not ready, or if the lengths differ, are zero or too large.
pub async fn add_trip(
    start: &[f32],
    step: &[f32],
    rounds: u32,
    stops: bool,
    clock: impl Fn() -> f64,
) -> Option<Trip> {
    use wgpu::BufferUsages as Usage;

    let card = Card::new()?;
    let n = start.len();
    let bytes = size_of_val(start) as u64;
    let most = card.device.limits().max_storage_buffer_binding_size;
    if n == 0 || n != step.len() || n > MAX_DOT_LENGTH || bytes > most {
        return None;
    }

    let begin = clock();
    let usage = Usage::STORAGE | Usage::COPY_DST | Usage::COPY_SRC;
    let places = [card.buffer(bytes, usage), card.buffer(bytes, usage)];
    let speeds = card.buffer(bytes, usage);
    let length = card.buffer(16, Usage::UNIFORM | Usage::COPY_DST);
    card.queue.write_buffer(&places[0], 0, bytes_of(start));
    card.queue.write_buffer(&speeds, 0, bytes_of(step));
    card.queue
        .write_buffer(&length, 0, &(n as u32).to_ne_bytes());
    if stops {
        card.queue.submit([]);
        card.finish().await?;
    }
    let arrived = clock();

    let turns = [0, 1].map(|i| card.round([&places[i], &speeds, &places[1 - i], &length]));
    let mut encoder = card
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        pass.set_pipeline(&card.pipeline);
        for i in 0..rounds as usize {
            pass.set_bind_group(0, &turns[i % 2], &[]);
            pass.dispatch_workgroups((n as u32).div_ceil(NUMBERS_PER_GROUP), 1, 1);
        }
    }
    if stops {
        card.queue.submit([encoder.finish()]);
        card.finish().await?;
        encoder = card
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    }
    let done = clock();

    let landing = card.buffer(bytes, Usage::MAP_READ | Usage::COPY_DST);
    encoder.copy_buffer_to_buffer(&places[rounds as usize % 2], 0, &landing, 0, bytes);
    card.queue.submit([encoder.finish()]);
    let (sender, receiver) = oneshot::channel();
    landing
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
    card.poll();
    receiver.await.ok()?.ok()?;
    let numbers = {
        let view = landing.slice(..).get_mapped_range().ok()?;
        let fours = view.as_chunks::<4>().0;
        fours.iter().map(|&four| f32::from_ne_bytes(four)).collect()
    };
    landing.unmap();
    let home = clock();

    // Otherwise, the browser frees them much later.
    for buffer in places.iter().chain([&speeds, &length, &landing]) {
        buffer.destroy();
    }
    let [there, work] = if stops {
        [arrived - begin, done - arrived]
    } else {
        [0.0; 2]
    };
    Some(Trip {
        numbers,
        there,
        work,
        back: home - begin - there - work,
    })
}
