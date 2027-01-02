// The line at the bottom: what the scene holds, and what it costs. A click opens the graphs.
import { onFrame, stats, wasmBytes } from "./bridge.js";
import { $, bytes, count, h, setText } from "./dom.js";
import { icon } from "./icons.js";
import { togglePopover } from "./popover.js";
import { card as cardOfBrowser, pictures, pictureSize } from "./viewport.js";

const LENGTH = 180;
/** Values of the last seconds. `read` returns undefined for what this browser cannot measure. */
const SERIES = [
  { id: "fps", label: "Frames per second", icon: "fps", unit: "", color: "--good", digits: 0 },
  { id: "step", label: "Simulation", icon: "cpu", unit: "ms", color: "--rigid", digits: 2 },
  { id: "draw", label: "Preparing the picture", icon: "render", unit: "ms", color: "--mesh", digits: 2 },
  { id: "gpu", label: "Graphics card", icon: "gpu", unit: "ms", color: "--soft", digits: 2 },
  { id: "wasm", label: "Memory of Rust", icon: "memory", unit: "MB", color: "--fluid", digits: 1 },
  { id: "js", label: "Memory of JavaScript", icon: "code", unit: "MB", color: "--light", digits: 1 },
  { id: "vram", label: "Memory of the graphics card", icon: "layers", unit: "MB", color: "--joint", digits: 1 },
];
/** What one frame spends its time on, `[id, label, color]`. The parts of the simulation come from Rust as `phases`. */
const COSTS = [["step", "Simulation per step", "--rigid"], ["build", "Building the meshes", "--mesh"], ["draw", "Drawing commands", "--light"], ["gpu", "Graphics card", "--soft"]];
const INNER = ["--rigid", "--fluid", "--decal", "--joint", "--light", "--mesh", "--soft", "--environment"];
/** The last frames: time from picture to picture, and the first three costs. */
const FRAMES = 240, WIDE = 4;
const frameTimes = new Float32Array(FRAMES * WIDE);
let frameAt = 0;
const history = Object.fromEntries(SERIES.map((s) => [s.id, []]));
export const lastOf = (id) => history[id].at(-1);
const MB = 1024 * 1024;

/** Chrome wraps the name: "ANGLE (NVIDIA, NVIDIA GeForce RTX 3080 (0x00002206) Direct3D11 vs_5_0 ps_5_0, D3D11)". */
function cardName(adapter = "") {
  if (cardOfBrowser) return cardOfBrowser;
  if (adapter === "unknown") return "";
  const inner = /^ANGLE \((.*)\)$/.exec(adapter)?.[1];
  const name = inner ? /^[^,]*, (.*), [^,]*$/.exec(inner)?.[1] ?? inner : adapter;
  return name.replace(/^Vulkan [\d.]+ \((.*)\)$/, "$1").replace(/\s*\((0x[\da-f]+|Subzero|LLVM[^)]*)\)/gi, "").replace(/ (Direct3D|OpenGL).*$/, "").trim();
}

let jsBytes;
/** Chrome has one of these. The careful one takes a while and needs an isolated page. */
async function measureJs() {
  if (performance.memory) jsBytes = performance.memory.usedJSHeapSize;
  else if (crossOriginIsolated && performance.measureUserAgentSpecificMemory) jsBytes = (await performance.measureUserAgentSpecificMemory()).bytes;
}

