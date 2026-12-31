//! One picture, pass by pass.

use std::collections::HashMap;

use super::batches::{ball_bounds, Batch, Caster, InstanceData};
use super::gpu::Stream;
use super::lens::Lens;
use super::math::{length, sub};
use super::meshes::Mesh;
use super::passes::{color, fixed_depth, fresh_depth, kept_depth, screen_pass};
use super::renderer::{shadow_atlas, Cast, Groups, StudioRenderer};
use super::shadows::ShadowPlan;
use super::targets::{Extras, Targets};
use super::textures::Textures;
use super::types::{Frame, FrameReport, MeshId, OverlayVertex, Particle, Shading, Volume};
use super::uniforms::{shows_sky, FinishData, OverlayData, SceneData, ViewData, MAX_LIGHTS};
use super::volumes::MOST;
use crate::error::RenderError;

/// Share of the wider level when the levels of the glow are put together again.
const GLOW_SPREAD: f64 = 0.62;
/// How often the surface of liquids is smoothed.
const FLUID_ROUNDS: usize = 2;

impl StudioRenderer {
    /// Draws a picture, and shows it on the canvas if there is one.
    ///
    /// # Errors
    /// Fails if the graphics device was lost. A canvas that changed its size is not an error.
    pub fn draw(&mut self, frame: &Frame<'_>) -> Result<FrameReport, RenderError> {
        self.draw_under(frame, |_, _| {})
    }

