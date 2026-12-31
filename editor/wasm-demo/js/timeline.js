// The recording: a switch, a ruler, the energy of the scene as a curve, markers, and the head that can be dragged.
import { act, onFrame, onState, state } from "./bridge.js";
import { COMMANDS, invoke } from "./commands.js";
import { $, bytes, clamp, count, drag, h, iconButton, seconds, setAttr, setIcon, setText } from "./dom.js";
import { icon } from "./icons.js";
import { toggleTime } from "./layout.js";
import { showMenu } from "./menu.js";
import { remember, remembered } from "./store.js";
import { toast } from "./toast.js";

const SPEEDS = [0.1, 0.25, 0.5, 1, 2, 4];
const MARK = { cut: "cut", fracture: "fracture", add: "plus", delete: "trash" };
/** The curve needs no more points than a screen has. */
const MOST_POINTS = 4000;
let track, canvas, head, flags, label, memory, energy = [];
let shownFor = "", paintedAt = 0, palette = {};
const kept = { "3d": [], "2d": [] };
/** Number of the last frame. */
const lastOf = (t) => Math.max(0, t.frames - 1);
/** A recording that was switched on later does not start at 0. */
const spanOf = (t) => Math.max(1e-6, t.duration - (t.start ?? 0));
const partOf = (t, time) => clamp((time - (t.start ?? 0)) / spanOf(t), 0, 1);

/** Recording is a choice of the person, for both spaces and for the next visit. */
export function setRecording(on) {
  const held = memory?.used ?? 0;
  remember("record", on);
  act({ type: "timeline", enabled: on });
  if (!on && held > 1024 * 1024) toast(`Recording is off, ${bytes(held)} are free again`, "info", { icon: "record" });
}

