//! The settings of a picture, and the picture while it is being traced.

use super::Look;
use crate::clock;
use crate::solid::document::TONE_MAPS;
use crate::viewport::camera::Camera;
use crate::viewport::math;
use algorithms::rendering::mesh_tracing::{
    Integrator, Mixing, PixelFilter, Sampler, TraceSettings, Tracer,
};
use algorithms::rendering::tone::ToneCurve;
use parse::json::{FromJson, ToJson, Value, json};
use render::studio::ToneMap;
use std::f32::consts::FRAC_PI_2;

pub const INTEGRATORS: [(&str, Integrator); 6] = [
    ("path", Integrator::Path),
    ("photons", Integrator::Photons),
    ("naive", Integrator::Naive),
    ("direct", Integrator::Direct),
    ("whitted", Integrator::Whitted),
    ("occlusion", Integrator::Occlusion),
];
pub const MIXINGS: [(&str, Mixing); 4] = [
    ("power", Mixing::Power),
    ("balance", Mixing::Balance),
    ("lights", Mixing::Lights),
    ("surfaces", Mixing::Surfaces),
];
pub const SAMPLERS: [(&str, Sampler); 3] = [
    ("sobol", Sampler::Sobol),
    ("blue_noise", Sampler::BlueNoise),
    ("random", Sampler::Random),
];
pub const FILTERS: [(&str, PixelFilter); 3] = [
    ("gaussian", PixelFilter::Gaussian),
    ("tent", PixelFilter::Tent),
    ("box", PixelFilter::Box),
];
pub const VIEWS: [(&str, (f32, f32)); 4] = [
    ("top", (0.0, FRAC_PI_2)),
    ("front", (0.0, 0.0)),
    ("right", (FRAC_PI_2, 0.0)),
    ("all", (0.65, 0.38)),
];

/// A camera for one picture, which leaves the one of the viewport alone.
#[derive(Clone, Debug, Default, ToJson, FromJson)]
#[json(default, strict)]
struct OwnCamera {
    /// Shows the whole scene from this side: `top`, `front`, `right` or `all`.
    view: Option<String>,
    eye: Option<[f32; 3]>,
    target: Option<[f32; 3]>,
    /// Height of the picture in degrees.
    fov: Option<f32>,
    /// Height of the picture in meters, for a picture without perspective.
    ortho: Option<f32>,
}

impl OwnCamera {
    fn point(&self, look: &mut Look, size: [f32; 2]) -> Result<(), String> {
        if let Some(view) = &self.view {
            let (yaw, pitch) = choose("camera.view", view, &VIEWS)?;
            let eye = Camera::facing(size, look.bounds, yaw, pitch);
            (look.position, look.target, look.up) = (eye.position, eye.target, eye.up);
            (look.height, look.orthographic) = (eye.height, false);
        }
        if self.eye.is_some() || self.target.is_some() {
            look.position = self.eye.unwrap_or(look.position);
            look.target = self.target.unwrap_or(look.target);
            let forward = math::unit(math::sub(look.target, look.position));
            let forward = forward.filter(|f| f.iter().all(|v| v.is_finite()));
            let [_, down, _] =
                forward.ok_or("offline.camera: eye and target are the same point")?;
            look.up = if down.abs() > 0.999 {
                [0.0, 0.0, -1.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            if look.orthographic {
                (look.orthographic, look.height) = (false, 0.75);
            }
        }
        if let Some(fov) = self.fov {
            within("camera.fov", fov, 1.0, 170.0)?;
            (look.orthographic, look.height) = (false, fov.to_radians());
        }
        if let Some(height) = self.ortho {
            within("camera.ortho", height, 1e-3, 1e6)?;
            (look.orthographic, look.height) = (true, height);
        }
        Ok(())
    }
}

/// Settings from the tab "Offline" of the scene, and from whoever asks for the picture.
#[derive(Clone, Debug, ToJson, FromJson)]
#[json(default)]
pub struct Options {
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    bounces: u32,
    integrator: String,
    mixing: String,
    noise: f32,
    photons: u32,
    gather: f32,
    sampler: String,
    filter: String,
    clamp: f32,
    seed: u32,
    pub denoise: bool,
    pub transparent: bool,
    pub caustics: bool,
    pub aperture: f32,
    pub focus: f32,
    /// Seconds that the shutter is open.
    pub shutter: f32,
    reach: f32,
    exposure: Option<f32>,
    tone_map: Option<String>,
    /// Left, top, width and height of the part to trace, in pixels.
    crop: Option<[u32; 4]>,
    camera: Option<OwnCamera>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            samples: 256,
            bounces: 8,
            integrator: "path".into(),
            mixing: "power".into(),
            noise: 0.0,
            photons: 0,
            gather: 0.0,
            sampler: "sobol".into(),
            filter: "gaussian".into(),
            clamp: 10.0,
            seed: 1,
            denoise: true,
            transparent: false,
            caustics: false,
            aperture: 0.0,
            focus: 0.0,
            shutter: 0.0,
            reach: 1.0,
            exposure: None,
            tone_map: None,
            crop: None,
            camera: None,
        }
    }
}

