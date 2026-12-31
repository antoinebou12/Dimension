// The viewport as the path tracer sees it. Its picture lies over the live one as long as nothing changes.
import { state, studio } from "./bridge.js";
import { $, count, h, paint, setText } from "./dom.js";
import { settings } from "./offline.js";
import { toast } from "./toast.js";

/** Milliseconds without a change until it starts, and the most pixels it draws. */
const REST = 220;
const PIXELS = 520_000;

let on = false;
let worker = null;
let canvas = null;
let note = null;
let key = "";
let since = 0;
let run = 0;
let started = false;
const watchers = new Set();
export const onTraced = (f) => watchers.add(f);
export const isTraced = () => on;

export function toggleTraced(next = !on) {
  if (next === on) return;
  on = next;
  key = "";
  if (on) {
    canvas ??= h("canvas", { class: "traced", testid: "traced", "aria-hidden": "true" });
    note ??= h("output", { class: "traced-note num", testid: "traced-note" });
    $("view").append(canvas, note);
    hide();
  } else {
    worker?.terminate();
    worker = null;
    canvas.remove();
    note.remove();
  }
  for (const f of watchers) f(on);
}

function hide() {
  canvas.classList.remove("shown");
  setText(note, "");
}

/** Call it for each frame. */
export function traceView(now) {
  if (!on) return;
  const { clientWidth: w, clientHeight: ht } = $("view");
  const next = state().space === "3d" ? `${studio.pictureKey()} ${w} ${ht}` : "";
  if (next !== key) {
    [key, since, started] = [next, now, false];
    run += 1;
    worker?.postMessage({ type: "stop" });
    hide();
  } else if (next && !started && now - since > REST) {
    started = true;
    start(w, ht);
  }
}

function start(w, ht) {
  if (!worker) {
    worker = new Worker(new URL("./offline-worker.js", import.meta.url), { type: "module" });
    worker.onmessage = ({ data }) => data.run === run && show(data);
    worker.onerror = (event) => {
      event.preventDefault();
      toggleTraced(false);
      toast("This browser cannot trace the view in the background. “Render image” still works.", "bad");
    };
  }
  const scale = Math.min(devicePixelRatio, Math.sqrt(PIXELS / (w * ht)));
  const [width, height] = [w, ht].map((v) => Math.max(16, Math.round(v * scale)));
  const scene = studio.offlineScene();
  const options = JSON.stringify({ ...settings(), width, height, transparent: false });
  worker.postMessage({ type: "start", run, options, scene: scene.buffer }, [scene.buffer]);
}

function show(data) {
  if (data.type === "error") {
    toggleTraced(false);
    return toast(data.message, "bad");
  }
  if (data.now) setText(note, `${count(data.now.samples)} / ${count(data.now.target)}`);
  if (!data.pixels) return;
  paint(canvas, data.pixels, data.now.width, data.now.height);
  canvas.classList.add("shown");
}