export function buildStatus() {
  const item = (id, name, label, extra) => {
    const value = h("b", { class: "num", testid: `stat-${id}` });
    return { value, el: h("span", { class: "stat", tip: label, "aria-label": label }, icon(name, "s"), value, extra) };
  };
  const spark = h("canvas", { class: "spark", width: 96, height: 28, "aria-hidden": "true" });
  const cost = { fps: item("fps", "fps", "Frames per second", spark), step: item("step", "step", "Simulation time per physics step"), cpu: item("cpu", "cpu", "Simulation and drawing on the processor"), gpu: item("gpu", "gpu", "Graphics card"), memory: item("memory", "memory", "Memory of the page") };
  const performanceButton = h("button", { type: "button", class: "perf", "aria-label": "Timing", "aria-expanded": "false", testid: "perf", onclick: () => showGraphs(performanceButton) }, Object.values(cost).map((c) => c.el));
  const holds = [["time", "clock", "Time in the scene"], ["steps", "step", "Steps"], ["bodies", "cube", "Bodies, and how many are awake"], ["particles", "particles", "Particles"], ["contacts", "contact", "Contacts"], ["islands", "island", "Islands: groups that are solved on their own"], ["replays", "replay", "Replays"]]
    .map(([id, name, label]) => [id, item(id, name, label)]);
  $("status").append(performanceButton, h("span", { class: "grow" }), ...holds.map(([, i]) => i.el));
  for (const el of performanceButton.querySelectorAll("[data-tip]")) el.removeAttribute("aria-label");
  const scene = Object.fromEntries(holds);

  let since = performance.now(), previous = pictures, slow = 0;
  document.addEventListener("visibilitychange", () => {
    since = performance.now();
    previous = pictures;
  });
  let lastSteps, lastPicture = pictures, cpu = 0, callbacks = 0;
  setInterval(measureJs, 2000);
  measureJs();
  onFrame((ms, s) => {
    const drew = pictures !== lastPicture;
    const steps = s.gpu === true ? 0 : Math.max(0, s.steps - (lastSteps ?? s.steps));
    frameTimes.set([ms, steps * s.step_ms, drew ? s.build_ms : 0, drew ? s.draw_ms : 0], (frameAt++ % FRAMES) * WIDE);
    cpu += steps * s.step_ms + (drew ? s.build_ms + s.draw_ms : 0);
    callbacks++;
    lastSteps = s.steps;
    lastPicture = pictures;
    const end = performance.now();
    const elapsed = end - since;
    if (elapsed < 250 || document.hidden) return;
    const gpu = s.gpu ?? {};
    const now = { fps: ((pictures - previous) * 1000) / elapsed, step: s.step_ms, draw: s.build_ms + s.draw_ms, gpu: gpu.ms ?? undefined, wasm: (s.wasm_bytes || wasmBytes()) / MB, js: jsBytes === undefined ? undefined : jsBytes / MB, vram: gpu.bytes ? gpu.bytes / MB : undefined };
    since = end;
    previous = pictures;
    for (const { id } of SERIES) {
      history[id].push(now[id]);
      if (history[id].length > LENGTH) history[id].shift();
    }
    setText(cost.fps.value, `${now.fps.toFixed(0)} FPS`);
    setText(cost.step.value, s.gpu === true ? "GPU physics" : `${now.step.toFixed(2)} ms/step`);
    setText(cost.cpu.value, `${(cpu / callbacks).toFixed(1)} ms`);
    cpu = callbacks = 0;
    const name = cardName(gpu.adapter) || { webgpu: "WebGPU", webgl2: "WebGL2" }[gpu.backend] || "none";
    setText(cost.gpu.value, `${now.gpu === undefined ? "–" : `${now.gpu.toFixed(1)} ms`} ${name}`);
    setText(cost.memory.value, bytes((now.wasm + (now.js ?? 0)) * MB));
    setText(scene.time.value, `${s.time.toFixed(2)} s`);
    setText(scene.steps.value, count(s.steps));
    setText(scene.bodies.value, `${count(s.bodies)} (${count(s.awake)})`);
    setText(scene.particles.value, count(s.particles));
    setText(scene.contacts.value, count(s.contacts));
    setText(scene.islands.value, count(s.islands));
    setText(scene.replays.value, count(s.replays));
    if (slow++ % 2 === 0) curve(spark, history.fps.slice(-48), "--good", 0);
    refreshGraphs?.();
  });
}

