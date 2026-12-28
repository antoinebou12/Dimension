// Interactive PBR surface maps (diffuse, normal, roughness, height, fusion ORM) and POM renderer.

import { View } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["cobblestone", "Cobblestone"],
  ["cracked-rock", "Cracked rock"],
  ["weathered-brick", "Weathered brick"],
  ["rugged-bark", "Rugged bark"],
];

const MODES = [
  ["diffuse", "Flat diffuse"],
  ["normal", "+ Normal"],
  ["pbr-fusion", "+ Rough & ORM"],
  ["simple-parallax", "Simple parallax"],
  ["pom", "POM"],
  ["pom-shadow", "POM + shadow"],
];

const CHANNELS = [
  ["diffuse", "Diffuse (Albedo)"],
  ["normal", "Normal (Tangent)"],
  ["roughness", "Roughness"],
  ["height", "Height"],
  ["fusion", "Fusion ORM (R=AO, G=Rough, B=H)"],
];

const MODE_NOTES = {
  diffuse: "Only flat color and geometric normal (0, 0, 1). Notice there is no surface relief at all.",
  normal: "Tangent-space normal map bends lighting across slopes, yet cracks never hide behind peaks when orbiting.",
  "pbr-fusion": "Adds spatially varying roughness (worn tops gleam, mortar stays matte) and AO from the packed fusion (ORM) map.",
  "simple-parallax": "Single UV offset from the entry height. Looks deeper straight-on, but swims and skews at steep angles.",
  pom: "Multi-layer Parallax Occlusion Mapping marches through the height map so raised peaks truly occlude crevices.",
  "pom-shadow": "Adds a secondary height-field raymarch toward the light so deep cracks receive soft cast shadows.",
};

