//! Functions for the controls of a web page. Every page with an [`Engine`] gets them.

use std::cell::RefCell;

use wasm_bindgen::prelude::*;

use crate::engine::Engine;
use crate::places::{sky_from_hdr, sky_from_photo};
use crate::studio::ToneMap;

type Change = Box<dyn FnOnce(&mut Engine)>;

thread_local! {
    static CHANGES: RefCell<Vec<Change>> = const { RefCell::new(Vec::new()) };
}

/// What the page asked for since the last call.
pub(crate) fn changes() -> Vec<Change> {
    CHANGES.take()
}

fn ask(change: impl FnOnce(&mut Engine) + 'static) {
    CHANGES.with_borrow_mut(|changes| changes.push(Box::new(change)));
}

/// Puts the scene into a photo of all directions, see [`sky_from_photo`].
#[wasm_bindgen]
pub fn show_photo(picture: &[u8], range: &[u8]) -> Result<(), JsError> {
    let sky = sky_from_photo(picture, range)?;
    ask(move |engine| engine.set_sky(&sky));
    Ok(())
}

/// Puts the scene into the photo of a Radiance `.hdr` file.
#[wasm_bindgen]
pub fn show_hdr(file: &[u8]) -> Result<(), JsError> {
    let sky = sky_from_hdr(file)?;
    ask(move |engine| engine.set_sky(&sky));
    Ok(())
}

/// Exposure in stops. One more is twice as bright.
#[wasm_bindgen]
pub fn set_exposure(stops: f32) {
    ask(move |engine| engine.settings.exposure = stops.clamp(-10.0, 10.0));
}

/// Curve from light to screen: "aces", "agx", "neutral", "reinhard" or "linear".
#[wasm_bindgen]
pub fn set_tone_curve(name: &str) {
    let curve = match name {
        "agx" => ToneMap::Agx,
        "neutral" => ToneMap::Neutral,
        "reinhard" => ToneMap::Reinhard,
        "linear" => ToneMap::Linear,
        _ => ToneMap::Aces,
    };
    ask(move |engine| engine.settings.tone_map = curve);
}