/** Each frame is one bar, stacked from its costs. The line is the time until the next picture came. */
function paintFrames(canvas) {
  const scale = Math.min(devicePixelRatio, 2);
  const [w, ht] = [canvas.clientWidth, canvas.clientHeight];
  if (!w) return;
  canvas.width = w * scale;
  canvas.height = ht * scale;
  const g = canvas.getContext("2d");
  g.scale(scale, scale);
  const style = getComputedStyle(document.documentElement);
  const color = (name) => style.getPropertyValue(name).trim();
  const count = Math.min(frameAt, FRAMES);
  const at = (i, k) => frameTimes[((frameAt - count + i) % FRAMES) * WIDE + k];
  const all = Array.from({ length: count }, (_, i) => Math.max(at(i, 0), at(i, 1) + at(i, 2) + at(i, 3))).sort((a, b) => a - b);
  // A single hitch must not flatten the rest.
  const top = Math.max(20, (all[Math.floor(count * 0.97)] ?? 0) * 1.15);
  const y = (ms) => ht - (Math.min(ms, top) / top) * (ht - 12);
  // The names of the lines stand to the right of the bars.
  const wide = w - 84;
  const step = wide / FRAMES;
  const x = (i) => wide - (count - i) * step;
  for (let k = 1; k < WIDE; k++) {
    g.fillStyle = color(COSTS[k - 1][2]);
    for (let i = 0; i < count; i++) {
      let below = 0;
      for (let j = 1; j < k; j++) below += at(i, j);
      const [a, b] = [y(below + at(i, k)), y(below)];
      if (b - a > 0.2) g.fillRect(x(i), a, Math.max(1, step - 0.4), b - a);
    }
  }
  g.font = `11px ${color("--font")}`;
  g.textBaseline = "middle";
  for (const [ms, text] of [[1000 / 60, "60 per second"], [1000 / 30, "30 per second"]]) {
    if (ms > top) continue;
    g.fillStyle = color("--line");
    g.fillRect(0, Math.round(y(ms)), wide, 1);
    g.fillStyle = color("--ink-3");
    g.fillText(text, wide + 8, y(ms));
  }
  g.beginPath();
  for (let i = 0; i < count; i++) g.lineTo(x(i) + step / 2, y(at(i, 0)));
  g.strokeStyle = color("--ink");
  g.lineWidth = 1.2;
  g.lineJoin = "round";
  g.stroke();
}

/** Bars for the costs of a frame, as means over half a second. The full width is one frame at 60 per second. */
function phaseBars() {
  const el = h("dl", { class: "phases", testid: "phases" });
  const rows = new Map();
  const means = new Map();
  const mean = (id, ms) => { const old = means.get(id) ?? ms; const now = old + (ms - old) * 0.35; means.set(id, now); return now; };
  return { el, update: (s) => {
    const of = { step: s.gpu === true ? null : s.step_ms, build: s.build_ms, draw: s.draw_ms, gpu: s.gpu?.ms };
    const list = COSTS.flatMap(([id, label, color]) => [{ id, label, color, ms: of[id] ?? null },
      ...(id === "step" && s.gpu !== true ? s.phases ?? [] : []).map((p, i) => ({ id: `phase-${p.id}`, label: p.label, ms: p.ms, color: INNER[i % INNER.length], inner: true }))]);
    for (const c of list) if (c.ms !== null) c.ms = mean(c.id, c.ms);
    const full = Math.max(1000 / 60, ...list.filter((c) => !c.inner).map((c) => c.ms ?? 0));
    for (const c of list) {
      if (!rows.has(c.id)) {
        const bar = h("i"), value = h("dd"), share = h("small");
        rows.set(c.id, { bar, value, share, el: h("div", { class: c.inner ? "inner" : "", style: { "--of": `var(${c.color})` }, testid: `cost-${c.id}` }, h("dt", {}, h("i"), c.label), h("div", { class: "bar" }, bar), value, h("dd", {}, share)) });
      }
      const row = rows.get(c.id);
      row.bar.style.width = `${((c.ms ?? 0) / full) * 100}%`;
      setText(row.value, c.ms === null ? "–" : `${c.ms.toFixed(2)} ms`);
      setText(row.share, c.ms === null ? "not measured" : `${((c.ms / (1000 / 60)) * 100).toFixed(0)} %`);
    }
    const wanted = list.map((c) => rows.get(c.id).el);
    if (wanted.length !== el.childElementCount || wanted.some((r, i) => el.children[i] !== r)) el.replaceChildren(...wanted);
  } };
}

