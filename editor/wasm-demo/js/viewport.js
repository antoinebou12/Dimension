// The canvas: which graphics interface draws it, and what the pointer does on it.
import { act, attempt, onState, parse, state, studio } from "./bridge.js";
import { objectMenu } from "./commands.js";
import { flyWheel, holdFly } from "./camera.js";
import { $, errorText, h, isPhone, setText } from "./dom.js";
import { icon } from "./icons.js";
import { showMenu } from "./menu.js";
import { canBeSharp, drew, forget, pixelRatio, resolution } from "./pace.js";
import { closeAll } from "./popover.js";
import { showQuick } from "./quick.js";
import { toast } from "./toast.js";
import { markInView, uvOpen } from "./uv.js";

let canvas = null;
let ready = false;
let failed = null;
export let busy = false;
export let backend = null;
/** Name of the graphics card, as the browser tells it. Rust does not get it with WebGPU. */
export let card = "";
const watchers = new Set();
export const onBackend = (f) => watchers.add(f);

/** Starts drawing with `wanted`: "auto", "webgpu" or "webgl2". A canvas keeps its first kind, so there is a new one each time. */
export async function attach(wanted) {
  if (busy) return;
  const next = h("canvas", { tabIndex: 0, "aria-label": "Viewport. Drag to turn. Use two fingers to pan and pinch to zoom, or zoom with the wheel.", testid: "canvas" });
  const old = canvas;
  const back = backend;
  busy = true;
  $("view").prepend(next);
  const wait = h("div", { class: "starting", role: "status", testid: "starting" }, h("i", { class: "spin" }), h("span", { text: `Starting ${NAMES[wanted] ?? "the viewport"}` }));
  $("view").append(wait);
  // The shaders keep the page busy for a second or two, so the message has to be on the screen before.
  await new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
  try {
    await studio.attach(next, wanted);
    canvas = next;
    old?.remove();
    listen(next);
    backend = parse(studio.stats()).gpu.backend;
    card = backend === "webgpu" ? await cardOfBrowser() : "";
    failed?.remove();
    failed = null;
    ready = true;
    broken = false;
    forget();
    resize();
    studio.draw();
  } catch (error) {
    next.remove();
    const why = errorText(error);
    if (old) {
      toast(`${NAMES[wanted] ?? "The viewport"} does not start: ${why}`, "bad");
      // The old canvas may have lost its surface, so the old kind starts again on a new one.
      ready = false;
      canvas = null;
      old.remove();
      busy = false;
      return attach(back);
    }
    showFailure(why);
  } finally {
    wait.remove();
    busy = false;
    for (const f of watchers) f(backend, ready);
  }
}

const NAMES = { webgpu: "WebGPU", webgl2: "WebGL2" };
async function cardOfBrowser() {
  const info = (await navigator.gpu?.requestAdapter().catch(() => null))?.info;
  return info ? info.description || [info.vendor, info.architecture].filter(Boolean).join(" ") : "";
}

function showFailure(why) {
  ready = false;
  failed?.remove();
  failed = h("div", { class: "no-gpu", role: "alert", testid: "no-gpu" }, icon("gpu", "l"), h("h2", { text: "The viewport cannot draw" }),
    h("p", { text: "This browser offers neither WebGPU nor WebGL2 here. Scenes, simulation, files and offline rendering still work. Try hardware acceleration in the settings of the browser, or another browser." }),
    h("p", { class: "why", text: why }),
    h("button", { type: "button", class: "btn", text: "Try again", onclick: () => attach("auto") }));
  $("view").prepend(failed);
}

/** Also before the first picture, because the view of a scene depends on it. */
export function resize() {
  redraw();
  setPixels(resolution());
}
export let pictures = 0;
export const pictureSize = () => canvas ? [canvas.width, canvas.height] : null;
let pixels = 1;
function setPixels(share) {
  const { clientWidth: w, clientHeight: ht } = $("view");
  pixels = share;
  if (w && ht) studio.resize(w, ht, pixelRatio(w, ht, Math.min(devicePixelRatio, isPhone() ? 2 : 3), share));
}
let broken = false;
let stale = 2;
/** A picture that shows everything already is not drawn again, which saves the battery. */
export const redraw = () => { stale = 2; };
export function drawIfNew(now) {
  pendingPinch?.();
  if (stale > 0) {
    if (pixels !== resolution()) setPixels(resolution());
    if (!draw()) return;
    pictures++;
    stale -= 1;
    drew(now);
  } else if (pixels < 1 && canBeSharp(now)) {
    setPixels(1);
    if (draw()) pictures++;
  } else if (studio.polish()) {
    redraw();
  }
}
export function draw() {
  if (!ready || busy || broken) return false;
  try {
    studio.draw();
    return true;
  } catch (error) {
    broken = true;
    recover(errorText(error));
    return false;
  }
}

