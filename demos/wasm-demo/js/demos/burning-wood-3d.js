// Three finite timbers per layer. The camera never changes the air grid.
import { caption, controls, readouts, stage } from "../ui.js";

const STEP = 0.02;
const IGNITION = 150;

export function mount(root, { CribLab }) {
  const canvas = stage(root, "Burning stack of crossed timbers. Drag or use the arrow keys to orbit.", "grab");
  canvas.width = 384;
  canvas.height = 256;
  canvas.tabIndex = 0;
  canvas.style.cssText = "aspect-ratio: 3/2; height: auto; touch-action: none; background: #0a0f1a";
  const context = canvas.getContext("2d");
  const full = context.createImageData(384, 256);
  const preview = context.createImageData(192, 128);
  const say = caption(root);
  const bar = controls(root);
  const layers = bar.slider("Layers", { min: 1, max: 4, value: 3 }, restart);
  const water = bar.slider("Wood moisture", { min: 0, max: 80, step: 2, value: 8, format: (v) => v + " %" }, restart);
  const wind = bar.slider("Crosswind", { min: -15, max: 15, value: 0, format: (v) => v + " cm/s" });
  const offset = bar.slider("Burner position", { min: -15, max: 15, value: 0, format: (v) => v + " cm" });
  const pause = bar.toggle("Pause", false, () => { dirty = true; });
  const detail = bar.toggle("Full detail during playback", false, () => { dirty = true; });
  bar.button("Light for 3 seconds", () => {
    remaining = IGNITION;
    pause.checked = false;
  });
  bar.button("Start again", restart);
  bar.button("Reset view", () => {
    yaw = 0.72;
    pitch = 0.38;
    dirty = true;
  });
  const numbers = readouts(root, { time: "Air time", mass: "Wood and char", char: "Char", power: "Flame power" });
  let lab, remaining, wait, drag;
  let yaw = 0.72, pitch = 0.38, dirty = true;

  function restart() {
    lab?.free();
    lab = new CribLab(layers.value, water.value / 100);
    remaining = IGNITION;
    wait = 0;
    dirty = true;
  }

  function orbit(dx, dy) {
    yaw += dx;
    pitch = Math.min(1.45, Math.max(0.1, pitch + dy));
    dirty = true;
  }

  canvas.addEventListener("pointerdown", (event) => {
    canvas.setPointerCapture(event.pointerId);
    drag = [event.clientX, event.clientY];
  });
  canvas.addEventListener("pointermove", (event) => {
    if (!drag) return;
    orbit((drag[0] - event.clientX) * 0.009, (event.clientY - drag[1]) * 0.007);
    drag = [event.clientX, event.clientY];
  });
  canvas.addEventListener("lostpointercapture", () => (drag = null));
  canvas.addEventListener("keydown", (event) => {
    const delta = { ArrowLeft: [-0.15, 0], ArrowRight: [0.15, 0], ArrowUp: [0, 0.1], ArrowDown: [0, -0.1] }[event.key];
    if (!delta) return;
    event.preventDefault();
    orbit(...delta);
  });

  function draw() {
    const image = pause.checked || detail.checked ? full : preview;
    if (canvas.width !== image.width) {
      canvas.width = image.width;
      canvas.height = image.height;
    }
    image.data.set(image === full ? lab.picture(yaw, pitch) : lab.preview(yaw, pitch));
    context.putImageData(image, 0, 0);
    const [time, mass, char, power] = lab.numbers();
    numbers.set({
      time: time.toFixed(2) + " s", mass: mass.toFixed(2) + " kg",
      char: (char * 1000).toFixed(0) + " g", power: (power / 1000).toFixed(1) + " kW",
    });
    say(remaining ? "The burner heats the bottom layer. Move it toward one end to shift the ignition point."
      : power > 100 ? "The burner is off. Gas from the hot wood feeds the flames. Turn the stack to see where the fire has spread."
      : "The burner is off. Move it under fresh wood and light it again.");
    dirty = false;
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      if (!pause.checked) {
        wait += Math.min(dt, 0.1);
        const count = Math.floor(wait / STEP);
        if (count) {
          const lit = Math.min(count, remaining);
          if (lit) lab.advance(lit, wind.value / 100, true, offset.value / 100);
          if (count > lit) lab.advance(count - lit, wind.value / 100, false, 0);
          remaining -= lit;
          wait -= count * STEP;
          dirty = true;
        }
      }
      if (dirty) draw();
    },
  };
}
