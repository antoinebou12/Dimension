// Interactive dithering comparison: Threshold, Bayer 2/4/8, Floyd-Steinberg, Atkinson, Blue Noise, Fractional IGN.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const SCENES = [
  ["sphere-ramp", "Sphere & ramp"],
  ["torus-shaded", "Shaded torus"],
  ["color-gradient", "Sunset gradient"],
];

const METHODS = [
  ["threshold", "Threshold (none)"],
  ["bayer2", "Bayer 2x2"],
  ["bayer4", "Bayer 4x4"],
  ["bayer8", "Bayer 8x8"],
  ["floyd", "Floyd-Steinberg"],
  ["atkinson", "Atkinson"],
  ["blue-noise", "Blue noise"],
  ["ign", "Fractional IGN"],
];

const W = 160;
const H = 120;

export function mount(root, { DitherLab }) {
  const scenePick = choice(root, "Scene", SCENES, "sphere-ramp", () => renderNow());
  const methodPick = choice(root, "Method", METHODS, "ign", () => renderNow());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Side-by-side comparison of original continuous image and dithered quantized result with 4x magnifier loupe.", "wide");
  canvas.style.cursor = "crosshair";
  const say = caption(right);
  const stats = readouts(right, {
    method: "Method",
    levels: "Levels / channel",
    mse: "Pixel MSE",
    lowpass: "Low-pass (4x4) err",
  });
  const bar = controls(right);
  const levels = bar.slider("Quantization levels", { min: 2, max: 16, value: 3, format: (v) => `${v}` }, () => renderNow());
  const strength = bar.slider("IGN amplitude", { min: 0, max: 200, value: 100, format: (v) => `${(v / 100).toFixed(2)}` }, () => renderNow());
  const animate = bar.toggle("Animate IGN phase", false);

  const view = new View(canvas, { flat: true });
  const lab = new DitherLab(W, H);
  const offOrig = document.createElement("canvas");
  offOrig.width = W;
  offOrig.height = H;
  const offOut = document.createElement("canvas");
  offOut.width = W;
  offOut.height = H;
  let phase = 0;
  let focus = { x: Math.floor(W * 0.5), y: Math.floor(H * 0.42) };
  let lastMeta = null;

  canvas.addEventListener("pointermove", (e) => {
    const r = canvas.getBoundingClientRect();
    const u = (e.clientX - r.left) / r.width;
    const v = (e.clientY - r.top) / r.height;
    const localU = u < 0.5 ? u * 2 : (u - 0.5) * 2;
    focus = {
      x: Math.max(8, Math.min(W - 9, Math.floor(localU * W))),
      y: Math.max(8, Math.min(H - 9, Math.floor(v * H))),
    };
    draw();
  });

  function renderNow() {
    lastMeta = JSON.parse(lab.render(scenePick.value, methodPick.value, levels.value, strength.value / 100, phase));
    const orig = new ImageData(new Uint8ClampedArray(lab.originalPixels()), W, H);
    const dith = new ImageData(new Uint8ClampedArray(lab.ditheredPixels()), W, H);
    offOrig.getContext("2d").putImageData(orig, 0, 0);
    offOut.getContext("2d").putImageData(dith, 0, 0);

    const activeLabel = METHODS.find(([k]) => k === methodPick.value)?.[1] ?? methodPick.value;
    stats.set({
      method: activeLabel,
      levels: `${lastMeta.levels} / ch`,
      mse: lastMeta.mse.toFixed(4),
      lowpass: lastMeta.lowpass_error.toFixed(4),
    });
    say(methodPick.value === "ign"
      ? "Fractional IGN removes banding in real-time shaders with zero texture lookups. Enable Animate IGN phase to mimic temporal TAA accumulation."
      : methodPick.value === "threshold"
        ? "Plain nearest-level rounding creates harsh flat contours even though its per-pixel MSE looks modest."
        : "Lower 4x4 low-pass error means smoother perceived tones when viewed at normal distance.");
    draw();
  }

  function draw() {
    view.dirty = false;
    const c = view.context;
    const w = view.width, ht = view.height;
    view.clear();
    const half = Math.floor(w * 0.5);
    c.imageSmoothingEnabled = false;
    c.drawImage(offOrig, 0, 0, half - 1, ht);
    c.drawImage(offOut, half + 1, 0, w - half - 1, ht);

    // Center divider.
    c.fillStyle = colors.line;
    c.fillRect(half - 1, 0, 2, ht);

    // 4x pixel magnifier loupe inside the bottom-right corner of the dithered side.
    const lw = Math.min(96, Math.floor(half * 0.34));
    const lh = Math.floor(lw * 0.75);
    const patchW = 20;
    const patchH = 15;
    const sx = Math.max(0, Math.min(W - patchW, focus.x - Math.floor(patchW / 2)));
    const sy = Math.max(0, Math.min(H - patchH, focus.y - Math.floor(patchH / 2)));
    const lx = w - lw - 10;
    const ly = ht - lh - 10;
    c.fillStyle = "#000";
    c.fillRect(lx - 2, ly - 2, lw + 4, lh + 4);
    c.drawImage(offOut, sx, sy, patchW, patchH, lx, ly, lw, lh);
    c.strokeStyle = "#ffffff";
    c.lineWidth = 1.5;
    c.strokeRect(lx, ly, lw, lh);

    // Labels.
    c.fillStyle = "rgba(15, 23, 42, 0.72)";
    c.fillRect(8, 8, 72, 22);
    c.fillRect(half + 10, 8, 128, 22);
    c.fillStyle = "#ffffff";
    c.font = "600 11px system-ui, sans-serif";
    c.fillText("Original", 16, 23);
    c.fillText(METHODS.find(([k]) => k === methodPick.value)?.[1] ?? "Dithered", half + 18, 23);
    c.fillStyle = "rgba(15, 23, 42, 0.78)";
    c.fillRect(lx + 2, ly + 2, 52, 16);
    c.fillStyle = "#ffffff";
    c.fillText("4x zoom", lx + 6, ly + 14);
  }

  renderNow();
  return {
    redraw: draw,
    frame(dt) {
      if (animate.checked && methodPick.value === "ign") {
        phase = (phase + dt * 18.0) % 64.0;
        renderNow();
      } else if (view.dirty) {
        draw();
      }
    },
  };
}