fn within(name: &str, value: f32, low: f32, high: f32) -> Result<(), String> {
    if (low..=high).contains(&value) {
        Ok(())
    } else {
        Err(format!(
            "offline.{name}: {value} is not between {low} and {high}"
        ))
    }
}

impl Options {
    pub(super) fn read(scene: &Value, own: &Value) -> Result<Self, String> {
        let mut all = scene.as_object().cloned().unwrap_or_default();
        all.extend(own.as_object().cloned().unwrap_or_default());
        let options: Self = FromJson::from_json(all.into()).map_err(|e| format!("offline: {e}"))?;
        within("width", options.width as f32, 8.0, 16_384.0)?;
        within("height", options.height as f32, 8.0, 16_384.0)?;
        within("samples", options.samples as f32, 1.0, 65536.0)?;
        within("bounces", options.bounces as f32, 0.0, 64.0)?;
        within("noise", options.noise, 0.0, 1.0)?;
        within("photons", options.photons as f32, 0.0, 1e7)?;
        within("gather", options.gather, 0.0, 1e3)?;
        within("clamp", options.clamp, 0.0, 1e6)?;
        within("aperture", options.aperture, 0.0, 10.0)?;
        within("focus", options.focus, 0.0, 1e5)?;
        within("shutter", options.shutter, 0.0, 10.0)?;
        within("reach", options.reach, 0.001, 1e4)?;
        if let Some(exposure) = options.exposure {
            within("exposure", exposure, -20.0, 20.0)?;
        }
        if let Some(view) = options.camera.as_ref().and_then(|own| own.view.as_ref()) {
            choose("camera.view", view, &VIEWS)?;
        }
        options.curve(0)?;
        options.part()?;
        options.settings()?;
        Ok(options)
    }

    pub(super) fn change(&self, look: &mut Look) -> Result<(), String> {
        if let Some(own) = &self.camera {
            own.point(look, [self.width as f32, self.height as f32])?;
        }
        look.exposure = self.exposure.unwrap_or(look.exposure);
        Ok(())
    }

    /// Left, top, width and height in pixels.
    pub fn part(&self) -> Result<[usize; 4], String> {
        let [left, top, width, height] = self.crop.unwrap_or([0, 0, self.width, self.height]);
        let fits = |start: u32, size: u32, whole: u32| {
            size > 0 && start.checked_add(size).is_some_and(|end| end <= whole)
        };
        if !fits(left, width, self.width) || !fits(top, height, self.height) {
            return Err(format!(
                "offline.crop: {left},{top},{width},{height} is not a part of {} × {} pixels",
                self.width, self.height
            ));
        }
        Ok([left, top, width, height].map(|v| v as usize))
    }

    fn curve(&self, scene: u32) -> Result<ToneCurve, String> {
        let maps = TONE_MAPS.map(|(id, _, map)| (id, map as u32));
        let map = match &self.tone_map {
            Some(name) => choose("tone_map", name, &maps)?,
            None => scene,
        };
        Ok(match map {
            x if x == ToneMap::Linear as u32 => ToneCurve::Linear,
            x if x == ToneMap::Reinhard as u32 => ToneCurve::Reinhard,
            x if x == ToneMap::Agx as u32 => ToneCurve::Agx,
            x if x == ToneMap::Neutral as u32 => ToneCurve::Neutral,
            _ => ToneCurve::Aces,
        })
    }

    pub(super) fn settings(&self) -> Result<TraceSettings, String> {
        Ok(TraceSettings {
            integrator: choose("integrator", &self.integrator, &INTEGRATORS)?,
            mixing: choose("mixing", &self.mixing, &MIXINGS)?,
            sampler: choose("sampler", &self.sampler, &SAMPLERS)?,
            filter: choose("filter", &self.filter, &FILTERS)?,
            samples: self.samples,
            bounces: self.bounces,
            noise: self.noise,
            photons: self.photons,
            gather: self.gather,
            clamp: self.clamp,
            seed: self.seed,
            reach: self.reach,
            caustics: self.caustics,
            ..TraceSettings::default()
        })
    }
}

fn choose<T: Copy>(name: &str, value: &str, all: &[(&str, T)]) -> Result<T, String> {
    let found = all
        .iter()
        .find(|(id, _)| *id == value)
        .map(|(_, choice)| *choice);
    found.ok_or_else(|| {
        let ids: Vec<&str> = all.iter().map(|(id, _)| *id).collect();
        format!(
            "offline.{name}: \"{value}\" is not one of {}",
            ids.join(", ")
        )
    })
}

/// A picture that is being traced.
pub struct Job {
    pub tracer: Tracer,
    exposure: f32,
    curve: ToneCurve,
    backdrop: Option<[[f32; 3]; 2]>,
    /// The first row of the part, and the height of the whole picture.
    rows: [usize; 2],
    options: Options,
    done: bool,
    ms: f64,
    /// Object of each material.
    ids: Vec<u32>,
}