    /// Like [`Self::draw`]. Before the picture is shown, `cover` can draw on top of it. Its colors
    /// are sRGB, and its format is [`PICTURE`](super::PICTURE).
    ///
    /// # Errors
    /// Fails if the graphics device was lost.
    pub fn draw_under(
        &mut self,
        frame: &Frame<'_>,
        cover: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView),
    ) -> Result<FrameReport, RenderError> {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        self.gpu.check()?;
        let [width, height] = self.size;
        if width == 0 || height == 0 {
            return Ok(FrameReport::default());
        }
        let settings = &frame.settings;
        let lens = Lens::new(&frame.eye, width as f32, height as f32);
        let samples = if settings.samples >= 4 && self.gpu.smooth {
            4
        } else {
            1
        };

        self.plan
            .place(frame.instances, &self.meshes, &lens, settings.shading);
        let data = !self.plan.lit;
        self.plan.sort(frame.instances, frame.selected);
        let clear_from = self.sort_balls(frame.particles, &lens);
        let shadows = self.plan_shadows(frame, &lens, data);

        let extras = Extras {
            sharp: settings.fxaa,
            geometry: self.plan.borders
                || (settings.occlusion > 0.0 && !data)
                || !frame.fluid.is_empty()
                || !frame.volumes.is_empty(),
            occlusion: settings.occlusion > 0.0 && !data,
            glow: settings.bloom > 0.0 && !data,
            mask: !self.plan.selected.is_empty(),
            behind: (self.plan.bends && !data) || !frame.fluid.is_empty(),
            fluid: match (frame.fluid.is_empty(), settings.fluid_detail) {
                (true, _) => 0,
                (false, 2..) => 1,
                (false, _) => 2,
            },
        };
        self.provide_targets(samples, extras);
        self.prepare_scene(samples, frame);
        if settings.wireframe {
            for batch in self.plan.solid.iter().chain(&self.plan.glass) {
                if let Some(mesh) = self.meshes.get_mut(&batch.mesh) {
                    mesh.make_edges(&self.gpu);
                }
            }
        }
        for batch in [&self.plan.solid, &self.plan.decals, &self.plan.glass]
            .into_iter()
            .flatten()
        {
            self.textures
                .prepare(&self.gpu, &self.layouts.maps, &batch.maps);
        }
        self.write_data(frame, &lens, &shadows, extras);

        let texture = match &self.screen {
            Some(screen) => screen.next(&self.gpu)?,
            None => None,
        };
        if let Some(timer) = &mut self.timer {
            timer.start(&self.gpu);
        }
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("studio"),
            });
        let report = self.encode(&mut encoder, frame, &shadows, extras, clear_from);
        if let Some(targets) = &self.targets {
            cover(&mut encoder, &targets.picture.view);
        }
        if let (Some(texture), Some(show), Some(group)) =
            (&texture, &self.finish.show, &self.groups.show)
        {
            let view = texture.texture.create_view(&Default::default());
            screen_pass(&mut encoder, &view, show, group);
        }
        if let Some(timer) = &self.timer {
            timer.resolve(&mut encoder);
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.old_shadows = false;
        if let Some(timer) = &mut self.timer {
            timer.finish();
        }
        if let Some(texture) = texture {
            texture.present();
        }
        Ok(FrameReport {
            draw_calls: report.calls,
            triangles: report.triangles,
            gpu_bytes: self.gpu.memory.bytes(),
            gpu_ms: self.timer.as_ref().and_then(super::timer::Timer::latest),
        })
    }

    /// Puts clear balls after the others, from far to near. Returns the number of the first one.
    fn sort_balls(&mut self, balls: &[Particle], lens: &Lens) -> u32 {
        self.sorted_balls.clear();
        let clear = |ball: &&Particle| ball.color[3] < 0.999;
        if balls.iter().any(|ball| clear(&ball)) {
            self.sorted_balls
                .extend(balls.iter().filter(|ball| !clear(ball)));
            let first = self.sorted_balls.len();
            self.sorted_balls.extend(balls.iter().filter(clear));
            let distance = |ball: &Particle| {
                super::math::dot(super::math::sub(ball.center, lens.position), lens.forward)
            };
            self.sorted_balls[first..].sort_by(|a, b| distance(b).total_cmp(&distance(a)));
            first as u32
        } else {
            balls.len() as u32
        }
    }

    fn plan_shadows(&mut self, frame: &Frame<'_>, lens: &Lens, data: bool) -> ShadowPlan {
        let lights = &frame.lights[..frame.lights.len().min(MAX_LIGHTS)];
        let dark = !frame.settings.shadows
            || data
            || matches!(frame.settings.shading, Shading::Environment);
        let balls = ball_bounds(frame.particles);
        let casters = if dark {
            Default::default()
        } else {
            self.plan.shadow.with(balls)
        };
        let settings = &frame.settings;
        let key = self.environment.key.filter(|_| settings.environment > 0.0);
        let plan = ShadowPlan::new(
            lights,
            key.map(|key| key.toward_in_world(settings.environment_turn)),
            lens,
            self.plan.scene.with(balls),
            casters,
            self.gpu.max_side,
        );
        for (index, tile) in plan.tiles.iter().enumerate() {
            if let Some(tile) = tile {
                self.plan.sort_casters(frame.instances, index, &tile.lens);
                self.lamps[index]
                    .data
                    .write(&self.gpu, &ViewData::new(&tile.lens));
            } else {
                self.plan.casters[index].clear();
            }
        }
        let size = plan.atlas.map(|v| v.max(1));
        let now = &self.shadow_atlas.raw;
        if now.width() < size[0] || now.height() < size[1] {
            self.shadow_atlas = shadow_atlas(
                &self.gpu,
                [now.width().max(size[0]), now.height().max(size[1])],
            );
            self.groups.scene = None;
        }
        ShadowPlan {
            atlas: [
                self.shadow_atlas.raw.width(),
                self.shadow_atlas.raw.height(),
            ],
            ..plan
        }
    }

    fn provide_targets(&mut self, samples: u32, extras: Extras) {
        let fits = |t: &Targets| t.size == self.size && t.samples == samples;
        if !self.targets.as_ref().is_some_and(fits) {
            self.targets = None;
            self.groups = Groups::default();
        }
        let targets = self
            .targets
            .get_or_insert_with(|| Targets::new(&self.gpu, self.size, samples));
        if targets.provide(&self.gpu, extras) {
            self.groups = Groups::default();
        }
    }

    fn write_data(&mut self, frame: &Frame<'_>, lens: &Lens, shadows: &ShadowPlan, extras: Extras) {
        let gpu = &self.gpu;
        let settings = &frame.settings;
        self.view.data.write(
            gpu,
            &ViewData::of_eye(lens, settings.shading, self.pixel_ratio),
        );
        self.scene_data.write(
            gpu,
            &SceneData::new(
                settings,
                frame.lights,
                shadows,
                &self.environment,
                extras.occlusion,
                floor_fades(self.plan.fades, lens),
            ),
        );
        self.finish_data.write(
            gpu,
            &FinishData::new(settings, self.plan.borders, extras.glow, self.pixel_ratio),
        );
        self.overlay_data
            .write(gpu, &OverlayData::new(lens, settings, self.pixel_ratio));
        self.streams.instances.write(gpu, &self.plan.data);
        let cast = Some(Cast {
            atlas: shadows.atlas,
            tiles: std::array::from_fn(|i| {
                let tile = shadows.tiles[i].as_ref()?;
                Some((tile.lens.view_projection, tile.corner, tile.side))
            }),
            batches: self.plan.casters.clone(),
        });
        self.old_shadows |= self.streams.casters.write(gpu, &self.plan.cast) || self.cast != cast;
        self.cast = cast;
        let balls = if self.sorted_balls.is_empty() {
            frame.particles
        } else {
            &self.sorted_balls
        };
        self.old_shadows |= self.streams.balls.write(gpu, balls);
        self.streams.fluid.write(gpu, frame.fluid);
        self.streams.lines.write(gpu, frame.lines);
        self.streams.lines_on_top.write(gpu, frame.lines_on_top);
        self.streams
            .triangles_on_top
            .write(gpu, frame.triangles_on_top);
    }

    fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame<'_>,
        shadows: &ShadowPlan,
        extras: Extras,
        clear_from: u32,
    ) -> Count {
        let mut count = Count::default();
        let (Some(targets), Some(scene), Some(scene_group), Some(overlay_group)) = (
            &self.targets,
            &self.scene[usize::from(self.targets.as_ref().is_some_and(|t| t.samples > 1))],
            &self.groups.scene,
            &self.groups.overlay,
        ) else {
            return count;
        };
        let balls = self.balls[usize::from(targets.samples > 1)].as_ref();
        let settings = &frame.settings;
        let all_balls = frame.particles.len() as u32;
        let shapes = Shapes {
            meshes: &self.meshes,
            instances: &self.streams.instances,
            stride: size_of::<InstanceData>(),
        };
        let casters = Shapes {
            instances: &self.streams.casters,
            stride: size_of::<Caster>(),
            ..shapes
        };
        let balls_of = &self.streams.balls;
        let mut start = self.timer.as_ref().and_then(|timer| timer.first());

        if self.old_shadows && shadows.tiles.iter().any(Option::is_some) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadows"),
                depth_stencil_attachment: Some(fresh_depth(
                    &self.shadow_atlas.view,
                    wgpu::StoreOp::Store,
                )),
                timestamp_writes: start.take(),
                ..Default::default()
            });
            for (index, tile) in shadows.tiles.iter().enumerate() {
                let Some(tile) = tile else { continue };
                let side = tile.side as f32;
                let [x, y] = tile.corner.map(|v| v as f32);
                pass.set_viewport(x, y, side, side, 0.0, 1.0);
                pass.set_bind_group(0, &self.lamps[index].group, &[]);
                pass.set_pipeline(&self.shape.shadow_mesh);
                casters.draw(&mut pass, &self.plan.casters[index], None, &mut count);
                pass.set_pipeline(&self.shape.shadow_ball);
                draw_balls(&mut pass, balls_of, 0..all_balls, &mut count);
            }
        }

        if let (true, Some(geometry)) = (extras.geometry, &targets.geometry) {
            let nothing = wgpu::Color {
                r: 0.0,
                g: 0.0,
                b: 60000.0,
                a: 0.0,
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("geometry"),
                color_attachments: &[Some(color(&geometry.map.view, None, nothing))],
                depth_stencil_attachment: Some(fresh_depth(
                    &geometry.depth.view,
                    wgpu::StoreOp::Discard,
                )),
                timestamp_writes: start.take(),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.view.group, &[]);
            pass.set_pipeline(&self.shape.geometry_mesh);
            shapes.draw(&mut pass, &self.plan.solid, None, &mut count);
            pass.set_pipeline(&self.shape.geometry_ball);
            draw_balls(&mut pass, balls_of, 0..clear_from, &mut count);
        }

        self.encode_fluid_maps(encoder, frame, targets, &mut count);

        if let (true, Some([first, second]), Some([find, across, down])) =
            (extras.occlusion, &targets.occlusion, &self.groups.occlusion)
        {
            screen_pass(encoder, &first.view, &self.finish.occlusion, find);
            screen_pass(encoder, &second.view, &self.finish.blur_across, across);
            screen_pass(encoder, &first.view, &self.finish.blur_down, down);
            count.add(3, 3);
        }

        let volumes = self
            .volumes
            .as_ref()
            .filter(|_| !frame.volumes.is_empty() && self.plan.lit);
        // Passes that go on with the samples of the first one.
        let later = !self.plan.glass.is_empty() || volumes.is_some();
        let more = later || !frame.fluid.is_empty();
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("light"),
                color_attachments: &if more {
                    [
                        Some(targets.light.attach_first()),
                        Some(targets.coverage.attach_first()),
                    ]
                } else {
                    [
                        Some(targets.light.attach()),
                        Some(targets.coverage.attach()),
                    ]
                },
                depth_stencil_attachment: Some(fresh_depth(
                    &targets.depth.view,
                    wgpu::StoreOp::Store,
                )),
                timestamp_writes: start.take(),
                ..Default::default()
            });
            pass.set_bind_group(0, scene_group, &[]);
            let maps = Some(&self.textures);
            pass.set_pipeline(&scene.mesh);
            shapes.draw(&mut pass, &self.plan.solid, maps, &mut count);
            if let Some(balls) = balls {
                pass.set_pipeline(&balls.solid);
                draw_balls(&mut pass, balls_of, 0..clear_from, &mut count);
            }
            if shows_sky(settings) {
                pass.set_pipeline(&scene.background);
                pass.draw(0..3, 0..1);
                count.add(1, 1);
            }
            pass.set_pipeline(&scene.decal);
            shapes.draw(&mut pass, &self.plan.decals, maps, &mut count);
            if let Some(balls) = balls {
                pass.set_pipeline(&balls.clear);
                draw_balls(&mut pass, balls_of, clear_from..all_balls, &mut count);
            }
        }

        // What bends light needs the picture behind it, so each of these starts with a copy.
        let copy_behind = |encoder: &mut wgpu::CommandEncoder| {
            if let Some(behind) = &targets.behind {
                encoder.copy_texture_to_texture(
                    targets.light.mean.raw.as_image_copy(),
                    behind.raw.as_image_copy(),
                    behind.raw.size(),
                );
            }
        };
        if let (false, Some(fluid), Some([.., maps])) =
            (frame.fluid.is_empty(), &self.fluid, &self.groups.fluid)
        {
            copy_behind(encoder);
            let depth = kept_depth(&targets.depth.view);
            let mut pass = again(encoder, targets, "liquid", depth, later);
            pass.set_bind_group(0, scene_group, &[]);
            pass.set_bind_group(1, maps, &[]);
            pass.set_pipeline(&fluid.light);
            pass.draw(0..3, 0..1);
            count.add(1, 1);
        }
        if !self.plan.glass.is_empty() || volumes.is_some() {
            if self.plan.bends {
                copy_behind(encoder);
            }
            let depth = fixed_depth(&targets.depth.view);
            let mut pass = again(encoder, targets, "glass", depth, false);
            pass.set_bind_group(0, scene_group, &[]);
            for batch in &self.plan.glass {
                for pipeline in [&scene.glass_back, &scene.glass_front] {
                    pass.set_pipeline(pipeline);
                    shapes.draw(
                        &mut pass,
                        std::slice::from_ref(batch),
                        Some(&self.textures),
                        &mut count,
                    );
                }
            }
            if let Some(volumes) = volumes {
                pass.set_pipeline(&volumes.pipeline);
                for index in far_to_near(frame.volumes, frame.eye.position) {
                    pass.set_bind_group(1, volumes.group(index), &[]);
                    pass.draw(0..36, 0..1);
                    count.add(1, 12);
                }
            }
        }

        if extras.glow {
            self.encode_glow(encoder, targets, &mut count);
        }

        if let (true, Some(mask)) = (extras.mask, &targets.mask) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("silhouettes"),
                color_attachments: &[Some(mask.attach())],
                depth_stencil_attachment: Some(fixed_depth(&targets.depth.view)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.view.group, &[]);
            for pipeline in [&scene.mask_whole, &scene.mask_seen] {
                pass.set_pipeline(pipeline);
                shapes.draw(&mut pass, &self.plan.selected, None, &mut count);
            }
        }

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("overlay"),
                color_attachments: &[Some(targets.overlay.attach())],
                depth_stencil_attachment: Some(fixed_depth(&targets.depth.view)),
                ..Default::default()
            });
            if settings.wireframe {
                pass.set_bind_group(0, &self.view.group, &[]);
                pass.set_pipeline(&scene.wire);
                shapes.draw_edges(&mut pass, &self.plan.solid, &mut count);
                shapes.draw_edges(&mut pass, &self.plan.glass, &mut count);
            }
            pass.set_bind_group(0, overlay_group, &[]);
            if settings.grid {
                pass.set_pipeline(&scene.grid);
                pass.draw(0..6, 0..1);
                count.add(1, 2);
            }
            pass.set_pipeline(&scene.line);
            draw_lines(&mut pass, &self.streams.lines, frame.lines, &mut count);
            if extras.mask {
                pass.set_pipeline(&scene.outline);
                pass.draw(0..3, 0..1);
                count.add(1, 1);
            }
            let corners = frame.triangles_on_top.len() as u32 / 3 * 3;
            if let (true, Some(buffer)) = (corners > 0, self.streams.triangles_on_top.from(0)) {
                pass.set_pipeline(&scene.flat_on_top);
                pass.set_vertex_buffer(0, buffer);
                pass.draw(0..corners, 0..1);
                count.add(1, corners / 3);
            }
            pass.set_pipeline(&scene.line_on_top);
            draw_lines(
                &mut pass,
                &self.streams.lines_on_top,
                frame.lines_on_top,
                &mut count,
            );
        }

        let sharp = targets.sharp.as_ref().filter(|_| extras.sharp);
        if let Some(group) = &self.groups.compose {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("compose"),
                color_attachments: &[Some(color(
                    &sharp.unwrap_or(&targets.picture).view,
                    None,
                    wgpu::Color::BLACK,
                ))],
                timestamp_writes: self.timer.as_ref().and_then(|timer| timer.last()),
                ..Default::default()
            });
            pass.set_pipeline(&self.finish.compose);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
            count.add(1, 1);
        }
        if let (Some(_), Some(group)) = (sharp, &self.groups.smooth) {
            screen_pass(encoder, &targets.picture.view, &self.finish.smooth, group);
            count.add(1, 1);
        }
        count
    }

    /// Finds the surface of the liquids and smooths it.
    fn encode_fluid_maps(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame<'_>,
        targets: &Targets,
        count: &mut Count,
    ) {
        let (false, Some(fluid), Some(maps), Some([across, down, _])) = (
            frame.fluid.is_empty(),
            &self.fluid,
            &targets.fluid,
            &self.groups.fluid,
        ) else {
            return;
        };
        let all = 0..frame.fluid.len() as u32;
        let clear = wgpu::Color::TRANSPARENT;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("front of the liquid"),
                color_attachments: &[Some(color(&maps.front[0].view, None, clear))],
                depth_stencil_attachment: Some(fresh_depth(
                    &maps.depth.view,
                    wgpu::StoreOp::Discard,
                )),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.view.group, &[]);
            pass.set_pipeline(&fluid.front);
            draw_balls(&mut pass, &self.streams.fluid, all.clone(), count);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("inside of the liquid"),
                color_attachments: &[Some(color(&maps.inside.view, None, clear))],
                ..Default::default()
            });
            pass.set_bind_group(0, &self.view.group, &[]);
            pass.set_pipeline(&fluid.inside);
            draw_balls(&mut pass, &self.streams.fluid, all, count);
        }
        for _ in 0..FLUID_ROUNDS {
            screen_pass(encoder, &maps.front[1].view, &fluid.across, across);
            screen_pass(encoder, &maps.front[0].view, &fluid.down, down);
            count.add(2, 2);
        }
    }

    fn encode_glow(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        targets: &Targets,
        count: &mut Count,
    ) {
        let Some(glow) = &targets.glow else {
            return;
        };
        for (i, (level, group)) in glow.levels.iter().zip(&self.groups.glow_down).enumerate() {
            let pipeline = if i == 0 {
                &self.finish.glow_start
            } else {
                &self.finish.glow_down
            };
            screen_pass(encoder, level, pipeline, group);
            count.add(1, 1);
        }
        for (level, group) in glow.levels.iter().zip(&self.groups.glow_up).rev() {
            let mut attachment = color(level, None, wgpu::Color::BLACK);
            attachment.ops.load = wgpu::LoadOp::Load;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glow"),
                color_attachments: &[Some(attachment)],
                ..Default::default()
            });
            pass.set_pipeline(&self.finish.glow_up);
            pass.set_blend_constant(wgpu::Color {
                r: GLOW_SPREAD,
                g: GLOW_SPREAD,
                b: GLOW_SPREAD,
                a: GLOW_SPREAD,
            });
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
            count.add(1, 1);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Count {
    calls: u32,
    triangles: u32,
}

