//! The class `Studio` for JavaScript. It only converts types, see [`crate::studio::Studio`].

mod gpu_rigid;

use crate::offline::Job;
use crate::viewport::{Pointer, PointerKind};
use render::studio::{BackendKind, StudioRenderer};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;
use web_sys::HtmlCanvasElement;

type Text = Result<String, JsError>;

fn error(message: impl AsRef<str>) -> JsError {
    JsError::new(message.as_ref())
}

#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("Dimension Studio stopped: {info}").into());
    }));
}

#[wasm_bindgen]
pub struct Studio {
    /// Shared with [`Studio::attach`], which waits for the graphics card while the page goes on.
    inner: Rc<RefCell<crate::studio::Studio>>,
}

impl Default for Studio {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl Studio {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(crate::studio::Studio::new())),
        }
    }

    pub fn run(&self, command: &str) -> Text {
        self.inner.borrow_mut().run_json(command).map_err(error)
    }

    pub fn catalog(&self) -> String {
        self.inner.borrow().catalog().to_string()
    }

    /// With the `tree_key` of the last answer, the tree is only in it if it changed.
    pub fn state(&self, known: Option<f64>) -> String {
        let known = known.map(|key| key as u64);
        self.inner.borrow().state_since(known).to_string()
    }

    pub fn revision(&self) -> f64 {
        self.inner.borrow().revision() as f64
    }

    #[wasm_bindgen(js_name = pictureKey)]
    pub fn picture_key(&self) -> String {
        self.inner.borrow().picture_key()
    }

    pub fn inspect(&self, tab: &str, id: Option<u32>) -> Text {
        let panel = self.inner.borrow().inspect(tab, id);
        panel.map(|panel| panel.to_string()).map_err(error)
    }

    pub fn stats(&self) -> String {
        self.inner.borrow().stats().to_string()
    }

    pub fn bodies(&self) -> String {
        self.inner.borrow().bodies().to_string()
    }

    pub fn document(&self, space: Option<String>) -> Result<String, JsError> {
        let studio = self.inner.borrow();
        match space {
            Some(space) => studio.document_of(&space).map_err(error),
            None => Ok(studio.document()),
        }
    }

    pub fn restore(&self, json: &str) -> Result<(), JsError> {
        self.inner.borrow_mut().restore(json).map_err(error)
    }

    pub fn tick(&self, ms: f32) -> bool {
        self.inner.borrow_mut().tick(ms)
    }

    /// Resolves when the graphics card is ready.
    pub fn attach(&self, canvas: HtmlCanvasElement, backend: &str) -> js_sys::Promise {
        let kind = match backend {
            "auto" => Ok(BackendKind::Auto),
            "webgpu" => Ok(BackendKind::WebGpu),
            "webgl2" => Ok(BackendKind::WebGl2),
            other => Err(format!(
                "backend: \"{other}\" is not one of auto, webgpu, webgl2"
            )),
        };
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let kind = kind.map_err(error)?;
            let renderer = StudioRenderer::for_canvas(canvas, kind).await;
            let renderer = renderer.map_err(|e| error(e.to_string()))?;
            inner.borrow_mut().attach(renderer);
            Ok(JsValue::UNDEFINED)
        })
    }

    pub fn resize(&self, width: f32, height: f32, scale: f32) {
        self.inner.borrow_mut().resize(width, height, scale);
    }

    pub fn draw(&self) -> Result<(), JsError> {
        self.inner.borrow_mut().draw().map_err(error)
    }

    pub fn polish(&self) -> bool {
        self.inner.borrow_mut().polish()
    }

    #[wasm_bindgen(js_name = drawCamera)]
    pub fn draw_camera(&self, id: Option<u32>) -> Result<bool, JsError> {
        self.inner.borrow_mut().draw_camera(id).map_err(error)
    }

    #[wasm_bindgen(js_name = setFlying)]
    pub fn set_flying(&self, on: bool) {
        self.inner.borrow_mut().set_flying(on);
    }

    pub fn fly(&self, right: f32, up: f32, ahead: f32) {
        self.inner.borrow_mut().fly([right, up, ahead]);
    }

    pub fn pointer(
        &self,
        kind: &str,
        x: f32,
        y: f32,
        button: i32,
        buttons: u32,
        keys: u32,
    ) -> Text {
        let kind = match kind {
            "down" => PointerKind::Down,
            "move" => PointerKind::Move,
            "up" => PointerKind::Up,
            "double" => PointerKind::Double,
            "leave" => PointerKind::Leave,
            other => return Err(error(format!("pointer: there is no event \"{other}\""))),
        };
        let input = Pointer {
            kind,
            x,
            y,
            button,
            buttons,
            keys,
        };
        let answer = self.inner.borrow_mut().pointer(input);
        answer.map(|answer| answer.to_string()).map_err(error)
    }

    pub fn wheel(&self, delta: f32, x: f32, y: f32) {
        self.inner.borrow_mut().wheel(delta, x, y);
    }

    pub fn project(&self, id: u32) -> Vec<f32> {
        self.inner
            .borrow()
            .project(id)
            .map_or(Vec::new(), |p| p.to_vec())
    }

    pub fn place(&self, x: f32, y: f32) -> Vec<f32> {
        self.inner
            .borrow()
            .place(x, y)
            .map_or(Vec::new(), |p| p.to_vec())
    }

    #[wasm_bindgen(js_name = importFile)]
    pub fn import_file(&self, name: &str, bytes: &[u8]) -> Text {
        let result = self.inner.borrow_mut().import_file(name, bytes);
        result.map(|result| result.to_string()).map_err(error)
    }

    #[wasm_bindgen(js_name = exportFile)]
    pub fn export_file(&self, format: &str, options: &str) -> Result<Vec<u8>, JsError> {
        self.inner
            .borrow_mut()
            .export_file(format, options)
            .map_err(error)
    }

    #[wasm_bindgen(js_name = texturePixels)]
    pub fn texture_pixels(&self, recipe: &str, size: u32) -> Result<Vec<u8>, JsError> {
        crate::studio::Studio::texture_pixels(recipe, size).map_err(error)
    }

    #[wasm_bindgen(js_name = skyPixels)]
    pub fn sky_pixels(&self, name: &str, width: u32, height: u32) -> Result<Vec<u8>, JsError> {
        crate::studio::Studio::sky_pixels(name, width, height).map_err(error)
    }

    /// What the robots with SLAM know, as a list of reports.
    pub fn maps(&self) -> String {
        self.inner.borrow().maps().to_string()
    }

    /// The map of a robot as RGBA, row by row from the smallest Z.
    #[wasm_bindgen(js_name = mapPicture)]
    pub fn map_picture(&self, id: u32) -> Vec<u8> {
        self.inner.borrow().map_picture(id)
    }

    /// Five numbers per line: X and Z of both ends, and what the line is.
    #[wasm_bindgen(js_name = mapLines)]
    pub fn map_lines(&self, id: u32) -> Vec<f32> {
        self.inner.borrow().map_lines(id)
    }

    #[wasm_bindgen(js_name = uvLines)]
    pub fn uv_lines(&self, id: u32) -> Vec<f32> {
        self.inner.borrow().uv_lines(id)
    }

    /// The number of the triangle, then its three corners in the map. Empty if there is none.
    #[wasm_bindgen(js_name = markFace)]
    pub fn mark_face(&self, id: u32, x: f32, y: f32, on_map: bool) -> Vec<f32> {
        let face = self.inner.borrow_mut().mark_face(id, [x, y], on_map);
        face.map_or(Vec::new(), |(number, count, map)| {
            let corners = map.iter().flatten().copied();
            [number as f32, count as f32]
                .into_iter()
                .chain(corners)
                .collect()
        })
    }

    #[wasm_bindgen(js_name = forgetFace)]
    pub fn forget_face(&self) {
        self.inner.borrow_mut().forget_face();
    }

    #[wasm_bindgen(js_name = offlineScene)]
    pub fn offline_scene(&self) -> Result<Vec<u8>, JsError> {
        self.inner.borrow_mut().offline_scene().map_err(error)
    }

    /// The recording for the program `dimension-render`.
    #[wasm_bindgen(js_name = offlineFilm)]
    pub fn offline_film(&self) -> Result<Vec<u8>, JsError> {
        self.inner.borrow_mut().offline_film().map_err(error)
    }

    /// The command that renders `file` like the path tracer here.
    #[wasm_bindgen(js_name = offlineCommand)]
    pub fn offline_command(
        &self,
        file: &str,
        output: &str,
        frames: Option<u32>,
        fps: f32,
    ) -> String {
        (self.inner.borrow()).offline_command(file, output, frames, fps)
    }

    /// `options` is an object, or JSON.
    #[wasm_bindgen(js_name = offlineStart)]
    pub fn offline_start(&self, options: &JsValue, scene: Option<Vec<u8>>) -> Result<(), JsError> {
        let text = options.as_string().or_else(|| {
            let text = js_sys::JSON::stringify(options).ok()?;
            text.as_string()
        });
        let text = text.unwrap_or_else(|| "{}".into());
        let options = parse::json::from_str(&text).map_err(|e| error(format!("options: {e}")))?;
        let mut studio = self.inner.borrow_mut();
        studio
            .offline_start(&options, scene.as_deref())
            .map_err(error)
    }

    #[wasm_bindgen(js_name = offlineSample)]
    pub fn offline_sample(&self, ms: f64) -> Text {
        let progress = self.inner.borrow_mut().offline_sample(ms);
        progress.map(|progress| progress.to_string()).map_err(error)
    }

    #[wasm_bindgen(js_name = offlinePixels)]
    pub fn offline_pixels(&self) -> Result<Vec<u8>, JsError> {
        self.inner.borrow_mut().offline_pixels().map_err(error)
    }

    /// See [`Job::share`](crate::offline::Job::share).
    #[wasm_bindgen(js_name = offlineShare)]
    pub fn offline_share(&self, index: usize, count: usize) -> Result<(), JsError> {
        self.job(|job| Ok(job.share(index, count)))
    }

    /// Where the user looks from, for `offlineTurn`.
    #[wasm_bindgen(js_name = offlineLook)]
    pub fn offline_look(&self) -> String {
        self.inner.borrow_mut().offline_look()
    }

    #[wasm_bindgen(js_name = offlineTurn)]
    pub fn offline_turn(&self, look: &str) -> Result<(), JsError> {
        self.job(|job| job.turn(look))
    }

    /// See [`Job::news`](crate::offline::Job::news).
    #[wasm_bindgen(js_name = offlineNews)]
    pub fn offline_news(&self) -> Result<Vec<u8>, JsError> {
        self.job(|job| Ok(job.news()))
    }

    #[wasm_bindgen(js_name = offlineSums)]
    pub fn offline_sums(&self) -> Result<Vec<f32>, JsError> {
        self.job(|job| Ok(job.sums()))
    }

    #[wasm_bindgen(js_name = offlineJoin)]
    pub fn offline_join(&self, index: usize, count: usize, sums: &[f32]) -> Result<(), JsError> {
        self.job(|job| job.join(index, count, sums))
    }

    fn job<T>(&self, ask: impl FnOnce(&mut Job) -> Result<T, String>) -> Result<T, JsError> {
        let mut studio = self.inner.borrow_mut();
        studio.offline_job().and_then(ask).map_err(error)
    }
}
