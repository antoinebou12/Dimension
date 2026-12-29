// Interactive real-time 3D G-buffer edge-filter shader (Sobel / Roberts Cross + toon + IGN).

import { View } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const OBJECTS = [
  ["torus", "Torus"],
  ["cube", "Cube (creases)"],
  ["bumpy", "Bumpy sphere"],
  ["icosphere", "Icosphere"],
];

const VIEWS = [
  ["composite", "Composite"],
  ["edges", "Edges only"],
  ["normals", "View normals"],
  ["depth", "Depth buffer"],
  ["albedo", "Shaded albedo"],
];

const OPS = [
  ["sobel", "Sobel (3x3)"],
  ["roberts", "Roberts Cross (2x2)"],
];

const CHANNELS = [
  ["both", "Depth + Normal"],
  ["depth", "Depth only"],
  ["normal", "Normal only"],
];

const W = 220;
const H = 165;

export function mount(root, { EdgeShaderLab }) {
  const objPick = choice(root, "Object", OBJECTS, "torus", () => renderFrame());
  const viewPick = choice(root, "Buffer view", VIEWS, "composite", () => renderFrame());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Real-time 3D object shaded with screen-space depth and normal edge detection. Drag to orbit.", "wide");
  canvas.style.cursor = "grab";
  const say = caption(right);
  const stats = readouts(right, {
    edges: "Edge pixels",
    depth: "Depth silhouettes",
    normal: "Normal creases",
    tris: "Triangles",
  });
  const bar = controls(right);
  const opPick = choice(right, "Operator", OPS, "sobel", () => renderFrame());
  const chPick = choice(right, "Signal", CHANNELS, "both", () => renderFrame());
  const dSens = bar.slider("Depth sensitivity", { min: 5, max: 60, value: 24, format: (v) => (v / 10).toFixed(1) }, () => renderFrame());
  const nSens = bar.slider("Normal sensitivity", { min: 5, max: 60, value: 18, format: (v) => (v / 10).toFixed(1) }, () => renderFrame());
  const toon = bar.slider("Toon bands (0=smooth)", { min: 0, max: 6, value: 3, format: (v) => (v === 0 ? "Smooth" : `${v}`) }, () => renderFrame());
  const ign = bar.toggle("Fractional IGN dither", true, () => renderFrame());
  const spin = bar.toggle("Auto-orbit", true);

  const view = new View(canvas, { flat: true });
  const lab = new EdgeShaderLab(W, H);
  const off = document.createElement("canvas");
  off.width = W;
  off.height = H;
  let yaw = 0.55;
  let pitch = 0.68;
  let drag = null;

  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    drag = { x: e.clientX, y: e.clientY, yaw, pitch };
    canvas.style.cursor = "grabbing";
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!drag) return;
    yaw = drag.yaw + (e.clientX - drag.x) * 0.012;
    pitch = Math.max(-1.2, Math.min(1.2, drag.pitch + (e.clientY - drag.y) * 0.01));
    renderFrame();
  });
  canvas.addEventListener("pointerup", () => { drag = null; canvas.style.cursor = "grab"; });

  function renderFrame() {
    const info = JSON.parse(lab.render(
      objPick.value,
      yaw,
      pitch,
      opPick.value,
      chPick.value,
      viewPick.value,
      dSens.value / 10,
      nSens.value / 10,
      toon.value,
      ign.checked,
    ));
    const img = new ImageData(new Uint8ClampedArray(lab.pixels()), W, H);
    off.getContext("2d").putImageData(img, 0, 0);
    stats.set({
      edges: String(info.edge_pixels),
      depth: String(info.depth_edges),
      normal: String(info.normal_edges),
      tris: String(info.triangles),
    });
    say(viewPick.value === "edges"
      ? "Cyan marks depth silhouettes, amber marks interior view-normal creases, white marks both."
      : "Drag to orbit. Try Cube with Normal only to see interior creases isolated from the outer silhouette.");
    draw();
  }

  function draw() {
    view.dirty = false;
    const c = view.context;
    c.imageSmoothingEnabled = false;
    c.drawImage(off, 0, 0, view.width, view.height);
  }

  renderFrame();
  return {
    redraw: draw,
    frame(dt) {
      if (spin.checked && !drag) {
        yaw += dt * 0.55;
        renderFrame();
      } else if (view.dirty) {
        draw();
      }
    },
  };
}