export function mount(root, { SurfaceMapSet }) {
  const presetPick = choice(root, "Material", PRESETS, "cobblestone", () => rebuildMaps());
  const modePick = choice(root, "Shading", MODES, "pom-shadow", () => drawView());

  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Flat 2-triangle quad shaded with procedural PBR maps and POM. Drag to orbit.", "photo");
  canvas.style.cursor = "grab";

  const strip = h("div", {
    style: "display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:0.4rem;margin-top:0.65rem;",
  });
  left.append(strip);

  const say = caption(right);
  const stats = readouts(right, {
    mode: "Active mode",
    channel: "Inspected map",
    angles: "Camera / Light",
  });
  const bar = controls(right);
  const depth = bar.slider("Relief depth", { min: 0, max: 16, value: 9, format: (v) => (v / 100).toFixed(2) }, () => drawView());
  const rugged = bar.slider("Normal ruggedness", { min: 2, max: 18, value: 11 }, () => rebuildMaps());
  const steps = bar.slider("POM layers", { min: 4, max: 32, value: 18 }, () => drawView());
  const lightAz = bar.slider("Light azimuth", { min: -180, max: 180, value: -52, format: (v) => `${v} deg` }, () => drawView());
  const lightEl = bar.slider("Light elevation", { min: 14, max: 80, value: 30, format: (v) => `${v} deg` }, () => drawView());
  bar.button("Reset angle", () => {
    yaw = 28;
    pitch = 30;
    drawView();
  });

  // Enlarged inspector preview of the clicked channel map.
  const inspectWrap = h("div", { style: "margin-top:0.75rem;" });
  const inspectLabel = h("div", { style: "font-size:0.78rem;font-weight:600;margin-bottom:0.25rem;" });
  const inspectCanvas = stage(inspectWrap, "Zoomed view of the selected texture map.", "square");
  inspectWrap.prepend(inspectLabel);
  right.append(inspectWrap);

  const view = new View(canvas, { flat: true });
  const inspectView = new View(inspectCanvas, { flat: true });

  let mapSet = null;
  let inspected = "fusion";
  let yaw = 28;
  let pitch = 30;
  let dragging = false;
  let lastX = 0;
  let lastY = 0;

  const tileCanvases = new Map();
  for (const [id, label] of CHANNELS) {
    const btn = h("button", {
      type: "button",
      style: "padding:0.2rem;border:1px solid var(--border);border-radius:6px;background:var(--surface,#fff);cursor:pointer;text-align:center;",
      onclick: () => {
        inspected = id;
        drawStripHighlight();
        drawInspect();
      },
    });
    const cv = h("canvas", { width: "96", height: "96", style: "width:100%;height:auto;display:block;border-radius:4px;" });
    const cap = h("span", { style: "display:block;font-size:0.68rem;margin-top:0.2rem;line-height:1.15;color:var(--ink);" }, label.split(" (")[0]);
    btn.append(cv, cap);
    strip.append(btn);
    tileCanvases.set(id, { btn, cv, label });
  }

  canvas.addEventListener("pointerdown", (e) => {
    dragging = true;
    lastX = e.clientX;
    lastY = e.clientY;
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    yaw += (e.clientX - lastX) * 0.5;
    pitch = Math.max(14, Math.min(82, pitch + (e.clientY - lastY) * 0.4));
    lastX = e.clientX;
    lastY = e.clientY;
    drawView();
  });
  canvas.addEventListener("pointerup", () => { dragging = false; });

  function drawStripHighlight() {
    for (const [id, entry] of tileCanvases.entries()) {
      entry.btn.style.borderColor = id === inspected ? "#2563eb" : "var(--border)";
      entry.btn.style.boxShadow = id === inspected ? "0 0 0 1px #2563eb" : "none";
    }
  }

  function paintRgba(cv, rgba, w, ht = w) {
    cv.width = w;
    cv.height = ht;
    const ctx = cv.getContext("2d");
    const img = ctx.createImageData(w, ht);
    img.data.set(rgba);
    ctx.putImageData(img, 0, 0);
  }

  function drawStrip() {
    if (!mapSet) return;
    const n = mapSet.size;
    for (const [id, entry] of tileCanvases.entries()) {
      paintRgba(entry.cv, mapSet.channelRgba(id), n);
    }
    drawStripHighlight();
  }

  function drawInspect() {
    if (!mapSet) return;
    inspectView.dirty = false;
    const entry = tileCanvases.get(inspected);
    inspectLabel.textContent = entry.label;
    stats.set({ channel: entry.label.split(" (")[0] });
    const n = mapSet.size;
    const off = document.createElement("canvas");
    paintRgba(off, mapSet.channelRgba(inspected), n);
    const c = inspectView.context;
    inspectView.clear();
    c.imageSmoothingEnabled = false;
    c.drawImage(off, 0, 0, inspectView.width, inspectView.height);
  }

  function drawView() {
    if (!mapSet) return;
    view.dirty = false;
    const w = 340;
    const ht = 215;
    const rgba = mapSet.renderView(
      w,
      ht,
      yaw,
      pitch,
      Number(lightAz.value),
      Number(lightEl.value),
      Number(depth.value) / 100,
      Number(steps.value),
      modePick.value,
    );
    const off = document.createElement("canvas");
    paintRgba(off, rgba, w, ht);

    const c = view.context;
    view.clear();
    c.imageSmoothingEnabled = true;
    c.drawImage(off, 0, 0, view.width, view.height);

    stats.set({
      mode: MODES.find(([id]) => id === modePick.value)?.[1] ?? modePick.value,
      angles: `${Math.round(yaw)}/${Math.round(pitch)} deg`,
    });
    say(MODE_NOTES[modePick.value]);
  }

  function rebuildMaps() {
    mapSet?.free();
    mapSet = new SurfaceMapSet(presetPick.value, 96, Number(rugged.value));
    drawStrip();
    drawInspect();
    drawView();
  }

  rebuildMaps();

  return {
    redraw() {
      drawInspect();
      drawView();
    },
    frame() {
      if (view.dirty) drawView();
      if (inspectView.dirty) drawInspect();
    },
  };
}
