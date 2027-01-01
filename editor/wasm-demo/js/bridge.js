// The only module that talks to Rust. Everybody else reads `state()` and sends commands.
import { gpuStats, startGpu, stopGpu, tickGpu } from "./gpu-rigid.js";
import init, { Studio } from "../pkg/editor.js";
import { errorText } from "./dom.js";
import { toast } from "./toast.js";

export let studio = null;
let wasm = null;
let now = null;
let seen = -1;
let shown = null;
let counters = null;
let offers = null;
const watchers = new Set();
const tickers = new Set();

/** Calls `f(state, changed)` once per frame if the state changed. `changed("tree")` tells what. */
export function onState(f) {
  watchers.add(f);
  return () => watchers.delete(f);
}
export function onFrame(f) {
  tickers.add(f);
  return () => tickers.delete(f);
}

/** The compiled WASM. Workers get it, so that they do not compile it again. */
export let compiled;

export async function load() {
  const file = new URL("../pkg/editor_bg.wasm", import.meta.url);
  // It fails if the server gives the file another type. Then `init` finds another way.
  compiled = await WebAssembly.compileStreaming(fetch(file)).catch(() => undefined);
  wasm = await init({ module_or_path: compiled });
  studio = new Studio();
  read();
  counters = parse(studio.stats());
}

export const parse = (value) => (typeof value === "string" ? (value ? JSON.parse(value) : null) : value ?? null);

function read() {
  const revision = studio.revision();
  if (revision === seen) return;
  seen = revision;
  const { space, tree, tree_key } = now ?? {};
  now = parse(studio.state(tree_key));
  // With thousands of objects the tree is most of the state, so Rust leaves it out while it is the same.
  now.tree ??= tree;
  if (now.space !== space) offers = parse(studio.catalog());
}

export const state = () => now;
export const catalog = () => offers;
export const stats = () => counters;
/** What the robots with SLAM know. */
export const maps = () => parse(studio.maps());
/** For tests and scripts, which do not wait for the next frame. */
export const statsNow = () => ({ ...parse(studio.stats()), ...gpuStats() });

export function playGpu() {
  if (act({ type: "play" })) startGpu(studio, () => act({ type: "pause" }));
}
export const wasmBytes = () => wasm?.memory?.buffer.byteLength ?? 0;

/** Sends a command. Fails with a message for people. */
export function run(command) {
  const answer = parse(studio.run(typeof command === "string" ? command : JSON.stringify(command)));
  read();
  if (!now.playing) stopGpu();
  return answer;
}

/** Runs something that may fail, and shows the message then. Returns null if it failed. */
export function attempt(f) {
  try {
    const answer = f() ?? {};
    read();
    return answer;
  } catch (error) {
    toast(errorText(error), "bad");
    return null;
  }
}
export const act = (command) => attempt(() => run(command));

/** Limits and steps come with the rounding of 32 bits, 0.0099999998 instead of 0.01. */
function tidy(panel) {
  for (const field of panel.sections.flatMap((s) => s.fields)) {
    for (const key of ["min", "max", "step"]) if (field[key] !== undefined) field[key] = Number(field[key].toPrecision(6));
  }
  return panel;
}

let panels = new Map();
let panelsOf = -1;
/** Fields of a tab, or null if there is no such tab now. `fresh` asks again, for values that move with the simulation. */
export function inspect(tab, fresh = false) {
  if (panelsOf !== seen) {
    panels = new Map();
    panelsOf = seen;
  }
  if (fresh || !panels.has(tab)) {
    try {
      panels.set(tab, tidy(parse(studio.inspect(tab))));
    } catch {
      panels.set(tab, null);
    }
  }
  return panels.get(tab);
}
export const fieldsOf = (tab) => inspect(tab)?.sections.flatMap((s) => s.fields) ?? [];
/** With several objects selected in 2D, what they are made of and how they move changes for all of them. */
export function setField(field, value) {
  const { selection, space } = now;
  const all = space === "2d" && selection.length > 1 && field.id === selection[0] && /^(material|physics|soft)\./.test(field.path);
  return act(all ? { type: "set_all", ids: selection, path: field.path, value } : { type: "set", id: field.id, path: field.path, value });
}

const near = (a, b) => (Array.isArray(a) ? Array.isArray(b) && a.every((v, i) => near(v, b[i])) : typeof a === "number" ? Math.abs(a - b) < 1e-3 : a === b);
/** Whether the scene already has every value that a preset sets. */
export const isChosen = (command) => command?.type === "batch" && command.commands.every((c) => near(c.value, fieldsOf("world").find((f) => f.path === c.path)?.value));

/** The choice in a tab that offers these catalog items, for example the skies. */
export function choiceOf(tab, items = []) {
  const ids = new Set(items.map((item) => item.id));
  return fieldsOf(tab).find((f) => f.type === "choice" && f.options?.some((o) => ids.has(o.value)));
}
export const byIcon = (tab, ...names) => names.map((name) => fieldsOf(tab).find((f) => f.icon === name)).filter(Boolean);

/** Advances the simulation and tells everybody what changed since the last frame. True if there is something new to draw. */
export function frame(ms) {
  const moved = tickGpu(studio, ms, now.playing);
  const before = shown;
  const previousNotice = counters.brush_notice;
  counters = { ...parse(studio.stats()), ...gpuStats() };
  if (counters.brush_notice && counters.brush_notice !== previousNotice) toast(counters.brush_notice, "bad");
  read();
  follow();
  tell();
  for (const f of tickers) f(ms, counters);
  return moved || shown !== before;
}

/** The simulation does not change the revision, so the clock of the state follows the counters. */
function follow() {
  const { frame, frames, time, replays } = counters;
  const t = now.timeline;
  if (t.frame === frame && t.frames === frames && t.time === time) return;
  now = { ...now, timeline: { ...t, frame, frames, time, replays, duration: t.mode === "live" ? time : t.duration } };
}

function tell() {
  if (shown === now) return;
  const before = shown;
  shown = now;
  const known = new Map();
  const changed = (...keys) => keys.some((key) => {
    if (!known.has(key)) known.set(key, !before || (before[key] !== now[key] && JSON.stringify(before[key]) !== JSON.stringify(now[key])));
    return known.get(key);
  });
  for (const f of watchers) f(now, changed);
}

let index = { tree: null, nodes: new Map() };
export function nodeOf(id) {
  if (index.tree !== now.tree) index = { tree: now.tree, nodes: new Map(now.tree.map((n) => [n.id, n])) };
  return index.nodes.get(id) ?? null;
}
export const selected = () => now.selection.map(nodeOf).filter(Boolean);
