// The camera of the scene: its view, its live picture in the corner, and flying through the scene.
import { act, onFrame, onState, selected, state, studio } from "./bridge.js";
import { $, clamp, h, iconButton, setAttr, setIcon, setText } from "./dom.js";
import { icon } from "./icons.js";
import { remember, remembered } from "./store.js";
import { toast } from "./toast.js";
import { copyCamera, redraw } from "./viewport.js";

// ---- View and picture

const hasCamera = () => state().tree.some((n) => n.kind === "camera");
export function cameraFromView() {
  const had = hasCamera();
  if (act({ type: "camera_from_view" })) toast(had ? "The camera stands here now" : "A camera stands here now", "good", { icon: "camera" });
}
/** To the picture of the scene camera, and back to where the view was. */
export function toggleCameraView() {
  if (state().camera_view) act({ type: "view", name: "free" });
  else if (hasCamera()) act({ type: "view", name: "camera" });
  else toast("This scene has no camera", "info", { icon: "camera", action: { label: "Put one here", run: cameraFromView } });
}

let pinned = remembered("camera-picture", false);
let inset, picture, none, grow, title;
export const pictureOn = () => pinned;
export function togglePicture(on = !pinned) {
  pinned = on;
  remember("camera-picture", on);
  show();
}

/** Like in other editors, a selected camera shows its picture by itself. */
const wanted = () => state().space === "3d" && (pinned || !!chosen());
/** The selected camera, or the one that rides on the selected robot. */
function chosen() {
  const [first] = selected();
  if (!first || state().space !== "3d") return null;
  const rides = () => state().tree.find((n) => n.kind === "camera" && n.parent === first.id);
  return first.kind === "camera" ? first : ["car", "rover"].includes(first.kind) ? rides() ?? null : null;
}
let drawn = "", drawnAt = 0, cost = 0;
function show() {
  inset.hidden = !wanted();
  setText(title, chosen()?.name ?? "Camera");
  drawn = "";
  for (const f of watchers) f();
}
/** Paints the picture a few times a second, and more seldom where it takes long. Runs before the picture of the viewport is drawn. */
export function paintCamera(time) {
  if (inset.hidden || !state().tree.length) return;
  const now = performance.now();
  const key = `${state().revision}|${state().tree_key}|${time}|${document.documentElement.dataset.theme}|${picture.width}|${chosen()?.id}`;
  if (key === drawn || now - drawnAt < Math.max(90, cost * 12)) return;
  const there = copyCamera(picture, chosen()?.id);
  if (there === null) return;
  [drawn, drawnAt, cost] = [key, now, performance.now() - now];
  picture.hidden = !there;
  none.hidden = there;
}

// ---- Flying

/** Right, up, ahead. By place on the keyboard, so that it works on every layout. */
const WAYS = { KeyW: [0, 0, 1], KeyS: [0, 0, -1], KeyA: [-1, 0, 0], KeyD: [1, 0, 0], KeyE: [0, 1, 0], KeyQ: [0, -1, 0] };
const held = new Set();
let on = false;
let holding = null;
let speed = remembered("fly-speed", 4);
let fast = false;
const watchers = new Set();
/** Calls `f` when flying starts or ends, when its speed changes, and when the picture comes or goes. */
export const onCamera = (f) => watchers.add(f);
const tell = () => { for (const f of watchers) f(); };
export const flySpeed = () => speed;
export const isFlying = () => on || !!holding?.flew;

function sync() {
  studio.setFlying(isFlying());
  tell();
}
export function toggleFly(next = !on) {
  if (on === next) return;
  on = next;
  held.clear();
  sync();
}
/** The right button is down: now the letters fly. Returns what the viewport asks at the end: whether it flew. */
export function holdFly(down) {
  const flew = !!holding?.flew;
  holding = down ? { flew: false } : null;
  if (!down && !on) held.clear();
  if (flew) sync();
  return flew;
}
/** True if the key belongs to flying now. */
export function flyKey(event) {
  if (!(on || holding) || event.ctrlKey || event.metaKey || event.altKey) return false;
  fast = event.shiftKey;
  if (event.key === "Shift") return true;
  if (!WAYS[event.code]) return false;
  held.add(event.code);
  if (holding && !holding.flew) {
    holding.flew = true;
    sync();
  }
  return true;
}
/** True if the wheel changes the speed now. */
export function flyWheel(delta) {
  if (!isFlying()) return false;
  speed = clamp(speed * 1.15 ** (delta > 0 ? -1 : 1), 0.2, 200);
  remember("fly-speed", Math.round(speed * 100) / 100);
  tell();
  return true;
}

export function buildCamera() {
  picture = h("canvas", { width: 480, height: 270, role: "img", "aria-label": "What the camera of the scene sees" });
  none = h("div", { class: "no-camera", hidden: true }, h("p", { text: "This scene has no camera" }), h("button", { type: "button", class: "btn", onclick: cameraFromView }, icon("camera", "s"), "Put one here"));
  title = h("span", { class: "camera-name", text: "Camera" });
  grow = iconButton("grow", "Larger", () => {
    const large = inset.classList.toggle("large");
    remember("camera-large", large);
    size();
  }, { small: true, testid: "camera-size" });
  inset = h("section", { class: `camera-picture ${remembered("camera-large", false) ? "large" : ""}`, hidden: true, "aria-label": "Camera picture", testid: "camera-picture" }, picture, none,
    h("footer", {}, icon("camera", "s"), title, h("span", { class: "grow" }),
      iconButton("marker", "Camera from this view", cameraFromView, { small: true, keys: "Shift+C", testid: "camera-here" }), grow,
      iconButton("close", "Close", () => { togglePicture(false); inset.hidden = true; }, { small: true })));
  const size = () => {
    const large = inset.classList.contains("large");
    [picture.width, picture.height] = large ? [960, 540] : [480, 270];
    setIcon(grow, large ? "shrink" : "grow");
    setAttr(grow, "aria-label", large ? "Smaller" : "Larger");
    grow.dataset.tip = large ? "Smaller" : "Larger";
    drawn = "";
  };
  size();
  $("view").append(inset);
  onState((_s, changed) => {
    if (changed("space") && on) toggleFly(false);
    if (changed("space", "selection", "tree")) show();
  });
  addEventListener("keyup", (event) => { held.delete(event.code); fast = event.shiftKey; });
  addEventListener("blur", () => held.clear());
  onFrame((ms) => {
    if (!held.size || !isFlying()) return;
    const way = [0, 0, 0];
    for (const code of held) WAYS[code].forEach((v, i) => { way[i] += v; });
    const length = Math.hypot(...way);
    if (!length) return;
    const step = (speed * (fast ? 3 : 1) * Math.min(ms, 100)) / 1000 / length;
    studio.fly(...way.map((v) => v * step));
    redraw();
  });
}
