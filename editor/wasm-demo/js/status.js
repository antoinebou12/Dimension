// The line at the bottom: what the scene holds, and what it costs. A click opens the graphs.
import { onFrame, stats, wasmBytes } from "./bridge.js";
import { $, bytes, count, h, setText } from "./dom.js";
import { icon } from "./icons.js";
import { togglePopover } from "./popover.js";
import { card as cardOfBrowser } from "./viewport.js";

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
  const cost = { fps: item("fps", "fps", "Frames per second", spark), cpu: item("cpu", "cpu", "Simulation and drawing on the processor"), gpu: item("gpu", "gpu", "Graphics card"), memory: item("memory", "memory", "Memory of the page") };
  const performanceButton = h("button", { type: "button", class: "perf", "aria-label": "Performance", "aria-expanded": "false", testid: "perf", onclick: () => showGraphs(performanceButton) }, Object.values(cost).map((c) => c.el));
  const holds = [["time", "clock", "Time in the scene"], ["steps", "step", "Steps"], ["bodies", "cube", "Bodies, and how many are awake"], ["particles", "particles", "Particles"], ["contacts", "contact", "Contacts"], ["islands", "island", "Islands: groups that are solved on their own"], ["replays", "replay", "Replays"]]
    .map(([id, name, label]) => [id, item(id, name, label)]);
  $("status").append(performanceButton, h("span", { class: "grow" }), ...holds.map(([, i]) => i.el));
  for (const el of performanceButton.querySelectorAll("[data-tip]")) el.removeAttribute("aria-label");
  const scene = Object.fromEntries(holds);

  let since = 0, frames = 0, slow = 0;
  setInterval(measureJs, 2000);
  measureJs();
  onFrame((ms, s) => {
    since += ms;
    frames += 1;
    if (since < 200) return;
    const gpu = s.gpu ?? {};
    const now = { fps: (frames * 1000) / since, step: s.step_ms, draw: s.build_ms + s.draw_ms, gpu: gpu.ms ?? undefined, wasm: (s.wasm_bytes || wasmBytes()) / MB, js: jsBytes === undefined ? undefined : jsBytes / MB, vram: gpu.bytes ? gpu.bytes / MB : undefined };
    since = frames = 0;
    for (const { id } of SERIES) {
      history[id].push(now[id]);
      if (history[id].length > LENGTH) history[id].shift();
    }
    setText(cost.fps.value, now.fps.toFixed(0));
    setText(cost.cpu.value, `${(now.step + now.draw).toFixed(1)} ms`);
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
  const rows = SERIES.map((s) => {
    const value = h("b", { class: "num" });
    const canvas = h("canvas", { width: 480, height: 72 });
    return { s, value, canvas, el: h("div", { class: "graph", testid: `graph-${s.id}` }, h("div", {}, icon(s.icon, "s"), h("span", { text: s.label }), value), canvas) };
  });
  const card = h("p", { class: "card" });
  refreshGraphs = () => {
    for (const { s, value, canvas } of rows) {
      const last = history[s.id].at(-1);
      setText(value, last === undefined ? "not measured" : `${last.toFixed(s.digits)}${s.unit ? ` ${s.unit}` : ""}`);
      curve(canvas, history[s.id], s.color);
    }
    const { gpu, tets, soft_bodies, joints, solver, recording_bytes } = stats();
    const drawing = gpu ? `${cardName(gpu.adapter) || "Graphics card without a name"} with ${gpu.backend === "webgpu" ? "WebGPU" : "WebGL2"}: ${count(gpu.triangles)} triangles in ${count(gpu.draw_calls)} calls.` : "Nothing is drawn.";
    setText(card, `${drawing} Solver: ${solver}. Soft bodies: ${count(soft_bodies)}, tetrahedra: ${count(tets)}, joints: ${count(joints)}. The recording takes ${bytes(recording_bytes)}.`);
  };
  const box = h("div", { class: "graphs" }, h("h3", {}, icon("fps", "s"), "Performance"), h("div", { class: "graph-grid" }, rows.map((r) => r.el)), card,
    h("p", { class: "note" }, icon("info", "s"), h("span", { text: "These are the costs of this page. A browser does not tell a page how busy the whole computer is, and some browsers do not measure the graphics card or JavaScript." })));
  togglePopover(owner, box, { side: "top", label: "Performance", testid: "performance", onclose: () => { refreshGraphs = null; } });
  refreshGraphs?.();
}
