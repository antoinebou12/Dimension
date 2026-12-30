// A dish in which patterns grow, and a map of all patterns by feed and kill. In 3D, V is the height.

import { View, colors, draggable } from "../view.js";
import { Plot } from "../plot.js";
import { Ground, MovingBlock } from "../ground.js";
import { Pixels } from "../pixels.js";
import { DISH_COLORS, NAMED } from "../dish.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const SIZE = 256;
/** In 3D, every second cell is a corner of the ground. */
const EVERY = 2;
/** Radius of a drop in cells. Much larger ones starve in their middle before they can grow. */
const BRUSH = 5;
/** Units of time per frame, and milliseconds that they may take. */
const [SPEED, BUDGET] = [24, 4];
const MAP = { width: 240, height: 180, feed: [0.08, 0.002], kill: [0.044, 0.07], time: 12000, budget: 1.5 };
const KINDS = [
  ["cells", "Dividing cells"], ["spots", "Spots"], ["stripes", "Stripes"], ["coral", "Coral"],
  ["holes", "Holes"], ["waves", "Restless waves"], ["even", "From an even mix"],
];
const TEXTS = {
  cells: "Look at one drop. It grows, uses up the U in its middle, and splits in two. This goes on until the dish is full.",
  spots: "The drops grow into rings, and the rings break up into spots. The spots divide until the dish is full, and they keep their distance.",
  stripes: "The drops grow into rings, and the rings bend and break into long stripes that keep their distance.",
  coral: "The drops grow into rings. Then each ring bulges, and the bulges become arms that branch.",
  holes: "V spreads over the whole dish. What stays are small dark holes with a lot of U.",
  waves: "Rings of V run outwards, break, and die where they meet. New ones start from the pieces, and the dish never comes to rest.",
  even: "All cells start with the same mix, except for differences of 1% by chance. Now U spreads four times as fast as V, and some of these differences grow into stripes.",
  own: "Your own settings. The pattern that is already there changes into another one, or it dies out.",
  empty: "Nearly all V is gone, and it does not come back by itself. Paint some with the pointer, or pick another pattern.",
};

