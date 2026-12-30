//! WASM platform: canvas, requestAnimationFrame, geometry scene, orbit + zoom.

use crate::scene::{build_geometry_scene, look_at_scene};
use render::Engine;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::HtmlCanvasElement;

const ORBIT_SENSITIVITY: f32 = 0.005;
const ZOOM_SENSITIVITY: f32 = 0.001;

type OrbitState = (bool, Option<(f64, f64)>);

fn set_canvas_size_from_display(canvas: &HtmlCanvasElement) {
    let window = match web_sys::window() {
        Some(w) => w,
        None => return,
    };
    let dpr = window.device_pixel_ratio().max(1.0);
    let logical_w = canvas.client_width().max(1);
    let logical_h = canvas.client_height().max(1);
    let buffer_w = (f64::from(logical_w) * dpr).round().max(1.0) as u32;
    let buffer_h = (f64::from(logical_h) * dpr).round().max(1.0) as u32;
    const MIN_SIZE: u32 = 100;
    let (w, h) = if buffer_w >= MIN_SIZE && buffer_h >= MIN_SIZE {
        (buffer_w, buffer_h)
    } else {
        (800u32.max(buffer_w), 600u32.max(buffer_h))
    };
    canvas.set_width(w);
    canvas.set_height(h);
}

fn show_error_on_page(message: &str) {
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        if let Some(el) = document.get_element_by_id("error") {
            if let Some(msg_el) = document.get_element_by_id("error-message") {
                msg_el.set_text_content(Some(message));
            }
            let _ = el.class_list().add_1("visible");
        }
    }
}

/// Run on WASM (canvas, requestAnimationFrame).
pub fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let canvas = document
        .get_element_by_id("canvas")
        .ok_or("no canvas element with id 'canvas'")?
        .dyn_into::<HtmlCanvasElement>()
        .map_err(|_| "element 'canvas' is not an HtmlCanvasElement")?;

    set_canvas_size_from_display(&canvas);
    if canvas.width() == 0 || canvas.height() == 0 {
        canvas.set_width(800);
        canvas.set_height(600);
    }

    let engine_cell: Rc<RefCell<Option<Engine>>> = Rc::new(RefCell::new(None));
    let orbit_state: Rc<RefCell<OrbitState>> = Rc::new(RefCell::new((false, None)));

    let engine_clone = Rc::clone(&engine_cell);
    let orbit_clone = Rc::clone(&orbit_state);
    wasm_bindgen_futures::spawn_local(async move {
        match Engine::new_wasm(canvas.clone()).await {
            Ok(mut eng) => {
                look_at_scene(eng.camera_mut());
                build_geometry_scene(eng.world_mut());
                *engine_clone.borrow_mut() = Some(eng);
                setup_listeners(&engine_clone, &orbit_clone, &canvas);
                schedule_frame(&engine_clone);
            }
            Err(e) => {
                let msg = format!("geometry-demo init failed: {e}");
                web_sys::console::error_1(&wasm_bindgen::JsValue::from_str(&msg));
                show_error_on_page(&msg);
            }
        }
    });

    Ok(())
}