impl Job {
    pub(super) fn new(
        tracer: Tracer,
        options: Options,
        look: &Look,
        backdrop: Option<[[f32; 3]; 2]>,
        ids: Vec<u32>,
        ms: f64,
    ) -> Self {
        Self {
            tracer,
            backdrop,
            exposure: look.exposure,
            curve: options.curve(look.tone_map).unwrap_or_default(),
            rows: [
                options.crop.map_or(0, |[_, top, _, _]| top as usize),
                options.height as usize,
            ],
            options,
            done: false,
            ms,
            ids,
        }
    }

    /// Leaves the picture to `count` jobs. This one takes every `count`-th tile from `index` on.
    pub fn share(&mut self, index: usize, count: usize) {
        self.tracer.share(index, count);
        (self.done, self.ms) = (false, 0.0);
    }

    /// Looks at the same scene from the place of another [`Look`].
    pub fn turn(&mut self, look: &str) -> Result<(), String> {
        let mut look: Look = parse::json::from_str(look).map_err(|e| format!("look: {e}"))?;
        self.options.change(&mut look)?;
        let camera = look.camera(&self.options);
        self.tracer.aim(&camera).map_err(|e| e.to_string())?;
        (self.done, self.ms) = (false, 0.0);
        Ok(())
    }

    pub fn sums(&self) -> Vec<f32> {
        self.tracer.sums()
    }

    /// Takes over what another job found with its [`share`](Self::share).
    pub fn join(&mut self, index: usize, count: usize, sums: &[f32]) -> Result<(), String> {
        let joined = self.tracer.join(index, count, sums);
        joined.map_err(|e| e.to_string())
    }

    /// The tiles that changed since the last call. Each has its left, top, width and height as
    /// 16-bit numbers and then RGBA.
    pub fn news(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        for mut piece in self.tracer.news(self.exposure, self.curve) {
            self.back(&mut piece.pixels, piece.width, piece.top);
            let height = piece.pixels.len() / (4 * piece.width);
            let place = [piece.left, piece.top, piece.width, height];
            out.extend(place.into_iter().flat_map(|v| (v as u16).to_le_bytes()));
            out.extend(piece.pixels);
        }
        out
    }

    /// Traces for about `ms` milliseconds.
    pub fn sample(&mut self, ms: f64) -> Value {
        let start = clock::now();
        while !self.done && clock::now() - start < ms {
            self.done = !self.tracer.tile();
        }
        self.ms += clock::now() - start;
        // Taking the noise out is slow, so only the last picture gets it.
        self.tracer.set_denoise(self.options.denoise && self.done);
        let [width, height] = self.tracer.size();
        json!({
            "samples": self.tracer.samples(),
            "target": self.options.samples,
            "progress": self.tracer.progress(),
            "noise": self.tracer.noise(),
            "done": self.done,
            "denoise": self.options.denoise,
            "rays": self.tracer.rays(),
            "ms": self.ms,
            "width": width,
            "height": height,
        })
    }

    pub fn size(&self) -> [usize; 2] {
        self.tracer.size()
    }

    /// Whether the Studio paints two colors behind the scene, and not the sky.
    pub fn has_backdrop(&self) -> bool {
        self.backdrop.is_some()
    }

    /// RGBA of the picture so far.
    pub fn pixels(&self) -> Vec<u8> {
        self.develop(&self.tracer.film())
    }

    /// The finished picture as linear RGB, without its noise if the settings say so.
    pub fn film(&mut self, threads: usize) -> Vec<f32> {
        self.tracer.set_denoise(self.options.denoise);
        self.tracer.film_with(threads)
    }

    /// RGBA for a screen, from linear light.
    pub fn develop(&self, film: &[f32]) -> Vec<u8> {
        let mut rgba = self.tracer.developed(film, self.exposure, self.curve);
        self.back(&mut rgba, self.tracer.size()[0], 0);
        rgba
    }

    /// Puts the backdrop behind rows of the part, the first of which is row `start`.
    fn back(&self, rgba: &mut [u8], width: usize, start: usize) {
        let Some([top, bottom]) = self.backdrop else {
            return;
        };
        let [first, height] = self.rows;
        for (y, row) in rgba.chunks_exact_mut(4 * width).enumerate() {
            let down = ((first + start + y) as f32 + 0.5) / height as f32;
            let color = [0, 1, 2].map(|k| 255.0 * (top[k] + (bottom[k] - top[k]) * down));
            for pixel in row.as_chunks_mut::<4>().0 {
                let share = f32::from(pixel[3]) / 255.0;
                for k in 0..3 {
                    let mixed = f32::from(pixel[k]) * share + color[k] * (1.0 - share);
                    pixel[k] = mixed.round() as u8;
                }
                pixel[3] = 255;
            }
        }
    }

    /// Distance in meters and number of the object behind each pixel. The background is infinitely
    /// far away and has no object.
    pub fn seen(&self, threads: usize) -> (Vec<f32>, Vec<Option<u32>>) {
        let seen = self.tracer.seen(threads).into_iter();
        seen.map(|seen| match seen {
            Some(seen) => (seen.distance, self.ids.get(seen.material).copied()),
            None => (f32::INFINITY, None),
        })
        .unzip()
    }
}
