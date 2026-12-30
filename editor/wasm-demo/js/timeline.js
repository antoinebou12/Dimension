// The recording: a ruler, the energy of the scene as a curve, markers, and the head that can be dragged.
import { act, onFrame, onState, state } from "./bridge.js";
import { COMMANDS, invoke } from "./commands.js";
import { $, clamp, count, drag, h, iconButton, seconds, setAttr, setIcon, setText } from "./dom.js";
import { icon } from "./icons.js";
import { toggleTime } from "./layout.js";
import { showMenu } from "./menu.js";

const SPEEDS = [0.1, 0.25, 0.5, 1, 2, 4];
const MARK = { cut: "cut", fracture: "fracture", add: "plus", delete: "trash" };
let track, canvas, head, flags, energy = [];
let shownFor = "", paintedAt = 0, palette = {};
const kept = { "3d": [], "2d": [] };
/** Number of the last frame. */
const lastOf = (t) => Math.max(0, t.frames - 1);

export function buildTimeline() {
  const button = (name, props = {}) => iconButton(COMMANDS[name].icon, COMMANDS[name].label, () => invoke(name), { keys: COMMANDS[name].keys, testid: `time-${name}`, ...props });
  const record = button("record", { class: "record", "aria-pressed": "true" });
  const loop = button("loop", { "aria-pressed": "false" });
  const play = iconButton("replay", "Replay", () => {
    const t = state().timeline;
    if (t.mode === "replay" && state().playing) act({ type: "pause" });
    else if (t.mode === "replay" && t.frame > 0 && t.frame < lastOf(t)) act({ type: "play" });
    else act({ type: "replay" });
  }, { class: "main", testid: "replay" });
  const speed = h("button", { type: "button", class: "btn quiet num speed", tip: "Speed of the replay", "aria-label": "Speed of the replay", "aria-haspopup": "menu", "aria-expanded": "false", testid: "speed", onclick: () => showMenu(SPEEDS.map((s) => ({ label: `${s}x`, radio: true, checked: s === state().timeline.speed, run: () => act({ type: "timeline", speed: s }) })), speed, { side: "top", label: "Speed" }) });
  const mode = h("span", { class: "mode", testid: "mode" }, h("i"), h("span"));
  const resume = h("button", { type: "button", class: "btn primary", testid: "resume", onclick: () => invoke("resume") }, icon("play", "s"), "Continue from here");
  const frame = h("output", { class: "num frame", testid: "frame" });
  const total = h("output", { class: "num total", testid: "frames" });
  const time = h("output", { class: "num clock", testid: "clock" });

  canvas = h("canvas", { "aria-hidden": "true" });
  flags = h("div", { class: "flags" });
  head = h("div", { class: "playhead" });
  track = h("div", { class: "track", role: "slider", tabIndex: 0, "aria-label": "Frame of the recording", "aria-valuemin": "0", testid: "track" }, canvas, flags, head);
  track.addEventListener("pointerdown", (event) => {
    if (event.target.closest(".flag") || !lastOf(state().timeline)) return;
    const to = (e) => {
      const box = track.getBoundingClientRect();
      seek(Math.round(clamp((e.clientX - box.left) / box.width, 0, 1) * lastOf(state().timeline)));
    };
    to(event);
    drag(event, { move: (_x, _y, e) => to(e), cursor: "ew-resize" });
  });
  track.addEventListener("keydown", (event) => {
    const t = state().timeline;
    const to = { ArrowRight: t.frame + (event.shiftKey ? 10 : 1), ArrowLeft: t.frame - (event.shiftKey ? 10 : 1), Home: 0, End: lastOf(t), PageUp: t.frame + 60, PageDown: t.frame - 60 }[event.key];
    if (to === undefined || !lastOf(t)) return;
    event.preventDefault();
    event.stopPropagation();
    seek(clamp(to, 0, lastOf(t)));
  });
  new ResizeObserver(() => { shownFor = ""; paintTrack(); }).observe(track);

  $("time").append(h("div", { class: "time-controls" }, record, iconButton("start", "First frame", () => state().timeline.frames && seek(0), { testid: "first" }), play, loop, speed, mode),
    track,
    h("div", { class: "time-numbers" }, h("div", {}, h("div", {}, frame, h("span", { text: "/" }), total), time), resume,
      button("clear", { small: true }), iconButton("chevron-down", "Hide the timeline", toggleTime, { small: true, keys: "T" })));

  onState((s, changed) => {
    if (changed("space")) { energy = kept[s.space]; shownFor = ""; }
    if (!changed("timeline", "playing")) return;
    const t = s.timeline;
    const replay = t.mode === "replay", last = lastOf(t);
    setAttr(record, "aria-pressed", t.enabled);
    setAttr(loop, "aria-pressed", t.loop);
    setText(speed, `${t.speed}x`);
    setIcon(play, replay && s.playing ? "pause" : "replay");
    setAttr(play, "aria-label", replay && s.playing ? "Pause replay" : "Replay");
    play.disabled = !last;
    resume.hidden = !replay;
    $("time").classList.toggle("replaying", replay);
    mode.className = `mode ${replay ? "replay" : t.enabled ? (s.playing ? "rec" : "ready") : "off"}`;
    setText(mode.lastChild, replay ? "Replay" : t.enabled ? (s.playing ? "Recording" : "Ready") : "Not recording");
    setText(frame, count(t.frame));
    setText(total, count(last));
    setText(time, seconds(t.time));
    setAttr(track, "aria-valuemax", last);
    setAttr(track, "aria-valuenow", t.frame);
    setAttr(track, "aria-valuetext", `${t.time.toFixed(2)} seconds, frame ${t.frame} of ${last}`);
    track.classList.toggle("empty", !last);
    // Live frames are always the last one, so the head stands at the end while recording.
    head.style.left = `${last ? clamp(t.frame / last, 0, 1) * 100 : 0}%`;
    if (changed("space") || JSON.stringify(t.markers) !== flags.dataset.now || flags.dataset.of !== String(t.frames)) showFlags(t);
    paintTrack();
  });
  onFrame((_ms, s) => {
    const t = state().timeline;
    if (!t.frames) energy.length = 0;
    if (t.mode !== "live" || !t.enabled || !state().playing) return;
    while (energy.length && energy.at(-1)[0] >= t.time) energy.pop();
    energy.push([t.time, s.energy]);
    paintTrack();
  });
}