export function mount(root, { PatternDish }) {
  const kind = choice(root, "Pattern", KINDS, "cells", () => pick());
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const view = new Ground(left, "A square dish. Dark places have a lot of U, light places a lot of V. Drag to paint, or use the arrow keys and the space bar on the map", { className: "square paint", fit: [SIZE / 2, SIZE / 2], tall: 0.2, yaw: 0.5, pitch: 0.75, keys: true });
  const { canvas } = view;
  const block = new MovingBlock([-SIZE / 2, -SIZE / 2, SIZE / 2, SIZE / 2], SIZE / EVERY, SIZE / EVERY);
  view.setShape("dish", () => block);
  const map = stage(side, "A map of patterns. The kill rate grows to the right, the feed rate upwards. The dot shows the settings of the dish, and you can drag it", "paint pattern-map");
  const say = caption(side);
  const sliders = controls(side);
  const slider = (name, options, onChange) => sliders.slider(name, options, onChange);
  const feed = slider("Feed", { min: 0.002, max: 0.08, step: 0.0001, value: 0.03, format: (v) => v.toFixed(4) }, () => own());
  const kill = slider("Kill", { min: 0.044, max: 0.07, step: 0.0001, value: 0.06, format: (v) => v.toFixed(4) }, () => own());
  const ratio = slider("U spreads", { min: 1, max: 6, step: 0.25, value: 2, format: (v) => (v === 1 ? "as fast as V" : `${v} times as fast as V`) }, () => {
    startMap();
    own();
  });
  const bar = controls(root);
  const tool = bar.select("Pointer", [["add", "Adds V"], ["wipe", "Wipes V away"]], "add");
  const pause = bar.button("Pause", () => {
    paused = !paused;
    pause.textContent = paused ? "Go on" : "Pause";
  });
  bar.button("New start", () => begin(seed + 1));
  const numbers = readouts(root, { v: "Mean of V", time: "Time" });

  const plane = new View(map, { flat: true });
  const dish = new PatternDish(SIZE, SIZE);
  const small = new PatternDish(MAP.width, MAP.height);
  const [picture, atlas] = [new Pixels(SIZE, SIZE), new Pixels(MAP.width, MAP.height)];
  let seed = 1;
  let time = 0;
  let mapTime = 0;
  let paused = false;
  let pointer = null;
  const cursor = { x: SIZE / 2, y: SIZE / 2, shown: false };
  let dirty = true;

  function pick() {
    const { feed: f, kill: k } = NAMED[kind.value] ?? { feed: 0.05, kill: 0.0605 };
    const before = ratio.value;
    [feed.value, kill.value, ratio.value] = [f, k, kind.value === "even" ? 4 : 2];
    if (ratio.value !== before) startMap();
    begin(seed);
  }

  function begin(next) {
    seed = next;
    time = 0;
    dish.set(feed.value, kill.value, ratio.value);
    if (kind.value === "even") dish.even(feed.value, kill.value, seed);
    else dish.drops(NAMED[kind.value]?.drops ?? 9, BRUSH, seed);
    dirty = true;
  }

  function own() {
    kind.value = "own";
    dish.set(feed.value, kill.value, ratio.value);
    dirty = plane.dirty = true;
  }

  function startMap() {
    small.setMap(new Float32Array(MAP.feed), new Float32Array(MAP.kill), ratio.value);
    small.drops(260, 5, 4);
    mapTime = 0;
  }

  // Painting with the pointer, or with the arrow keys and the space bar.
  const paint = (x, y) => {
    dish.paint(x, y, tool.value === "add" ? BRUSH : 3 * BRUSH, tool.value === "wipe");
    dirty = true;
  };
  const place = (e) => {
    const [x, y] = view.unproject(e, [0, 0, 0]);
    return [x + SIZE / 2, SIZE / 2 - y];
  };
  const line = (e) => {
    const to = place(e);
    const steps = Math.ceil(Math.hypot(to[0] - pointer[0], to[1] - pointer[1]) / 4) || 1;
    for (let i = 1; i <= steps; i++) paint(...[0, 1].map((k) => pointer[k] + ((to[k] - pointer[k]) * i) / steps));
    pointer = to;
  };
  canvas.addEventListener("pointerdown", (e) => {
    // Beside the dish, the pointer turns the picture.
    if (!view.meets(e)) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    pointer = place(e);
    cursor.shown = false;
    line(e);
  });
  canvas.addEventListener("pointermove", (e) => pointer && line(e));
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => {
    pointer = null;
    view.busy = false;
  });
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: [-6, 0], ArrowRight: [6, 0], ArrowUp: [0, -6], ArrowDown: [0, 6], " ": [0, 0], Enter: [0, 0] }[e.key];
    // In 3D, the arrow keys turn the picture.
    if (!step || view.goal) return;
    e.preventDefault();
    cursor.x = (cursor.x + step[0] + SIZE) % SIZE;
    cursor.y = (cursor.y + step[1] + SIZE) % SIZE;
    cursor.shown = true;
    if (!step[0] && !step[1]) paint(cursor.x, cursor.y);
    dirty = true;
  });
  canvas.addEventListener("blur", () => {
    cursor.shown = false;
    dirty = true;
  });

  const plot = () => new Plot(plane, { x: MAP.kill, y: [...MAP.feed].reverse(), box: [40, 18, -20, -38] });
  draggable(plane, () => [plot().handle([kill.value, feed.value], (k, f) => {
    [kill.value, feed.value] = [k, f];
    // Close to a pattern with a name, the dot jumps to it.
    const near = Object.values(NAMED).find((n) => Math.hypot((n.kill - k) / 0.0006, (n.feed - f) / 0.002) < 1);
    if (near) [kill.value, feed.value] = [near.kill, near.feed];
    own();
  }, 1e9)]);

  function drawMap() {
    plane.clear();
    const p = plot();
    const { c } = p;
    atlas.draw(c, p.left, p.top, p.right - p.left, p.bottom - p.top, { smooth: true });
    p.axes({ x: "Kill", y: "Feed", grid: false, xs: [0.045, 0.05, 0.055, 0.06, 0.065, 0.07], ys: [0.02, 0.04, 0.06, 0.08], formatX: (v) => v.toFixed(3), formatY: (v) => v.toFixed(2) });
    for (const { kill: k, feed: f } of Object.values(NAMED)) {
      c.beginPath();
      c.arc(p.px(k), p.py(f), 4, 0, 7);
      c.strokeStyle = "#ffffff";
      c.lineWidth = 1.5;
      c.stroke();
    }
    p.dot([kill.value, feed.value], 7, colors.s2);
  }

  function draw() {
    view.clear();
    const c = view.context;
    if (view.solid) {
      block.set(dish.heights(EVERY));
      view.drawShape(DISH_COLORS);
    } else picture.rgba(dish.picture(DISH_COLORS)).draw(c, 0, 0, view.width, view.height, { smooth: true });
    if (cursor.shown && !view.solid) {
      c.beginPath();
      c.arc((cursor.x / SIZE) * view.width, (cursor.y / SIZE) * view.height, (BRUSH / SIZE) * view.width, 0, 7);
      c.strokeStyle = "#ffffff";
      c.lineWidth = 2;
      c.stroke();
    }
    view.flush();
    const mean = dish.meanV();
    numbers.set({ v: mean.toFixed(3), time: Math.round(time).toLocaleString("en") });
    say(TEXTS[mean < 0.0005 && time > 200 ? "empty" : kind.value]);
  }

  /** Runs in pieces of a few units until the time for this frame is used up. */
  function run(target, units, budget) {
    const end = performance.now() + budget;
    let done = 0;
    while (done < units && performance.now() < end) {
      target.run(2);
      done += 2;
    }
    return done;
  }

  startMap();
  pick();
  return {
    redraw: () => (dirty = plane.dirty = true),
    frame() {
      if (mapTime < MAP.time) {
        mapTime += run(small, MAP.time - mapTime, MAP.budget);
        atlas.rgba(small.picture(DISH_COLORS));
        plane.dirty = true;
      }
      if (!paused) {
        time += run(dish, SPEED, BUDGET);
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      if (plane.dirty) drawMap();
      dirty = view.dirty = plane.dirty = false;
    },
  };
}
