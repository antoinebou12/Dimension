// The viewport as the path tracer sees it. Its picture lies over the live one as long as nothing changes.
import { state, studio } from "./bridge.js";
import { crew } from "./crew.js";
import { $, count, h, paint, setText } from "./dom.js";
import { settings } from "./offline.js";
import { toast } from "./toast.js";

/** Milliseconds without a change until it starts, less if only the camera moved, and the most pixels it draws. */
const REST = 220;
const TURN = 60;
const PIXELS = 520_000;

let on = false;
/** The workers, and the scene and size that they have. */
let team = null;
let loaded = "";
let canvas = null;
let note = null;
let key = "";
let since = 0;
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
    team?.kill();
    [team, loaded] = [null, ""];
    canvas.remove();
    note.remove();
  }
  for (const f of watchers) f(on);
}

function hide() {
  canvas.classList.remove("shown");
  setText(note, "");
}

/** The key without the camera. */
const scene = (text) => text.split("|")[0];

/** Call it for each frame. */
export function traceView(now) {
  if (!on) return;
  const { clientWidth: w, clientHeight: ht } = $("view");
  const next = state().space === "3d" ? `${w} ${ht} ${studio.pictureKey()}` : "";
  if (next !== key) {
    [key, since, started] = [next, now, false];
    team?.stop();
    hide();
  } else if (next && !started && now - since > (scene(next) === loaded ? TURN : REST)) {
    started = true;
    start(w, ht);
  }
}

function start(w, ht) {
  team ??= crew(show);
  if (scene(key) === loaded) return team.turn(studio.offlineLook());
  loaded = scene(key);
  const scale = Math.min(devicePixelRatio, Math.sqrt(PIXELS / (w * ht)));
  const [width, height] = [w, ht].map((v) => Math.max(16, Math.round(v * scale)));
  team.start({ ...settings(), width, height, transparent: false }, studio.offlineScene());
}

function show(data) {
  if (data.type === "error") {
    toggleTraced(false);
    return toast(data.early ? "This browser cannot trace the view in the background. “Render image” still works." : data.message, "bad");
  }
  // While it waits, tiles of the old view can still arrive.
  if (!started) return;
  if (data.now) setText(note, `${count(data.now.samples)} / ${count(data.now.target)}`);
  if (!data.pixels) return;
  paint(canvas, data.pixels, data.now.width, data.now.height);
  canvas.classList.add("shown");
}