let wanted = null;
/** Many moves in one frame become one seek. */
function seek(frame) {
  if (wanted === null) requestAnimationFrame(() => { act({ type: "seek", frame: wanted }); wanted = null; });
  wanted = frame;
}

function showFlags(t) {
  flags.dataset.now = JSON.stringify(t.markers);
  flags.dataset.of = t.frames;
  flags.replaceChildren(...t.markers.map((m) => h("button", {
    type: "button", class: `flag ${m.kind}`, "aria-label": `${m.label}, frame ${m.frame}`, tip: `${m.label}, frame ${m.frame}`, testid: "flag",
    style: { left: `${(m.frame / Math.max(1, lastOf(t))) * 100}%` }, onclick: () => act({ type: "seek", frame: m.frame }),
  }, icon(MARK[m.kind] ?? "marker", "s"))));
}

/** Ruler above, and the energy below: a collision is a step down, a push a step up. */
function paintTrack() {
  const t = state().timeline;
  const w = track.clientWidth, hgt = track.clientHeight, scale = Math.min(devicePixelRatio, 2);
  const theme = document.documentElement.dataset.theme;
  const key = `${w}|${hgt}|${t.frames}|${theme}|${state().space}|${energy.length}`;
  if (!w || key === shownFor) return;
  // While it records, a few times a second are enough.
  const now = performance.now();
  if (state().playing && t.mode === "live" && now - paintedAt < 80) return;
  [shownFor, paintedAt] = [key, now];
  canvas.width = w * scale;
  canvas.height = hgt * scale;
  const g = canvas.getContext("2d");
  g.scale(scale, scale);
  if (palette.theme !== theme) palette = { theme, style: getComputedStyle(track) };
  const color = (name) => palette[name] ??= palette.style.getPropertyValue(name).trim();
  const ruler = 15;
  const length = t.duration || 4;
  const every = [0.1, 0.25, 0.5, 1, 2, 5, 10, 30, 60, 120, 300, 600].find((s) => (s / length) * w > 62) ?? 1200;
  g.font = `10.5px ${color("--draft")}`;
  g.textBaseline = "middle";
  for (let i = 0; i * every <= length + 1e-6; i++) {
    const x = Math.round(((i * every) / length) * w) + 0.5;
    g.fillStyle = color("--line");
    g.fillRect(x, ruler - 5, 1, hgt - ruler + 5);
    for (let k = 1; k < 5; k++) g.fillRect(Math.round(x + (k * every * w) / length / 5), ruler - 3, 1, 3);
    g.fillStyle = color("--ink-3");
    if (x < w - 34) g.fillText(`${Number((i * every).toFixed(2))} s`, x + 4, 7);
  }
  if (!lastOf(t)) return;
  const each = Math.ceil(energy.length / w);
  const values = energy.filter(([when], i) => when <= length && i % each === 0);
  const top = Math.max(1e-6, ...values.map(([, v]) => v));
  const floor = hgt - 1;
  const y = (v) => floor - Math.sqrt(Math.max(0, v) / top) * (hgt - ruler - 6);
  g.beginPath();
  g.moveTo(0, floor);
  for (const [when, v] of values) g.lineTo((when / length) * w, y(v));
  g.lineTo(values.length ? (values.at(-1)[0] / length) * w : 0, floor);
  g.closePath();
  g.fillStyle = color("--space");
  g.globalAlpha = 0.28;
  g.fill();
  g.globalAlpha = 0.9;
  g.strokeStyle = color("--space");
  g.lineWidth = 1.2;
  g.beginPath();
  values.forEach(([when, v]) => g.lineTo((when / length) * w, y(v)));
  g.stroke();
  g.globalAlpha = 1;
}