function curve(canvas, values, color, low = 0) {
  const g = canvas.getContext("2d");
  const { width: w, height: ht } = canvas;
  g.clearRect(0, 0, w, ht);
  const known = values.filter((v) => v !== undefined);
  if (known.length < 2) return;
  const top = Math.max(...known) * 1.12 || 1;
  const x = (i) => (i / (values.length - 1)) * w;
  const y = (v) => ht - 2 - ((v - low) / (top - low)) * (ht - 5);
  const ink = getComputedStyle(document.documentElement).getPropertyValue(color).trim();
  g.beginPath();
  values.forEach((v, i) => v !== undefined && g.lineTo(x(i), y(v)));
  g.strokeStyle = ink;
  g.lineWidth = 2;
  g.lineJoin = "round";
  g.stroke();
  g.lineTo(w, ht);
  g.lineTo(0, ht);
  g.closePath();
  g.globalAlpha = 0.16;
  g.fillStyle = ink;
  g.fill();
  g.globalAlpha = 1;
}

let refreshGraphs = null;
export function showGraphs(owner) {
  const rows = SERIES.filter((s) => !["step", "draw", "gpu"].includes(s.id)).map((s) => {
    const value = h("b", { class: "num" });
    const canvas = h("canvas", { width: 360, height: 64 });
    return { s, value, canvas, el: h("div", { class: "graph", testid: `graph-${s.id}` }, h("div", {}, icon(s.icon, "s"), h("span", { text: s.label }), value), canvas) };
  });
  const card = h("p", { class: "card" });
  const frames = h("canvas", { "aria-hidden": "true", testid: "frame-graph" });
  const now = h("output");
  const bars = phaseBars();
  refreshGraphs = () => {
    paintFrames(frames);
    bars.update(stats());
    const all = Array.from({ length: Math.min(frameAt, FRAMES) }, (_, i) => frameTimes[i * WIDE]).sort((a, b) => a - b);
    const mean = all.reduce((a, b) => a + b, 0) / all.length;
    setText(now, all.length ? `${mean.toFixed(1)} ms per frame, worst ${all.at(-1).toFixed(0)} ms` : "");
    for (const { s, value, canvas } of rows) {
      const last = history[s.id].at(-1);
      setText(value, last === undefined ? "not measured" : `${last.toFixed(s.digits)}${s.unit ? ` ${s.unit}` : ""}`);
      curve(canvas, history[s.id], s.color);
    }
    const { gpu, tets, soft_bodies, joints, solver, recording_bytes } = stats();
    const drawing = gpu === true ? "GPU physics active." : gpu ? `${cardName(gpu.adapter) || "Graphics card without a name"} with ${gpu.backend === "webgpu" ? "WebGPU" : "WebGL2"}: ${count(gpu.triangles)} triangles in ${count(gpu.draw_calls)} calls.` : "Nothing is drawn.";
    const size = pictureSize();
    setText(card, `${size ? size.join(" × ") + " px. " : ""}${drawing} Solver: ${solver}. Soft bodies: ${count(soft_bodies)}, tetrahedra: ${count(tets)}, joints: ${count(joints)}. The recording takes ${bytes(recording_bytes)}.`);
  };
  const box = h("div", { class: "graphs" }, h("header", {}, h("h3", {}, icon("fps", "s"), "Timing"), h("span", { class: "grow" }), now), h("div", { class: "frames" }, frames), bars.el, h("div", { class: "graph-grid" }, rows.map((r) => r.el)), card,
    h("p", { class: "note" }, icon("info", "s"), h("span", { text: "FPS counts viewport draws and falls to zero at rest. The bars estimate simulation time from the step count and smoothed cost per step. The line tracks browser callbacks. A browser does not tell a page how busy the whole computer is, and some browsers do not measure the graphics card or JavaScript." })));
  togglePopover(owner, box, { side: "top", label: "Timing", testid: "performance", onclose: () => { refreshGraphs = null; } });
  refreshGraphs?.();
}
