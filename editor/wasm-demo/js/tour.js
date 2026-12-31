// The tutorial: one part of the studio in the light at a time, enlarged, with something to try.
import { act, byIcon, catalog, choiceOf, onState, state } from "./bridge.js";
import { isFlying, onCamera, pictureOn } from "./camera.js";
import { $, clamp, h, isPhone, reducedMotion, setAttr, setText } from "./dom.js";
import { icon } from "./icons.js";
import { openDrawer, showPanels } from "./layout.js";
import { closeAll } from "./popover.js";
import { setRecording } from "./timeline.js";
import { remember } from "./store.js";

const test = (id) => document.querySelector(`[data-testid="${id}"]`);
const skyNow = () => choiceOf("sky", catalog().skies)?.value;
const cuts = () => state().timeline.markers.filter((m) => m.kind === "cut").length;

/** `done(before)` tells when the reader did it. `before` is what `watch` gave when the step began. */
const STEPS = [
  { icon: "plus", title: "Add a ball", text: "Press the plus, then choose the ball. You can also drag it to a place.", at: () => test("add"), zoom: 2.2, watch: () => state().tree.length, done: (n) => state().tree.length > n },
  { icon: "play", title: "Let it fall", text: "Press play. The simulation runs, and the space bar stops it again.", at: () => test("transport"), zoom: 1.9, done: () => state().playing },
  { icon: "select", title: "Click an object", text: "A small window opens next to it, with color, material and mass. Drag an object to move it.", at: () => $("view"), watch: () => state().selection.join(), done: (s) => state().selection.length > 0 && state().selection.join() !== s, before: () => act({ type: "select", ids: [] }) },
  { icon: "settings", title: "All its properties", text: "The scene is above, the properties are below. Drag a number sideways to change it.", at: () => $("side"), before: () => openDrawer(true), after: () => openDrawer(false) },
  { icon: "cut", title: "Cut it in two", text: "Drag a line across a body with the knife. End inside the body for a partial cut.", at: () => $("view"), before: () => act({ type: "tool", name: "cut" }), watch: () => [cuts(), state().tree.length], done: ([n, nodes]) => cuts() > n || state().tree.length > nodes, after: () => act({ type: "tool", name: "select" }) },
  { icon: "timeline", title: "Go back in time", text: "Everything was recorded. Drag the head to an earlier moment, and go on from there.", at: () => $("time"), before: () => act({ type: "pause" }), zoom: 1.35, done: () => state().timeline.mode === "replay" },
  { icon: "island", title: "Look inside the physics", text: "Open the debug view and switch the islands on. Bodies that touch share a color.", at: () => test("debug"), zoom: 2, watch: () => byIcon("debug", "island")[0]?.value, done: () => byIcon("debug", "island")[0]?.value === true },
  { icon: "sky", title: "Change the light", text: "The sky lights the scene. Choose another one.", at: () => test("sky"), zoom: 2, watch: skyNow, done: (s) => skyNow() !== s },
  { icon: "polygon", title: "Now in 2D", text: "The 2D space has scenes, tools and a solver of its own. Your 3D scene stays as it is.", at: () => test("spaces"), zoom: 1.9, done: () => state().space === "2d" },
  { icon: "export", title: "Take it with you", text: "Export the scene with its animation for Blender or a game engine. That was the tour.", at: () => (isPhone() ? test("burger") : test("export")), zoom: 1.9, done: () => !!document.querySelector("dialog.export") },
];

