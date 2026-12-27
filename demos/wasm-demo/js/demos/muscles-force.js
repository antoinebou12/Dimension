// How hard a muscle can pull: for each length, and for each speed. Above, the threads that do it.

import { View, colors, draggable, fade, mix } from "../view.js";
import { controls, h, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";
import { clamp } from "../math.js";

/** Strength of the muscle in newtons, and its largest speed in meters per second. */
const STRENGTH = 1000;
const FASTEST = 1.2;
/** Lengths in micrometers: the smallest unit of a muscle at its best length, and half of its threads. */
const UNIT = 2.7;
const THICK = 0.8;
const THIN = 1.27;
const [SHORT, LONG] = [0.5, 1.7];
const percent = (v) => `${Math.round(100 * v)} %`;
const share = (v) => `${v} %`;

export function mount(root, { muscleCurves }) {
  const threads = new View(stage(root, "Thick threads in the middle and thin ones from both sides. Where they overlap, small arms pull on the thin ones.", "small"), { flat: true });
  legend(root, [["s1", "Thin threads"], ["s2", "Thick threads"], ["bad", "Arms that pull"]]);
  const pair = h("div", { class: "pair" });
  const [one, two] = [h("div"), h("div")];
  pair.append(one, two);
  root.append(pair);
  one.append(h("h3", {}, "Length"));
  two.append(h("h3", {}, "Speed"));
  const first = new View(stage(one, "Force for each length of the muscle. Drag to change the length."), { flat: true });
  legend(one, [["s1", "Pull of an active muscle"], ["s2", "Only because it is stretched"], ["s3", "Both together"]]);
  const second = new View(stage(two, "Force and power for each speed of the muscle. Drag to change the speed."), { flat: true });
  legend(two, [["s1", "Force"], ["s2", "Power, compared to the largest"]]);
  const bar = controls(root);
  const length = bar.slider("Length", { min: 100 * SHORT, max: 100 * LONG, value: 100, format: (v) => `${v} % of the best one` }, () => go());
  const speed = bar.slider("Speed", { min: -100, max: 100, value: 0, format: (v) => (v > 0 ? `gets shorter, ${v} %` : v < 0 ? `gets longer, ${-v} %` : "holds still") }, () => go());
  const active = bar.slider("Activation", { min: 0, max: 100, value: 100, format: share }, () => go());
  const numbers = readouts(root, { length: "From its length", speed: "From its speed", force: "Pull of a muscle with 1000 N", power: "Power" });

  let plots = [];
  let phase = 0;
  const steps = (from, to, count, f) => Array.from({ length: count + 1 }, (_, i) => f(from + ((to - from) * i) / count));
  const best = Math.max(...steps(0, 1, 200, (v) => v * muscleCurves(1, v)[1]));

  const go = () => (first.dirty = second.dirty = threads.dirty = true);

  /** Both plots can be dragged everywhere. */
  const drag = (view, k, move) =>
    draggable(view, () => (plots[k] ? [plots[k].handle([0, 0], (x) => {
      move(x);
      go();
    }, 1e5)] : []));
  drag(first, 0, (x) => (length.value = Math.round(100 * clamp(x, SHORT, LONG))));
  drag(second, 1, (x) => (speed.value = Math.round(100 * clamp(x, -1, 1))));

  function draw() {
    const [l, v, a] = [length.value / 100, speed.value / 100, active.value / 100];
    const [byLength, bySpeed, rest] = muscleCurves(l, v);
    const pull = a * byLength * bySpeed;

    first.clear();
    const left = new Plot(first, { x: [0.4, 1.8], y: [0, 1.8], box: [44, 24, -22, -38] });
    plots[0] = left;
    left.axes({ x: "Length, compared to the best one", formatX: percent, formatY: percent });
    left.clip(() => {
      const curve = (f) => steps(0.4, 1.8, 140, (x) => [x, f(muscleCurves(x, v))]);
      left.line(curve(([x, y, z]) => a * x * y + z), colors.s3, 2, [6, 5]);
      left.line(curve(([, , z]) => z), colors.s2, 2.5);
      left.line(curve(([x, y]) => a * x * y), colors.s1, 2.5);
      left.line([[l, 0], [l, 2]], colors.muted, 1, [4, 4]);
    });
    left.dot([l, rest], 5, colors.s2);
    left.dot([l, pull], 6, colors.s1);

    second.clear();
    const right = new Plot(second, { x: [-1, 1], y: [0, 1.8], box: [44, 24, -22, -38] });
    plots[1] = right;
    right.axes({ x: "Speed, compared to the largest one", xs: [-1, -0.5, 0, 0.5, 1], formatX: percent, formatY: percent });
    right.line([[0, 0], [0, 1.8]], colors.line, 1);
    const wide = second.width > 340;
    right.label(right.px(-0.5), right.top + 14, wide ? "Something pulls it longer" : "Gets longer", { align: "center", light: true, color: colors.muted });
    right.label(right.px(0.5), right.top + 14, wide ? "It gets shorter" : "Gets shorter", { align: "center", light: true, color: colors.muted });
    const height = a * byLength;
    right.line(steps(0, 1, 100, (x) => [x, (height * x * muscleCurves(1, x)[1]) / best]), colors.s2, 2.5);
    right.line(steps(-1, 1, 200, (x) => [x, height * muscleCurves(1, x)[1]]), colors.s1, 2.5);
    right.line([[v, 0], [v, 1.8]], colors.muted, 1, [4, 4]);
    if (v >= 0) right.dot([v, (height * v * bySpeed) / best], 5, colors.s2);
    right.dot([v, pull], 6, colors.s1);

    const power = STRENGTH * pull * v * FASTEST;
    numbers.set({
      length: percent(byLength), speed: percent(bySpeed), force: `${Math.round(STRENGTH * (pull + rest))} N`,
      power: `${Math.round(power)} W`.replace("-", "−"),
    });
  }

  /** The smallest unit of a muscle, with its threads. */
  function drawThreads() {
    const c = threads.context;
    threads.clear();
    const half = (UNIT * length.value) / 200;
    const size = threads.width / 5.4;
    const [middle, rows] = [threads.width / 2, 4];
    const gap = threads.height / (rows + 1.6);
    const x = (v) => middle + v * size;
    const line = (x0, y0, x1, y1, color, width) => {
      c.beginPath();
      c.moveTo(x0, y0);
      c.lineTo(x1, y1);
      c.strokeStyle = color;
      c.lineWidth = width;
      c.lineCap = "round";
      c.stroke();
    };
    const top = 0.8 * gap;
    for (const side of [-1, 1]) {
      const wall = x(side * half);
      line(wall, top - 0.45 * gap, wall, top + rows * gap + 0.25 * gap, colors.muted, 5);
      for (let row = 0; row <= rows; row++) {
        const y = top + row * gap - 0.1 * gap;
        line(wall, y, x(side * (half - THIN)), y, fade(colors.s1, 0.85), 3);
      }
    }
    const thick = Math.min(THICK, half - 0.02);
    for (let row = 0; row < rows; row++) {
      const y = top + (row + 0.5) * gap - 0.1 * gap;
      line(x(-thick), y, x(thick), y, colors.s2, 8);
      for (let i = 0; i < 26; i++) {
        for (const side of [-1, 1]) {
          const at = 0.1 + (0.7 * (i + 0.5)) / 26;
          if (at > thick) continue;
          // An arm can only pull where a thin thread of its own side is, and no other one.
          const reaches = at > half - THIN && at > THIN - half;
          const works = reaches && ((i * 7 + row * 5 + (side > 0 ? 3 : 0)) % 26) / 26 < active.value / 100;
          const up = (i + row) % 2 ? 1 : -1;
          const swing = works ? 0.03 * Math.sin(phase + 1.7 * i + row) : 0.03;
          line(x(side * at), y + 4 * up, x(side * (at + swing)), y + up * (works ? 0.42 : 0.24) * gap, works ? colors.bad : mix(colors.s2, colors.stage, 0.35), works ? 2.5 : 2);
        }
      }
    }
  }

  return {
    redraw: go,
    frame(dt) {
      if (active.value) {
        phase += dt * (3 + 0.1 * Math.max(0, speed.value));
        threads.dirty = true;
      }
      if (first.dirty || second.dirty) draw();
      if (threads.dirty) drawThreads();
      first.dirty = second.dirty = threads.dirty = false;
    },
  };
}
