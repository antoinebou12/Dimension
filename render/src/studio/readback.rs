//! Copies the picture back from the graphics card.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use super::gpu::Gpu;
use crate::error::RenderError;

/// A picture that was read back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Four bytes per pixel, in rows from the top.
    pub rgba: Vec<u8>,
}

/// Waits for the pixels. It does not borrow the renderer, which can draw in the meantime.
pub struct Reading {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    width: u32,
    height: u32,
    row: usize,
    done: Arc<Mutex<Option<Result<(), String>>>>,
}

impl Reading {
    pub(super) fn new(gpu: &Gpu, texture: &wgpu::Texture) -> Self {
        let (width, height) = (texture.width(), texture.height());
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture to read"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        gpu.queue.submit([encoder.finish()]);
        let done = Arc::new(Mutex::new(None));
        let note = Arc::clone(&done);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                if let Ok(mut note) = note.lock() {
                    *note = Some(result.map_err(|e| e.to_string()));
                }
            });
        Self {
            device: gpu.device.clone(),
            buffer,
            width,
            height,
            row: row as usize,
            done,
        }
    }

    fn take(&self) -> Picture {
        let bytes = self.buffer.slice(..).get_mapped_range();
        let rgba = bytes
            .chunks_exact(self.row)
            .flat_map(|row| &row[..self.width as usize * 4])
            .copied()
            .collect();
        Picture {
            width: self.width,
            height: self.height,
            rgba,
        }
    }
}

impl Future for Reading {
    type Output = Result<Picture, RenderError>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let wait = if cfg!(target_arch = "wasm32") {
            wgpu::PollType::Poll
        } else {
            wgpu::PollType::wait_indefinitely()
        };
        if let Err(e) = self.device.poll(wait) {
            return Poll::Ready(Err(RenderError::Readback(e.to_string())));
        }
        let done = self.done.lock().ok().and_then(|mut done| done.take());
        match done {
            Some(Ok(())) => Poll::Ready(Ok(self.take())),
            Some(Err(message)) => Poll::Ready(Err(RenderError::Readback(message))),
            None => {
                wake_soon(context);
                Poll::Pending
            }
        }
    }
}

/// The browser finishes work of the graphics card only between two tasks, so ask again in a new one.
#[cfg(target_arch = "wasm32")]
fn wake_soon(context: &Context<'_>) {
    use wasm_bindgen::{closure::Closure, JsCast};
    let waker = context.waker().clone();
    let callback = Closure::once_into_js(move || waker.wake());
    let asked = web_sys::window().map(|window| {
        window.set_timeout_with_callback_and_timeout_and_arguments_0(callback.unchecked_ref(), 4)
    });
    if !matches!(asked, Some(Ok(_))) {
        context.waker().wake_by_ref();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn wake_soon(context: &Context<'_>) {
    context.waker().wake_by_ref();
}
