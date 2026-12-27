// A river from the side. It flows over a bump, gets faster than its own waves, and jumps back.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

const [CELLS, SIZE] = [250, 0.1];
const LENGTH = CELLS * SIZE;
/** Where the bump is, and half of its width. */
const [TOP, HALF] = [9, 2];
const GRAVITY = 9.81;
/** Distance of the upright lines that swim along, in seconds of flow. */
const EVERY = 0.7;

export function mount(root, { ShallowLab }) {
  const canvas = stage(root, "A river from the side, which flows to the right over a bump. Click to throw a stone into it.", "tall");
  legend(root, [["s1", "Slower than its waves"], ["s2", "Faster than its waves"]]);
  const bar = controls(root);
  const bump = bar.slider("Height of the bump", { min: 0, max: 0.6, step: 0.05, value: 0.4, format: (v) => `${Math.round(100 * v)} cm` }, () => set());
  const flow = bar.slider("Water per second", { min: 0.2, max: 2, step: 0.1, value: 1, format: (v) => `${v} m³ per meter` }, () => set());
  const level = bar.slider("Level at the end", { min: 0.4, max: 1.6, step: 0.02, value: 0.78, format: (v) => `${v} m` }, () => set());
  bar.button("Throw a stone", () => stone(TOP + HALF + 3));
  const say = caption(root);
  const numbers = readouts(root, { before: "Froude number before the bump", over: "On the top", fastest: "Highest value", lost: "Height lost behind the bump" });
  const view = new View(canvas, { flat: true });
  const place = (i) => (i + 0.5) * SIZE;
  const ground = () => Float64Array.from({ length: CELLS }, (_, i) => Math.max(0, bump.value * (1 - ((place(i) - TOP) / HALF) ** 2)));
  const lab = new ShallowLab(ground(), CELLS, SIZE);
  lab.set(0.012, true, true);
  lab.fill(level.value);
  /** Upright lines in the water that move with it. */
  let swimmers = [];
  let next = 0;
  let plot = null;

  function set() {
    lab.setGround(ground());
    lab.side(0, "inflow", flow.value);
    lab.side(1, "lake", level.value);
  }

  function stone(x) {
    lab.pour(x, SIZE / 2, 0.45, 0.09 * SIZE);
  }

  canvas.addEventListener("pointerdown", (e) => {
    const box = canvas.getBoundingClientRect();
    const [x] = plot.at(e.clientX - box.left, e.clientY - box.top);
    if (x > 0 && x < LENGTH) stone(x);
  });

  function draw() {
    view.clear();
    const [depths, speeds, froudes, grounds] = [lab.depths(), lab.speeds(), lab.froudes(), lab.grounds()];
    plot = new Plot(view, { x: [0, LENGTH], y: [0, 2.2], box: [44, 26, -14, -40] });
    plot.axes({ x: "Meters", y: "Meters" });
    const top = (i) => grounds[i] + depths[i];
    const at = (x) => Math.max(0, Math.min(CELLS - 1, Math.floor(x / SIZE)));
    plot.clip(() => {
      for (let i = 0; i < CELLS; i++) {
        const fast = Math.max(0, Math.min(1, (froudes[i] - 0.95) / 0.1));
        const color = mix(colors.stage, mix(colors.s1, colors.s2, fast), 0.55);
        const [a, b] = [i ? (top(i - 1) + top(i)) / 2 : top(i), i + 1 < CELLS ? (top(i + 1) + top(i)) / 2 : top(i)];
        // A little wider than the cell, so that no gaps are between them.
        plot.band([[i * SIZE, 0, a], [place(i), 0, top(i)], [(i + 1.06) * SIZE, 0, b]], color);
      }
      for (const x of swimmers) {
        const i = at(x);
        plot.line([[x, grounds[i] + 0.02], [x, top(i) - 0.02]], fade(colors.ink, 0.35), 1.5);
      }
      plot.band([[0, 0, grounds[0]], ...Array.from(grounds, (z, i) => [place(i), 0, z]), [LENGTH, 0, grounds[CELLS - 1]]], colors.shape);
      plot.line(Array.from(grounds, (z, i) => [place(i), z]), colors.muted, 1.5);
      plot.line(Array.from(grounds, (z, i) => [place(i), top(i)]), colors.ink, 1.5);
    });

    const head = (i) => top(i) + speeds[i] ** 2 / (2 * GRAVITY);
    const [first, last] = [30, CELLS - 10];
    const highest = froudes.slice(20, last).reduce((a, b) => Math.max(a, b), 0);
    const summit = froudes[at(TOP)];
    numbers.set({ before: digits(froudes[first], 2), over: digits(summit, 2), fastest: digits(highest, 2), lost: `${Math.max(0, 100 * (head(first) - head(last))).toFixed(0)} cm` });
    const jump = Array.from(froudes).findIndex((f, i) => i > at(TOP) && f > 1.15 && froudes[Math.min(CELLS - 1, i + 5)] < 1);
    if (jump > 0) plot.label(plot.px(place(jump + 3)), plot.py(top(jump + 5)) - 12, "The jump", { align: "center" });
    say(highest < 1
      ? "All of the water is slower than its waves. The surface gets lower over the bump, although the ground gets higher there."
      : froudes[first] > 1
        ? "The water is faster than its waves everywhere. It can not feel the bump before it gets there, and climbs over it."
        : jump > 0
          ? "On the top, the water is as fast as its waves. Behind it, no wave can come back upstream. In the jump, the water is suddenly slow and deep again."
          : "Behind the bump, the water is faster than its waves up to the end. Raise the level at the end, and a jump comes in from the right.");
  }

  function swim(time) {
    const speeds = lab.speeds();
    swimmers = swimmers.map((x) => x + time * speeds[Math.max(0, Math.min(CELLS - 1, Math.floor(x / SIZE)))]).filter((x) => x < LENGTH);
    next -= time;
    if (next <= 0) {
      swimmers.push(0.01);
      next = EVERY;
    }
  }

  set();
  // The river finds its shape before anybody looks.
  lab.advance(60, 12000);
  for (let i = 0; i < 400; i++) swim(0.05);
  return {
    redraw: () => draw(),
    frame(dt) {
      lab.advance(dt, 100);
      swim(dt);
      draw();
      view.dirty = false;
    },
  };
}