let running = null;
export function startTour() {
  running?.stop();
  closeAll();
  showPanels();
  // The tour needs a 3D scene with something to cut.
  if (state().space !== "3d") act({ type: "space", space: "3d" });
  if (!state().tree.some((n) => n.group === "rigid")) act({ type: "add", kind: "box" });
  act({ type: "tool", name: "select" });
  if (!state().timeline.enabled) setRecording(true);

  let at = -1;
  let memory;
  let solved = false;
  let spot = { x: 0, y: 0, w: 0, h: 0 };
  const app = $("app");
  const hole = h("div", { class: "hole" });
  const badge = h("span", { class: "tour-icon" });
  const title = h("h2", { id: "tour-title" });
  const text = h("p", { id: "tour-text" });
  const dots = h("div", { class: "dots", "aria-hidden": "true" }, STEPS.map(() => h("i")));
  const back = h("button", { type: "button", class: "btn quiet", text: "Back", testid: "tour-back", onclick: () => go(at - 1) });
  const next = h("button", { type: "button", class: "btn primary", testid: "tour-next", onclick: () => go(at + 1) });
  const skip = h("button", { type: "button", class: "btn quiet", text: "Skip", testid: "tour-skip", onclick: () => stop() });
  const card = h("section", { class: "tour-card", role: "dialog", "aria-labelledby": "tour-title", "aria-describedby": "tour-text", testid: "tour" }, h("header", {}, badge, title), text, h("footer", {}, dots, skip, back, next));
  const layer = h("div", { class: "tour" }, hole, card);
  document.body.append(layer);

  /** Enlarges the studio and brings the part to the middle, as far as the edges of the studio allow. */
  const place = () => {
    const step = STEPS[at];
    const [W, H] = [innerWidth, innerHeight];
    app.style.transition = "none";
    const old = app.style.transform;
    app.style.transform = "";
    const box = step.at()?.getBoundingClientRect();
    app.style.transform = old;
    void app.offsetWidth;
    app.style.transition = "";
    if (!box?.width) {
      app.style.transform = "";
      spot = { x: W / 2, y: H / 2, w: 0, h: 0 };
    } else {
      const most = Math.min((W * 0.96) / box.width, (H * 0.7) / box.height, isPhone() ? 1.5 : 3);
      const s = reducedMotion() ? 1 : clamp(step.zoom ?? 1, 1, Math.max(1, most));
      const x = clamp(W / 2 - (box.left + box.width / 2) * s, W - W * s, 0), y = clamp(H / 2 - (box.top + box.height / 2) * s, H - H * s, 0);
      app.style.transform = s === 1 ? "" : `translate(${x}px, ${y}px) scale(${s})`;
      spot = { x: x + box.left * s - 5, y: y + box.top * s - 5, w: box.width * s + 10, h: box.height * s + 10 };
    }
    hole.style.cssText = `left:${spot.x}px;top:${spot.y}px;width:${spot.w}px;height:${spot.h}px`;
    putCard();
  };

  /** Puts the card where it hides neither the part nor what is open. */
  const putCard = () => {
    const [W, H, w, ht, gap] = [innerWidth, innerHeight, card.offsetWidth, card.offsetHeight, 14];
    const big = spot.w * spot.h > W * H * 0.35;
    const open = [...document.querySelectorAll(".pop")].map((el) => el.getBoundingClientRect()).map((r) => ({ x: r.x, y: r.y, w: r.width, h: r.height }));
    const avoid = big ? open : [spot, ...open];
    const beside = [[spot.x, spot.y + spot.h + gap], [spot.x, spot.y - ht - gap], [spot.x + spot.w + gap, spot.y], [spot.x - w - gap, spot.y]];
    const inside = [[spot.x + 22, spot.y + spot.h - ht - 22], [spot.x + spot.w - w - 22, spot.y + spot.h - ht - 22]];
    const corners = [[W - w - 8, H - ht - 8], [8, H - ht - 8], [W - w - 8, 8], [8, 8]];
    const hidden = ([x, y]) => avoid.reduce((sum, r) => sum + Math.max(0, Math.min(x + w, r.x + r.w) - Math.max(x, r.x)) * Math.max(0, Math.min(y + ht, r.y + r.h) - Math.max(y, r.y)), 0);
    const places = [...(big ? inside : beside), ...corners].map(([x, y]) => [clamp(x, 8, W - w - 8), clamp(y, 8, H - ht - 8)]);
    const best = places.find((p) => hidden(p) === 0) ?? places.reduce((a, b) => (hidden(b) < hidden(a) ? b : a));
    card.style.left = `${best[0]}px`;
    card.style.top = `${best[1]}px`;
  };

  const check = () => {
    const step = STEPS[at];
    if (solved || !step?.done?.(memory)) return;
    solved = true;
    if (at === STEPS.length - 1) return stop();
    card.classList.add("solved");
    badge.replaceChildren(icon("check"));
  };
  function go(to) {
    STEPS[at]?.after?.();
    if (to >= STEPS.length) return stop();
    closeAll();
    at = Math.max(0, to);
    const step = STEPS[at];
    step.before?.();
    memory = step.watch?.();
    solved = false;
    card.classList.remove("solved");
    badge.replaceChildren(icon(step.icon));
    setText(title, step.title);
    setText(text, step.text);
    [...dots.children].forEach((d, i) => { d.className = i < at ? "past" : i === at ? "now" : ""; });
    setAttr(card, "aria-label", `Step ${at + 1} of ${STEPS.length}`);
    back.hidden = at === 0;
    next.textContent = at === STEPS.length - 1 ? "Finish" : "Next";
    place();
    next.focus({ preventScroll: true });
  }
  function stop() {
    if (running !== self) return;
    running = null;
    clearInterval(timer);
    unwatch();
    removeEventListener("resize", place);
    removeEventListener("keydown", onKey);
    app.style.transform = "";
    layer.classList.add("gone");
    setTimeout(() => layer.remove(), 200);
    remember("toured", true);
  }
  const onKey = (event) => event.key === "Escape" && !event.defaultPrevented && stop();
  const unwatch = onState(check);
  const timer = setInterval(() => { check(); if (running === self) putCard(); }, 300);
  addEventListener("resize", place);
  addEventListener("keydown", onKey);
  const self = { stop };
  running = self;
  go(0);
}

/** On the first visit, a small card in the corner that asks. It makes room as soon as the person selects
 * something, flies or opens the camera picture, and asks again at the next visit. */
export function inviteToTour() {
  const leave = () => { card.remove(); stop(); };
  const close = () => { leave(); remember("toured", true); };
  const card = h("aside", { class: "invite", testid: "invite", "aria-label": "Tutorial" }, icon("tutorial", "l"),
    h("div", {}, h("b", { text: "New here?" }), h("p", { text: "Ten short steps show the studio while you use it." }),
      h("div", {}, h("button", { type: "button", class: "btn primary", text: "Start", testid: "invite-start", onclick: () => { close(); startTour(); } }), h("button", { type: "button", class: "btn quiet", text: "Later", onclick: close }))));
  $("view").append(card);
  const stop = onState((s, changed) => { if (changed("selection") && s.selection.length) leave(); });
  onCamera(() => { if (isFlying() || pictureOn()) leave(); });
}