impl Count {
    fn add(&mut self, calls: u32, triangles: u32) {
        self.calls += calls;
        self.triangles = self.triangles.saturating_add(triangles);
    }
}

#[derive(Clone, Copy)]
struct Shapes<'a> {
    meshes: &'a HashMap<MeshId, Mesh>,
    instances: &'a Stream,
    /// Bytes of an instance.
    stride: usize,
}

impl Shapes<'_> {
    /// Sets the buffers of a batch, and its maps if the pipeline reads them.
    fn mesh_of(&self, pass: &mut wgpu::RenderPass<'_>, batch: &Batch) -> Option<&Mesh> {
        let mesh = self.meshes.get(&batch.mesh)?;
        // An offset instead of a first instance, which WebGL2 does not know.
        let offset = u64::from(batch.first) * self.stride as u64;
        pass.set_vertex_buffer(0, mesh.vertices.raw.slice(..));
        pass.set_vertex_buffer(1, self.instances.from(offset)?);
        Some(mesh)
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        batches: &[Batch],
        textures: Option<&Textures>,
        count: &mut Count,
    ) {
        for batch in batches {
            let Some(mesh) = self.mesh_of(pass, batch) else {
                continue;
            };
            if let Some(textures) = textures {
                let Some(group) = textures.group(&batch.maps) else {
                    continue;
                };
                pass.set_bind_group(1, group, &[]);
            }
            pass.set_index_buffer(mesh.indices.raw.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, 0..batch.count);
            count.add(1, mesh.index_count / 3 * batch.count);
        }
    }

    fn draw_edges(&self, pass: &mut wgpu::RenderPass<'_>, batches: &[Batch], count: &mut Count) {
        for batch in batches {
            let Some(mesh) = self.mesh_of(pass, batch) else {
                continue;
            };
            if let Some((edges, corners)) = &mesh.edges {
                pass.set_index_buffer(edges.raw.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..*corners, 0, 0..batch.count);
                count.add(1, 0);
            }
        }
    }
}