fn setup_listeners(
    engine_cell: &Rc<RefCell<Option<Engine>>>,
    orbit_state: &Rc<RefCell<OrbitState>>,
    canvas: &HtmlCanvasElement,
) {
    let engine_cell = Rc::clone(engine_cell);
    let canvas = canvas.clone();

    let orbit_down = Rc::clone(orbit_state);
    let on_pointer_down: Closure<dyn FnMut(web_sys::PointerEvent)> =
        Closure::new(move |e: web_sys::PointerEvent| {
            if e.button() == 0 {
                *orbit_down.borrow_mut() = (true, None);
            }
        });
    canvas
        .add_event_listener_with_callback("pointerdown", on_pointer_down.as_ref().unchecked_ref())
        .expect("add pointerdown listener");
    on_pointer_down.forget();

    let orbit_up = Rc::clone(orbit_state);
    let on_pointer_up: Closure<dyn FnMut(web_sys::PointerEvent)> =
        Closure::new(move |_e: web_sys::PointerEvent| {
            *orbit_up.borrow_mut() = (false, None);
        });
    canvas
        .add_event_listener_with_callback("pointerup", on_pointer_up.as_ref().unchecked_ref())
        .expect("add pointerup listener");
    on_pointer_up.forget();

    let orbit_leave = Rc::clone(orbit_state);
    let on_pointer_leave: Closure<dyn FnMut(web_sys::PointerEvent)> =
        Closure::new(move |_e: web_sys::PointerEvent| {
            *orbit_leave.borrow_mut() = (false, None);
        });
    canvas
        .add_event_listener_with_callback("pointerleave", on_pointer_leave.as_ref().unchecked_ref())
        .expect("add pointerleave listener");
    on_pointer_leave.forget();

    let engine_move = Rc::clone(&engine_cell);
    let orbit_move = Rc::clone(orbit_state);
    let on_pointer_move: Closure<dyn FnMut(web_sys::PointerEvent)> =
        Closure::new(move |e: web_sys::PointerEvent| {
            let x64 = e.client_x() as f64;
            let y64 = e.client_y() as f64;
            let mut g = engine_move.borrow_mut();
            if let Some(eng) = g.as_mut() {
                let (orbit_pressing, orbit_last) = *orbit_move.borrow();
                if orbit_pressing {
                    if let Some((lx, ly)) = orbit_last {
                        let dyaw = (x64 - lx) as f32 * ORBIT_SENSITIVITY;
                        let dpitch = (ly - y64) as f32 * ORBIT_SENSITIVITY;
                        eng.orbit(dyaw, dpitch);
                    }
                    *orbit_move.borrow_mut() = (true, Some((x64, y64)));
                }
            }
        });
    canvas
        .add_event_listener_with_callback("pointermove", on_pointer_move.as_ref().unchecked_ref())
        .expect("add pointermove listener");
    on_pointer_move.forget();

    let on_context: Closure<dyn FnMut(web_sys::Event)> =
        Closure::new(|e: web_sys::Event| e.prevent_default());
    canvas
        .add_event_listener_with_callback("contextmenu", on_context.as_ref().unchecked_ref())
        .expect("add contextmenu listener");
    on_context.forget();

    let engine_wheel = Rc::clone(&engine_cell);
    let on_wheel: Closure<dyn FnMut(web_sys::WheelEvent)> =
        Closure::new(move |e: web_sys::WheelEvent| {
            e.prevent_default();
            let delta = e.delta_y() as f32 * ZOOM_SENSITIVITY;
            if let Some(eng) = engine_wheel.borrow_mut().as_mut() {
                eng.zoom(-delta);
            }
        });
    canvas
        .add_event_listener_with_callback("wheel", on_wheel.as_ref().unchecked_ref())
        .expect("add wheel listener");
    on_wheel.forget();

    let engine_resize = Rc::clone(&engine_cell);
    let canvas_resize = canvas.clone();
    let on_resize: Closure<dyn FnMut()> = Closure::new(move || {
        set_canvas_size_from_display(&canvas_resize);
        let w = canvas_resize.width();
        let h = canvas_resize.height();
        if w > 0 && h > 0 {
            if let Some(eng) = engine_resize.borrow_mut().as_mut() {
                eng.resize(w, h);
            }
        }
    });
    web_sys::window()
        .expect("no window")
        .add_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref())
        .expect("add resize listener");
    on_resize.forget();
}

fn schedule_frame(engine_cell: &Rc<RefCell<Option<Engine>>>) {
    let engine_cell = Rc::clone(engine_cell);
    let closure = Closure::once(move || {
        if let Some(eng) = engine_cell.borrow_mut().as_mut() {
            let _ = eng.render_frame();
        }
        schedule_frame(&engine_cell);
    });
    web_sys::window()
        .and_then(|w| {
            w.request_animation_frame(closure.as_ref().unchecked_ref())
                .ok()
        })
        .expect("request_animation_frame failed");
    closure.forget();
}