export function buildTimeline() {
  const button = (name, props = {}) => iconButton(COMMANDS[name].icon, COMMANDS[name].label, () => invoke(name), { keys: COMMANDS[name].keys, testid: `time-${name}`, ...props });
  memory = { used: 0, el: h("small", { class: "num", testid: "recording-bytes" }) };
  const title = h("b");
  const record = h("button", { type: "button", class: "record", role: "switch", "aria-label": "Record", "aria-checked": "true", tip: "Record the simulation, to go back in time", keys: COMMANDS.record.keys, testid: "time-record", onclick: () => invoke("record") },
    h("i", { class: "switch-face" }), h("span", {}, title, memory.el));
  const loop = button("loop", { "aria-pressed": "false" });
  const play = iconButton("replay", "Replay", () => {
    const t = state().timeline;
    if (t.mode === "replay" && state().playing) act({ type: "pause" });
    else if (t.mode === "replay" && t.frame > 0 && t.frame < lastOf(t)) act({ type: "play" });
    else act({ type: "replay" });
  }, { class: "main", testid: "replay" });
  const speed = h("button", { type: "button", class: "btn quiet num speed", tip: "Speed", "aria-label": "Speed", "aria-haspopup": "menu", "aria-expanded": "false", testid: "speed", onclick: () => showMenu(SPEEDS.map((s) => ({ label: `${s}x`, radio: true, checked: s === state().timeline.speed, run: () => act({ type: "timeline", speed: s }) })), speed, { side: "top", label: "Speed" }) });
  const resume = h("button", { type: "button", class: "btn primary resume", "aria-label": "Continue from here", testid: "resume", onclick: () => invoke("resume") }, icon("play", "s"), h("span", { text: "Continue from here" }));
  const frame = h("output", { class: "num frame", testid: "frame" });
  const total = h("output", { class: "num total", testid: "frames" });
  const time = h("output", { class: "num clock", testid: "clock" });

  canvas = h("canvas", { "aria-hidden": "true" });
  flags = h("div", { class: "flags" });
  head = h("div", { class: "playhead" });
  label = h("output", { class: "track-time num", hidden: true, testid: "track-time" });
  track = h("div", { class: "track", role: "slider", tabIndex: 0, "aria-label": "Frame of the recording", "aria-valuemin": "0", testid: "track" }, canvas, flags, head, label);
  const timeAt = (event) => {
    const t = state().timeline;
    const box = track.getBoundingClientRect();
    return (t.start ?? 0) + clamp((event.clientX - box.left) / box.width, 0, 1) * spanOf(t);
  };
  const showLabel = (event) => {
    label.hidden = !lastOf(state().timeline);
    if (label.hidden) return;
    const box = track.getBoundingClientRect();
    setText(label, `${timeAt(event).toFixed(2)} s`);
    label.style.left = `${clamp(((event.clientX - box.left) / box.width) * track.clientWidth, 26, track.clientWidth - 26)}px`;
  };
  track.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || event.target.closest(".flag") || !lastOf(state().timeline)) return;
    track.classList.add("scrubbing");
    const to = (e) => { showLabel(e); seek({ time: timeAt(e) }); };
    to(event);
    drag(event, { move: (_x, _y, e) => to(e), cursor: "ew-resize", end: () => { track.classList.remove("scrubbing"); label.hidden = !track.matches(":hover"); } });
  });
  track.addEventListener("pointermove", showLabel);
  track.addEventListener("pointerleave", () => { label.hidden = !track.classList.contains("scrubbing"); });
  track.addEventListener("keydown", (event) => {
    const t = state().timeline;
    const to = { Home: 0, End: lastOf(t), PageUp: t.frame + 60, PageDown: t.frame - 60 }[event.key];
    if (to === undefined || !lastOf(t)) return;
    event.preventDefault();
    event.stopPropagation();
    seek({ frame: clamp(to, 0, lastOf(t)) });
  });
  new ResizeObserver(() => { shownFor = ""; paintTrack(); }).observe(track);

  $("time").append(h("div", { class: "time-controls" }, h("div", { class: "record-place" }, record, resume), iconButton("start", "First frame", () => state().timeline.frames && seek({ frame: 0 }), { testid: "first" }), play, loop, speed),
    track,
    h("div", { class: "time-numbers" }, h("div", {}, h("div", {}, frame, h("span", { text: "/" }), total), time),
      button("clear", { small: true }), iconButton("chevron-down", "Hide the timeline", toggleTime, { small: true, keys: "T" })));

  onState((s, changed) => {
    if (changed("space")) {
      energy = kept[s.space];
      shownFor = "";
      const wanted = remembered("record", true);
      if (s.timeline.enabled !== wanted) return act({ type: "timeline", enabled: wanted });
    }
    if (!changed("timeline", "playing")) return;
    const t = s.timeline;
    const replay = t.mode === "replay", last = lastOf(t);
    setAttr(record, "aria-checked", t.enabled);
    record.classList.toggle("running", t.enabled && s.playing && !replay);
    setText(title, t.enabled ? "Recording" : "Recording off");
    setAttr(loop, "aria-pressed", t.loop);
    setText(speed, `${t.speed}x`);
    setIcon(play, replay && s.playing ? "pause" : "replay");
    setAttr(play, "aria-label", replay && s.playing ? "Pause replay" : "Replay");
    play.disabled = !last;
    // The button stands where the switch was, so that the track keeps its width below the pointer.
    resume.hidden = !replay;
    $("time").classList.toggle("replaying", replay);
    setText(frame, count(t.frame));
    setText(total, count(last));
    setText(time, seconds(t.time));
    setAttr(track, "aria-valuemax", last);
    setAttr(track, "aria-valuenow", t.frame);
    setAttr(track, "aria-valuetext", `${t.time.toFixed(2)} seconds, frame ${t.frame} of ${last}`);
    track.classList.toggle("empty", !last);
    // Live frames are always the last one, so the head stands at the end while recording.
    head.style.left = `${last ? partOf(t, t.time) * 100 : 0}%`;
    if (changed("space") || JSON.stringify(t.markers) !== flags.dataset.now || flags.dataset.of !== String(t.duration)) showFlags(t);
    paintTrack();
  });
  onFrame((_ms, s) => {
    showMemory(s);
    const t = state().timeline;
    if (!t.frames) energy.length = 0;
    if (t.mode !== "live" || !t.enabled || !state().playing) return;
    while (energy.length && energy.at(-1)[0] >= t.time) energy.pop();
    energy.push([t.time, s.energy]);
    if (energy.length > MOST_POINTS) energy.splice(0, energy.length, ...energy.filter((_, i) => i % 2 === 0));
    paintTrack();
  });
}

function showMemory(s) {
  if (memory.used === s.recording_bytes && memory.el.textContent) return;
  memory.used = s.recording_bytes;
  const coarse = s.recording_stride > 1 ? `, 1 of ${s.recording_stride} steps` : "";
  setText(memory.el, state().timeline.enabled ? `${bytes(s.recording_bytes)} of ${bytes(s.recording_limit)}${coarse}` : "Costs nothing");
}

