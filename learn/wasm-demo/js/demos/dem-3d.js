// A tube full of grains is lifted, and a heap stays behind. Its angle depends on friction and corners.

import { View, colors, fade, mix, sequential } from "../view.js";
import { Stopwatch, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";
import { drawBalls, outline, ring, runner } from "../grains-3d.js";

const COUNT = 700;
/** Seconds that pass for the grains in one real second. */
const SPEED = 0.5;
/** Pictures until the grains have settled in the tube. */
const SETTLE = 95;
/** Layers with different colors, to see where the grains go. */
const LAYERS = 5;
/** A grain has the darkest color when it carries this many times its weight. */
const HEAVY = 14;
const degrees = (angle) => `${digits((angle * 180) / Math.PI, 2)}°`;

export function mount(root, { DemPile }) {
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "Grains in a tube on a round tray. When the tube goes up, they form a heap. Drag to look from another side.", "tall");
  const names = h("div");
  left.append(names);

  const bar = controls(right);
  const friction = bar.slider("Friction μ", { min: 0, max: 1, step: 0.05, value: 0.5 }, () => reset());
  const corners = bar.slider("Corners", { min: 0, max: 0.5, step: 0.05, value: 0, format: (v) => (v === 0 ? "none, round balls" : v) }, () => reset());
  const load = bar.toggle("Show the load", false, () => name());
  const inside = bar.toggle("Look inside", false, () => (view.dirty = true));
  const buttons = controls(right);
  buttons.button("Start again", () => reset());
  const numbers = readouts(right, { state: "Grains", angle: "Angle of the heap", time: "Computing time for a picture" });
  right.append(h("h3", {}, "The surface from the side"));
  const curve = stage(right, "Points on the surface of the heap and a straight line through them", "low");

  const view = new View(canvas, { target: [0, 0.075, 0], fit: [0.165, 0.12], yaw: 0.5, pitch: 0.32 });
  const small = new View(curve, { flat: true });
  const watch = new Stopwatch();
  const run = runner((time) => pile.advance(time), watch, SPEED);
  let pile = null;
  let seed = 1;
  let pictures = 0;
  /** Angles of the last pictures, to see when nothing moves any more. */
  let angles = [];
  /** Heaps that are done: friction, corners, angle and height. */
  const done = [];
  let rested = false;

  function reset() {
    pile?.free();
    pile = new DemPile(COUNT, friction.value, corners.value, seed++);
    pictures = 0;
    angles = [];
    rested = false;
    view.dirty = true;
  }

  function name() {
    names.replaceChildren();
    legend(names, load.checked ? [["seq-0", "Carries little"], ["seq-1", "Carries a lot"]] : [["s1", "Odd layers in the tube"], ["shape", "Even layers"]]);
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const walls = pile.walls();
    const [tray, , , rim] = [walls[2], 0, 0, walls[7]];
    const [tube, low, , high] = walls.slice(8);
    const plate = mix(colors.stage, colors.muted, 0.16);
    ring(view, tray, -0.004, colors.muted, { fill: mix(plate, colors.ink, 0.12) });
    ring(view, tray, 0, colors.muted, { fill: plate });
    ring(view, tray, rim, colors.muted, { part: "back" });
    const glass = fade(colors.ink, 0.55);
    // The tube ends above the picture.
    const top = Math.min(high, 0.26);
    ring(view, tube, low, glass, { part: "back", width: 2 });
    const balls = pile.balls();
    const loads = load.checked ? pile.loads() : null;
    const stripes = [mix(colors.shape, colors.s1, 0.75), colors.shape];
    const cut = inside.checked;
    drawBalls(view, balls, (i, depth) => {
      if (cut && depth > 0.012) return null;
      return loads ? sequential(Math.round(12 * Math.min(1, loads[i] / HEAVY)) / 12) : stripes[Math.floor((LAYERS * i) / COUNT) % 2];
    });
    outline(view, [[tube, low], [tube, top]], glass);
    ring(view, tube, low, glass, { part: "front", width: 2 });
    ring(view, tray, rim, colors.muted, { part: "front" });
  }

  function drawCurve() {
    small.clear();
    const wide = 0.145;
    const box = [44, 14, -12, -40];
    // Both directions have the same scale, so the angle in the picture is the real one.
    const tall = (wide * (small.height + box[3] - box[1])) / (small.width + box[2] - box[0]);
    const plot = new Plot(small, { x: [0, wide], y: [0, tall], box });
    const cm = (v) => digits(100 * v);
    plot.axes({ x: "Distance from the middle in cm", xs: [0, 0.05, 0.1], ys: [0, 0.05, 0.1].filter((v) => v < tall), formatX: cm, formatY: cm });
    plot.clip(() => {
      for (const { angle, height } of done.slice(0, -1).slice(-3)) {
        plot.line([[0, height], [wide, height - wide * Math.tan(angle)]], colors.line, 2);
      }
    });
    if (pictures <= SETTLE) return;
    const points = pile.surface();
    for (let i = 0; i < points.length; i += 2) plot.dot([points[i], points[i + 1]], 2.5, fade(colors.s1, 0.7), { ring: false });
    const [angle, height] = pile.slope();
    if (pile.height < 0.1 || angle === 0) return;
    plot.clip(() => plot.line([[0, height], [wide, height - wide * Math.tan(angle)]], colors.s2, 2.5));
    plot.label(plot.right - 6, plot.top + 14, degrees(angle), { align: "right", color: colors.s2 });
  }

  reset();
  name();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      const count = run(dt);
      if (count) {
        pictures += count;
        if (pictures > SETTLE && pictures - count <= SETTLE) pile.lift();
        const [angle, height] = pile.slope();
        const lifted = pile.height > 0.1;
        angles.push(angle);
        if (angles.length > 45) angles.shift();
        const still = lifted && pile.height > 0.3 && Math.max(...angles) - Math.min(...angles) < 0.004;
        if (still && !rested) {
          rested = true;
          done.push({ angle, height });
        }
        numbers.set({
          state: rested ? "At rest" : pictures > SETTLE ? "Flow out" : "Fall into the tube",
          angle: lifted ? degrees(angle) : "–",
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