/** Copies what a camera, or else the one of the scene, sees to a small canvas: the middle of the picture, 16 to 9. The
 * picture of the viewport has to follow in the same task. False if there is no camera, null if nothing draws now. */
export function copyCamera(target, id) {
  if (!ready || busy || broken) return null;
  if (!studio.drawCamera(id)) return false;
  const w = Math.min(canvas.width, (canvas.height * 16) / 9), ht = (w * 9) / 16;
  target.getContext("2d").drawImage(canvas, (canvas.width - w) / 2, (canvas.height - ht) / 2, w, ht, 0, 0, target.width, target.height);
  stale = Math.max(stale, 1);
  return true;
}

let lastLoss = -Infinity;
/** A graphics card can go away, for example when its driver starts again. A new canvas gets a new one. */
function recover(why) {
  if (performance.now() - lastLoss < 20_000) return toast(`Drawing stopped: ${why}`, "bad", { ms: Infinity });
  lastLoss = performance.now();
  toast(`The graphics card stopped (${why}). It starts again.`, "info");
  if (!busy) setTimeout(() => attach(backend));
}

/** Point of an event in pixels of the viewport, also while the page is zoomed by the tutorial. */
export function local(event) {
  const box = $("view").getBoundingClientRect();
  return [((event.clientX - box.left) * $("view").clientWidth) / box.width, ((event.clientY - box.top) * $("view").clientHeight) / box.height];
}
export function toPage(x, y) {
  const box = $("view").getBoundingClientRect();
  return { x: box.left + (x * box.width) / $("view").clientWidth, y: box.top + (y * box.height) / $("view").clientHeight };
}
export const overView = (event) => document.elementsFromPoint(event.clientX, event.clientY).some((el) => el.id === "view" || el === canvas);

export function addAtPointer(kind, event) {
  const at = ready ? [...studio.place(...local(event))] : [];
  act({ type: "add", kind, ...(at.length === 3 ? { at } : {}) });
}

let readout = null;
/** How far the drag went so far, next to the pointer. */
function showReadout(text, event) {
  if (!text && !readout) return;
  readout ??= $("view").appendChild(h("output", { class: "readout num", testid: "readout" }));
  readout.hidden = !text;
  if (!text) return;
  setText(readout, text);
  const [x, y] = local(event);
  readout.style.translate = `${Math.min(x + 18, $("view").clientWidth - readout.offsetWidth - 6)}px ${Math.max(6, y - 34)}px`;
}

const bits = (e) => (e.shiftKey ? 1 : 0) | (e.ctrlKey || e.metaKey ? 2 : 0) | (e.altKey ? 4 : 0);
function send(kind, event, button = event.button, buttons = event.buttons, keys = bits(event)) {
  const answer = attempt(() => parse(studio.pointer(kind, ...local(event), button, buttons, keys)));
  if (!answer) return {};
  if (answer.changed) redraw();
  if (answer.cursor && canvas && canvas.style.cursor !== answer.cursor) canvas.style.cursor = answer.cursor;
  showReadout(answer.readout, event);
  if (answer.message) toast(answer.message, "info", state().tool === "cut" ? { icon: "cut" } : {});
  return answer;
}

