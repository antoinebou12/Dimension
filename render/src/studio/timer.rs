//! Time on the graphics card. Results arrive some pictures later, so nothing waits for them.

use std::sync::{Arc, Mutex};

use wgpu::BufferUsages;

use super::gpu::Gpu;

const SLOTS: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Free,
    Waiting,
    Ready,
}

struct Slot {
    buffer: wgpu::Buffer,
    state: Arc<Mutex<State>>,
}

pub(super) struct Timer {
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    slots: Vec<Slot>,
    current: Option<usize>,
    latest: Option<f32>,
}

impl Timer {
    /// `None` if the graphics card cannot measure.
    pub fn new(gpu: &Gpu) -> Option<Self> {
        if !gpu.timestamps {
            return None;
        }
        let buffer = |label, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("time"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolved: buffer("time", BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC),
            slots: (0..SLOTS)
                .map(|_| Slot {
                    buffer: buffer(
                        "time to read",
                        BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                    ),
                    state: Arc::new(Mutex::new(State::Free)),
                })
                .collect(),
            current: None,
            latest: None,
        })
    }

    /// Collects finished results, and measures this picture if a buffer is free.
    pub fn start(&mut self, gpu: &Gpu) {
        self.current = None;
        for (index, slot) in self.slots.iter().enumerate() {
            let Ok(mut state) = slot.state.lock() else {
                continue;
            };
            if *state == State::Ready {
                {
                    let bytes = slot.buffer.slice(..).get_mapped_range();
                    let time = |i| {
                        bytes
                            .as_chunks()
                            .0
                            .get(i)
                            .map_or(0, |b| u64::from_ne_bytes(*b))
                    };
                    let ticks = time(1).saturating_sub(time(0));
                    let ms = ticks as f64 * f64::from(gpu.queue.get_timestamp_period()) * 1e-6;
                    // A card that changes its clock can report nonsense.
                    if (0.0..10_000.0).contains(&ms) && ticks > 0 {
                        self.latest = Some(ms as f32);
                    }
                }
                slot.buffer.unmap();
                *state = State::Free;
            }
            if *state == State::Free {
                self.current = Some(index);
            }
        }
    }

    /// For the first pass of a picture.
    pub fn first(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.writes(Some(0), None)
    }

    /// For the last pass of a picture.
    pub fn last(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.writes(None, Some(1))
    }

    fn writes(
        &self,
        begin: Option<u32>,
        end: Option<u32>,
    ) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.current.map(|_| wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: begin,
            end_of_pass_write_index: end,
        })
    }

    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(current) = self.current {
            encoder.resolve_query_set(&self.queries, 0..2, &self.resolved, 0);
            encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.slots[current].buffer, 0, 16);
        }
    }

    /// Asks for the result after the picture was submitted.
    pub fn finish(&mut self) {
        let Some(current) = self.current.take() else {
            return;
        };
        let slot = &self.slots[current];
        if let Ok(mut state) = slot.state.lock() {
            *state = State::Waiting;
        }
        let state = Arc::clone(&slot.state);
        slot.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                // After a failure wgpu still counts the buffer as mapped, so its slot stays out of use.
                if let (Ok(()), Ok(mut state)) = (result, state.lock()) {
                    *state = State::Ready;
                }
            });
    }

    pub fn latest(&self) -> Option<f32> {
        self.latest
    }
}
