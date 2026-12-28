// A funnel full of grains. Lines show the forces between them, and the hole gets blocked.

import { View, colors, draggable, fade, mix } from "../view.js";
import { Stopwatch, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot, ticks } from "../plot.js";

const COUNT = 320;
const GRAIN = 0.02;
const FRAME = 1 / 60;
/** Pixels of line for a newton, and the widest line. */
const [WIDTH, WIDEST] = [7, 11];
/** Seconds that the curve shows. */
const PAST = 20;

export function mount(root, { DemHopper }) {
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "A funnel full of grains. Lines between the grains show how hard they press. You can pull the two ends of the funnel apart.", "tall");
  legend(left, [["shape", "Grain"], ["s2", "Force, wider is stronger"], ["s3", "Pull here to change the opening"]]);

  const bar = controls(right);
  const wide = (v) => `${Number(v).toFixed(1)} grains`;
  const opening = bar.slider("Opening", { min: 1.5, max: 5, step: 0.1, value: 3, format: wide }, (v) => hopper.setOpening(v * GRAIN));
  const friction = bar.slider("Friction μ", { min: 0, max: 1, step: 0.05, value: 0.5 }, (v) => hopper.setFriction(v));
  const forces = bar.toggle("Show the forces", true);
  const buttons = controls(right);
  buttons.button("Shake", () => hopper.shake());
  buttons.button("Start again", () => reset());
  const numbers = readouts(right, { state: "Funnel", flow: "Grains per second", passed: "Grains that fell out", time: "Computing time for a picture" });
  right.append(h("h3", {}, "Grains per second"));
  const curve = stage(right, "How many grains fell out per second during the last 20 seconds", "low");

  const view = new View(canvas, { flat: true, target: [0, 0.192, 0], fit: [0.3, 0.306] });
  const small = new View(curve, { flat: true });
  const watch = new Stopwatch();
  let hopper = null;
  let history = [];
  let clock = 0;
  let spare = 0;
  let seed = 1;

  function reset() {
    hopper?.free();
    hopper = new DemHopper(COUNT, opening.value * GRAIN, friction.value, seed++);
    history = [];
    clock = 0;
  }

  draggable(view, () => [-1, 1].map((side) => {
    const half = 0.5 * opening.value * GRAIN;
    return {
      at: [side * half, half, 0],
      move: ([x]) => {
        opening.value = (2 * Math.max(0, side * x)) / GRAIN;
        hopper.setOpening(opening.value * GRAIN);
      },
    };
  }));

  function draw() {
    const { context: c, scale } = view;
    view.clear();
    c.save();
    c.translate(hopper.shift * scale, 0);
    const at = (x, y) => view.project([x, y, 0]);
    const grains = hopper.grains();
    c.beginPath();
    const marks = new Path2D();
    for (let i = 0; i < grains.length; i += 4) {
      const [x, y] = at(grains[i], grains[i + 1]);
      const [r, angle] = [grains[i + 2] * scale, grains[i + 3]];
      c.moveTo(x + r, y);
      c.arc(x, y, r, 0, 7);
      // A mark near the edge, so that you can see a grain turn.
      const [mx, my] = [x + 0.6 * r * Math.cos(angle), y - 0.6 * r * Math.sin(angle)];
      marks.moveTo(mx + 0.16 * r, my);
      marks.arc(mx, my, 0.16 * r, 0, 7);
    }
    const edge = mix(colors.shape, colors.ink, 0.3);
    c.fillStyle = colors.shape;
    c.fill();
    c.strokeStyle = edge;
    c.lineWidth = 1;
    c.stroke();
    c.fillStyle = edge;
    c.fill(marks);

    if (forces.checked) {
      const chains = hopper.chains();
      c.strokeStyle = colors.s2;
      c.lineCap = "round";
      for (let i = 0; i < chains.length; i += 5) {
        const width = Math.min(WIDEST, WIDTH * chains[i + 4]);
        if (width < 0.2) continue;
        c.beginPath();
        c.moveTo(...at(chains[i], chains[i + 1]).slice(0, 2));
        c.lineTo(...at(chains[i + 2], chains[i + 3]).slice(0, 2));
        c.lineWidth = width;
        c.stroke();
      }
    }

    const walls = hopper.walls();
    c.strokeStyle = colors.ink;
    c.lineWidth = 4;
    c.lineCap = "round";
    // The lid is only there for grains that jump, so it is not drawn.
    for (let i = 0; i < 16; i += 4) {
      c.beginPath();
      c.moveTo(...at(walls[i], walls[i + 1]).slice(0, 2));
      c.lineTo(...at(walls[i + 2], walls[i + 3]).slice(0, 2));
      c.stroke();
    }
    for (const i of [0, 4]) {
      const [x, y] = at(walls[i + 2], walls[i + 3]);
      c.beginPath();
      c.arc(x, y, 7, 0, 7);
      c.fillStyle = colors.s3;
      c.fill();
    }
    c.restore();
  }

  function drawCurve() {
    small.clear();
    const plot = new Plot(small, { x: [-PAST, 0], y: [0, 200], box: [40, 14, -12, -40] });
    plot.axes({ x: "Seconds ago", xs: ticks(-PAST, 0, 4), ys: [0, 50, 100, 150, 200], formatX: (v) => digits(Math.abs(v)) });
    const points = history.map(([t, flow]) => [t - clock, Math.min(flow, 200)]);
    if (points.length > 1) {
      plot.band(points.map(([t, flow]) => [t, 0, flow]), fade(colors.s1, 0.2));
      plot.line(points, colors.s1, 2);
    }
  }

  reset();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      // One picture of the simulation for each 1/60 s, also on a screen that is faster or slower.
      spare = Math.min(spare + dt, 2 * FRAME);
      const count = Math.round(spare / FRAME);
      spare -= count * FRAME;
      if (count) {
        watch.run(() => {
          for (let i = 0; i < count; i++) hopper.advance(FRAME);
        });
        clock += count * FRAME;
        if (clock - (history.at(-1)?.[0] ?? -1) > 0.1) history.push([clock, hopper.flow]);
        while (history[0][0] < clock - PAST) history.shift();
        numbers.set({
          state: hopper.blocked ? "Blocked" : "Flows",
          flow: hopper.blocked ? "0" : Math.round(hopper.flow),
          passed: hopper.passed,
          time: `${digits(watch.value, 2)} ms`,
        });
      }
      if (count || view.dirty || small.dirty) {
        draw();
        drawCurve();
      }
      view.dirty = small.dirty = false;
    },
  };
}
