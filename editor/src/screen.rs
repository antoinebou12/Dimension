//! Uploads what a space draws to the graphics card, once per key, and draws it.

use crate::clock;
use crate::space::{Drawing, Image, Sky};
use parse::json::{Value, json};
use render::studio::{
    Eye, Frame, FrameReport, Instance, MeshId, StudioRenderer, TextureId, ViewSettings,
};
use std::collections::{HashMap, HashSet};

struct Upload {
    mesh: MeshId,
    /// The object that uses it. Its next mesh takes over the place on the card.
    object: u32,
}

pub struct Screen {
    renderer: StudioRenderer,
    meshes: HashMap<u64, Upload>,
    /// By key, and whether the colors are sRGB.
    textures: HashMap<(u64, bool), TextureId>,
    /// The sky that gives the light, the one in mirrors, and the width of the one in the background.
    sky: Option<u64>,
    sharp: Option<u64>,
    backdrop: usize,
    report: FrameReport,
    ms: f32,
}

impl Screen {
    pub fn new(renderer: StudioRenderer) -> Self {
        Self {
            renderer,
            meshes: HashMap::new(),
            textures: HashMap::new(),
            sky: None,
            sharp: None,
            backdrop: 0,
            report: FrameReport::default(),
            ms: 0.0,
        }
    }

    pub fn renderer(&self) -> &StudioRenderer {
        &self.renderer
    }

    /// Size in CSS pixels, and pixels of the screen per CSS pixel.
    pub fn resize(&mut self, [width, height, scale]: [f32; 3]) {
        let pixels = |side: f32| (side * scale).round().max(1.0) as u32;
        self.renderer.resize(pixels(width), pixels(height));
        self.renderer.set_pixel_ratio(scale);
    }

    /// Removes everything, because the keys of the other space mean other things.
    pub fn clear(&mut self) {
        for (_, upload) in self.meshes.drain() {
            self.renderer.remove_mesh(upload.mesh);
        }
        for (_, texture) in self.textures.drain() {
            self.renderer.remove_texture(texture);
        }
        self.sky = None;
    }

    pub fn show(
        &mut self,
        drawing: &Drawing,
        eye: Eye,
        settings: ViewSettings,
        sky: &Sky,
        selected: &[u32],
    ) -> Result<(), String> {
        let start = clock::now();
        if self.sky != Some(sky.key) && !sky.rgb.is_empty() {
            self.renderer.set_sky(sky.width, sky.height, &sky.rgb);
            self.sky = Some(sky.key);
            (self.sharp, self.backdrop) = (None, 0);
        }
        if let Some(sharp) = &sky.sharp
            && self.sharp != Some(sharp.key)
        {
            self.renderer
                .sharpen_sky(sharp.width, sharp.height, &sharp.rgb);
            self.sharp = Some(sharp.key);
        }
        if let Some(backdrop) = &sky.backdrop
            && self.backdrop != backdrop.width
        {
            self.renderer.set_backdrop(backdrop);
            self.backdrop = backdrop.width;
        }
        self.upload_meshes(drawing);
        self.drop_textures(drawing);
        let mut instances = Vec::with_capacity(drawing.items.len());
        for item in &drawing.items {
            let mut material = item.material;
            material.base_map = self.texture(item.base_map.as_ref(), true);
            material.normal_map = self.texture(item.normal_map.as_ref(), false);
            material.orm_map = self.texture(item.orm_map.as_ref(), false);
            instances.push(Instance {
                id: item.id,
                mesh: self.meshes[&item.key].mesh,
                transform: item.transform,
                material,
                tint: item.tint,
                casts_shadow: item.casts_shadow,
                decal: item.decal,
            });
        }
        let frame = Frame {
            eye,
            settings,
            instances: &instances,
            lights: &drawing.lights,
            particles: &drawing.particles,
            fluid: &drawing.fluid,
            volumes: &drawing.volumes,
            lines: &drawing.lines,
            lines_on_top: &drawing.lines_on_top,
            triangles_on_top: &drawing.triangles_on_top,
            selected,
        };
        self.report = self.renderer.draw(&frame).map_err(|e| e.to_string())?;
        self.ms += ((clock::now() - start) as f32 - self.ms) * 0.1;
        Ok(())
    }

    /// Like [`Self::show`] for a second picture, which the numbers leave out.
    pub fn glance(
        &mut self,
        drawing: &Drawing,
        eye: Eye,
        settings: ViewSettings,
        sky: &Sky,
    ) -> Result<(), String> {
        let kept = (self.report, self.ms);
        let result = self.show(drawing, eye, settings, sky, &[]);
        (self.report, self.ms) = kept;
        result
    }

    fn upload_meshes(&mut self, drawing: &Drawing) {
        let used: HashSet<u64> = drawing.items.iter().map(|item| item.key).collect();
        let old = self.meshes.extract_if(|key, _| !used.contains(key));
        let mut free: HashMap<u32, MeshId> = HashMap::new();
        for (_, upload) in old {
            if let Some(second) = free.insert(upload.object, upload.mesh) {
                self.renderer.remove_mesh(second);
            }
        }
        for item in &drawing.items {
            if self.meshes.contains_key(&item.key) {
                continue;
            }
            let mesh = if let Some(mesh) = free.remove(&item.id) {
                self.renderer.update_mesh(mesh, &item.mesh);
                mesh
            } else {
                self.renderer.add_mesh(&item.mesh)
            };
            let object = item.id;
            self.meshes.insert(item.key, Upload { mesh, object });
        }
        for mesh in free.into_values() {
            self.renderer.remove_mesh(mesh);
        }
    }

    fn drop_textures(&mut self, drawing: &Drawing) {
        let used: HashSet<(u64, bool)> = (drawing.items.iter())
            .flat_map(|item| {
                [
                    item.base_map.as_ref().map(|image| (image.key, true)),
                    item.normal_map.as_ref().map(|image| (image.key, false)),
                    item.orm_map.as_ref().map(|image| (image.key, false)),
                ]
            })
            .flatten()
            .collect();
        for (_, texture) in self.textures.extract_if(|key, _| !used.contains(key)) {
            self.renderer.remove_texture(texture);
        }
    }

    fn texture(&mut self, image: Option<&Image>, srgb: bool) -> Option<TextureId> {
        let image = image?;
        let texture = &image.texture;
        let renderer = &mut self.renderer;
        let upload = || renderer.add_texture(texture.width, texture.height, &texture.rgba, srgb);
        Some(
            *self
                .textures
                .entry((image.key, srgb))
                .or_insert_with(upload),
        )
    }

    pub fn stats(&self) -> Value {
        json!({
            "backend": self.renderer.backend(),
            "adapter": self.renderer.adapter(),
            "ms": self.report.gpu_ms,
            "draw_calls": self.report.draw_calls,
            "triangles": self.report.triangles,
            "bytes": self.report.gpu_bytes,
        })
    }

    /// Time for uploading and drawing one picture, without the work of the graphics card.
    pub fn ms(&self) -> f32 {
        self.ms
    }
}