let pendingPinch = null;
function listen(el) {
  pendingPinch = null;
  const fingers = new Map();
  let pinch = null;
  // Sample both fingers together before drawing, or before either finger lifts.
  function applyPinch() {
    pendingPinch = null;
    const now = spread(fingers);
    if (now.clientX !== pinch.clientX || now.clientY !== pinch.clientY) send("move", now, 1, 4, 0);
    if (now.size !== pinch.size) {
      studio.wheel((pinch.size - now.size) * 3, ...local(now));
      redraw();
    }
    pinch = now;
  }
  /** The press of the right button. Windows sends `contextmenu` after its release, Linux and macOS at the
   * press, when nobody knows yet whether it becomes a click, a drag or a flight. So the menu waits. */
  let right = null;
  const openMenu = (event) => {
    if (state().sketching) return endSketch();
    pick(event);
    showMenu(objectMenu(), { x: event.clientX, y: event.clientY }, { label: "Object", testid: "context-menu" });
  };
  el.addEventListener("pointerdown", (event) => {
    if (fingers.size >= 2) return;
    el.focus({ preventScroll: true });
    el.setPointerCapture(event.pointerId);
    fingers.set(event.pointerId, event);
    if (fingers.size === 2) {
      // Two fingers zoom, and move the view like a drag with the middle button.
      send("leave", event);
      pinch = spread(fingers);
      send("down", pinch, 1, 4, 0);
      return;
    }
    if (event.button === 2) {
      right = { x: event.clientX, y: event.clientY, moved: false, held: true, asked: false };
      if (state().space === "3d") holdFly(true);
    }
    if (fingers.size === 1) send("down", event);
  });
  el.addEventListener("pointermove", (event) => {
    if (fingers.has(event.pointerId)) fingers.set(event.pointerId, event);
    if (pinch) {
      if (fingers.size === 2) pendingPinch = applyPinch;
      return;
    }
    if (right && Math.hypot(event.clientX - right.x, event.clientY - right.y) > 4) right.moved = true;
    send("move", event);
  });
  const up = (event) => {
    const press = right;
    const flew = holdFly(false);
    if (press) {
      press.held = false;
      press.moved ||= flew;
      if (press.asked) right = null;
    }
    if (!fingers.has(event.pointerId)) return;
    if (pendingPinch === applyPinch) applyPinch();
    fingers.delete(event.pointerId);
    if (pinch) {
      if (fingers.size === 1) send("up", pinch, 1, 0, 0);
      if (!fingers.size) pinch = null;
      return;
    }
    const answer = send(event.type === "pointerup" ? "up" : "leave", event);
    if (answer.popover && uvOpen()) markInView(answer.popover.id, answer.popover.x, answer.popover.y);
    else if (answer.popover) showQuick(answer.popover.id, toPage(answer.popover.x, answer.popover.y));
    if (press?.asked && !press.moved && event.type === "pointerup") openMenu(event);
  };
  el.addEventListener("pointerup", up);
  el.addEventListener("pointercancel", up);
  el.addEventListener("lostpointercapture", (event) => {
    if (fingers.has(event.pointerId)) up(event);
  });
  el.addEventListener("pointerleave", (event) => !fingers.size && send("leave", event));
  el.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || !fingers.size) return;
    if (right) right.moved = true;
    holdFly(false);
    send("leave", [...fingers.values()][0], 0, 0, 0);
    pendingPinch = null;
    fingers.clear();
    pinch = null;
    event.stopPropagation();
  });
  el.addEventListener("dblclick", (event) => send("double", event));
  el.addEventListener("wheel", (event) => {
    event.preventDefault();
    if (flyWheel(event.deltaY)) return;
    studio.wheel(event.deltaY * (event.deltaMode === 1 ? 33 : 1), ...local(event));
    redraw();
  }, { passive: false });
  el.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    if (right?.held) {
      right.asked = true;
      return;
    }
    const moved = right?.moved;
    right = null;
    if (!moved) openMenu(event);
  });
}

function spread(fingers) {
  const [a, b] = [...fingers.values()];
  if (!b) return null;
  return { size: Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY), clientX: (a.clientX + b.clientX) / 2, clientY: (a.clientY + b.clientY) / 2 };
}

/** Selects what is under the pointer, unless it is part of the selection already. */
export function pick(event) {
  const { selection, tool } = state();
  if (event.clientX === 0 && event.clientY === 0) return;
  if (tool !== "select") act({ type: "tool", name: "select" });
  send("down", event, 0, 1, 0);
  const id = send("up", event, 0, 0, 0).popover?.id;
  if (id !== undefined && selection.includes(id) && selection.length > 1) act({ type: "select", ids: selection });
  if (tool !== "select") act({ type: "tool", name: tool });
}

/** Closes the outline that is being drawn, like a double click. */
export const endSketch = () => send("double", { clientX: 0, clientY: 0 }, 0, 0, 0);

export function buildViewport() {
  new ResizeObserver(resize).observe($("view"));
  addEventListener("resize", resize);
  onState((s, changed) => {
    if (!changed("space")) return;
    document.documentElement.dataset.space = s.space;
    closeAll();
  });
}

/** A small picture of the viewport for the list of recent scenes. */
export function thumbnail(width = 240, height = 150) {
  if (!ready || !draw()) return null;
  const small = h("canvas", { width, height });
  const scale = Math.max(width / canvas.width, height / canvas.height);
  small.getContext("2d").drawImage(canvas, (width - canvas.width * scale) / 2, (height - canvas.height * scale) / 2, canvas.width * scale, canvas.height * scale);
  return small.toDataURL("image/webp", 0.7);
}
export const pictureOfView = () => new Promise((done, fail) => {
  if (!draw()) return fail(new Error("The viewport does not draw"));
  canvas.toBlob((blob) => (blob ? done(blob) : fail(new Error("The browser gave no picture"))), "image/png");
});