let wanted = null;
/** Many moves in one frame become one seek. */
export function seek(to) {
  if (!wanted) requestAnimationFrame(() => { const next = wanted; wanted = null; act({ type: "seek", ...next }); });
  wanted = to;
}
/** Goes some frames on or back, and stops there. */
export function nudge(by) {
  const t = state().timeline;
  if (lastOf(t)) seek({ frame: clamp((wanted?.frame ?? t.frame) + by, 0, lastOf(t)) });
}

function showFlags(t) {
  flags.dataset.now = JSON.stringify(t.markers);
  flags.dataset.of = t.duration;
  flags.replaceChildren(...t.markers.map((m) => h("button", {
    type: "button", class: `flag ${m.kind}`, "aria-label": `${m.label}, frame ${m.frame}`, tip: `${m.label}, ${m.time.toFixed(2)} s`, testid: "flag",
    style: { left: `${partOf(t, m.time) * 100}%` }, onclick: () => act({ type: "seek", frame: m.frame }),
  }, icon(MARK[m.kind] ?? "marker", "s"))));
}

/** Ruler above, and the energy below: a collision is a step down, a push a step up. */
function paintTrack() {
  const t = state().timeline;
  const w = track.clientWidth, hgt = track.clientHeight, scale = Math.min(devicePixelRatio, 2);
  const theme = document.documentElement.dataset.theme;
  const key = `${w}|${hgt}|${t.frames}|${theme}|${state().space}|${energy.length}|${t.start}`;
  if (!w || key === shownFor) return;
  // While it records, a few times a second are enough.
  const now = performance.now();
  if (state().playing && t.mode === "live" && now - paintedAt < 80) return;
  [shownFor, paintedAt] = [key, now];
  canvas.width = w * scale;
  canvas.height = hgt * scale;
  const g = canvas.getContext("2d");
  g.scale(scale, scale);
  const of = `${theme}|${state().space}`;
  if (palette.of !== of) palette = { of, style: getComputedStyle(track) };
  const color = (name) => palette[name] ??= palette.style.getPropertyValue(name).trim();
  const ruler = 16;
  const start = lastOf(t) ? t.start ?? 0 : 0;
  const length = lastOf(t) ? spanOf(t) : 4;
  const x = (time) => ((time - start) / length) * w;
  const every = [0.1, 0.25, 0.5, 1, 2, 5, 10, 30, 60, 120, 300, 600].find((s) => (s / length) * w > 62) ?? 1200;
  g.font = `11px ${color("--font")}`;
  g.textBaseline = "middle";
  for (let i = Math.floor(start / every); i * every <= start + length + 1e-6; i++) {
    const at = Math.round(x(i * every)) + 0.5;
    g.fillStyle = color("--line");
    g.fillRect(at, ruler - 5, 1, hgt - ruler + 5);
    for (let k = 1; k < 5; k++) g.fillRect(Math.round(at + (k * every * w) / length / 5), ruler - 3, 1, 3);
    g.fillStyle = color("--ink-3");
    if (at < w - 34) g.fillText(`${Number((i * every).toFixed(2))} s`, at + 4, 8);
  }
  if (!lastOf(t)) return;
  const each = Math.ceil(energy.length / w);
  const values = energy.filter(([when], i) => when >= start && when <= start + length && i % each === 0);
  const top = Math.max(1e-6, ...values.map(([, v]) => v));
  const floor = hgt - 1;
  const y = (v) => floor - Math.sqrt(Math.max(0, v) / top) * (hgt - ruler - 6);
  if (!values.length) return;
  g.beginPath();
  g.moveTo(x(values[0][0]), floor);
  for (const [when, v] of values) g.lineTo(x(when), y(v));
  g.lineTo(x(values.at(-1)[0]), floor);
  g.closePath();
  g.fillStyle = color("--space");
  g.globalAlpha = 0.28;
  g.fill();
  g.globalAlpha = 0.9;
  g.strokeStyle = color("--space");
  g.lineWidth = 1.2;
  g.beginPath();
  values.forEach(([when, v]) => g.lineTo(x(when), y(v)));
  g.stroke();
  g.globalAlpha = 1;
}