fn draw_balls(
    pass: &mut wgpu::RenderPass<'_>,
    balls: &Stream,
    range: std::ops::Range<u32>,
    count: &mut Count,
) {
    let offset = u64::from(range.start) * size_of::<Particle>() as u64;
    if let (false, Some(buffer)) = (range.is_empty(), balls.from(offset)) {
        pass.set_vertex_buffer(0, buffer);
        pass.draw(0..6, 0..range.end - range.start);
        count.add(1, 2 * (range.end - range.start));
    }
}

/// A pass that draws over the light so far. `more` keeps the samples for another one.
fn again<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    targets: &Targets,
    label: &str,
    depth: wgpu::RenderPassDepthStencilAttachment<'_>,
    more: bool,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[
            Some(targets.light.attach_again(more)),
            Some(targets.coverage.attach_again(more)),
        ],
        depth_stencil_attachment: Some(depth),
        ..Default::default()
    })
}

/// The volumes that are drawn, the last ones in front of the others.
fn far_to_near(volumes: &[Volume], eye: [f32; 3]) -> Vec<usize> {
    let away = |index: &usize| length(sub(volumes[*index].center, eye));
    let mut order: Vec<usize> = (0..volumes.len().min(MOST)).collect();
    order.sort_by(|a, b| away(b).total_cmp(&away(a)));
    order
}

/// Where an endless floor begins to fade, and where it is gone. An eye far away sees more of it.
fn floor_fades(fades: f32, lens: &Lens) -> [f32; 2] {
    let start = fades.max(2.5 * lens.focus).min(0.2 * lens.far);
    [start, (4.0 * start).min(0.95 * lens.far)]
}

fn draw_lines(
    pass: &mut wgpu::RenderPass<'_>,
    stream: &Stream,
    ends: &[OverlayVertex],
    count: &mut Count,
) {
    let lines = ends.len() as u32 / 2;
    if let (true, Some(buffer)) = (lines > 0, stream.from(0)) {
        pass.set_vertex_buffer(0, buffer);
        pass.draw(0..6, 0..lines);
        count.add(1, 2 * lines);
    }
}
