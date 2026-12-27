// A picture gets blurred by groups of small workers. Each group copies first and then works.

import { View, colors, fade } from "../view.js";
import { Pixels } from "../pixels.js";
import { caption, controls, digits, legend, player, readouts, stage } from "../ui.js";

/** All sizes of groups fit into the picture without a rest. */
const [WIDTH, HEIGHT] = [80, 48];
/** Groups that run at the same time. A real card has room for hundreds. */
const AT_ONCE = 6;

export function mount(root, { ComputeBlur }) {
  const canvas = stage(root, "A picture that groups of workers blur, a few groups at a time", "tall");
  const steps = player(root, { label: "Step", interval: 0.45, onChange: () => (dirty = true) });
  const say = caption(root);
  legend(root, [["s2", "Cells that the running groups copy"], ["s1", "Cells that they write"]]);
  const numbers = readouts(root, { alone: "Reads if everybody works alone", groups: "Reads with groups", times: "Times fewer", each: "Reads for each cell" });
  const bar = controls(root);
  const group = bar.select("Workers in a group", [["2", "2 × 2"], ["4", "4 × 4"], ["8", "8 × 8"], ["16", "16 × 16"]], "8", () => solve());
  const radius = bar.slider("How far the blur reaches", { min: 0, max: 6, value: 2, format: (v) => `${v} cells` }, () => solve());
  const view = new View(canvas, { flat: true });
  const pixels = new Pixels(WIDTH, HEIGHT);
  const sharp = new ComputeBlur(WIDTH, HEIGHT, 1, 0);
  const input = sharp.cells();
  let blur = null;
  let output = input;
  /** Groups in the order in which the card happens to run them. */
  let order = [];
  let dirty = true;

  function solve() {
    blur?.free();
    blur = new ComputeBlur(WIDTH, HEIGHT, Number(group.value), radius.value);
    output = blur.cells();
    const [columns, rows] = blur.groups;
    order = Array.from({ length: columns * rows }, (_, i) => i);
    // Mixed, but always in the same way.
    order.sort((a, b) => ((a * 7919) % 104729) % 97 - ((b * 7919) % 104729) % 97 || a - b);
    steps.setMax(2 * Math.ceil(order.length / AT_ONCE));
    numbers.set({
      alone: blur.alone.toLocaleString("en-US"),
      groups: blur.inGroups.toLocaleString("en-US"),
      times: `${digits(blur.alone / blur.inGroups, 3)} ×`,
      each: `${digits(blur.alone / (WIDTH * HEIGHT), 3)} or ${digits(blur.inGroups / (WIDTH * HEIGHT), 3)}`,
    });
    dirty = true;
  }

  function draw() {
    const size = Number(group.value);
    const [columns] = blur.groups;
    const { step } = steps;
    // An odd step copies, and the even step after it writes.
    const batch = Math.ceil(step / 2) - 1;
    const copies = step % 2 === 1;
    const finished = new Set(order.slice(0, AT_ONCE * (copies ? batch : batch + 1)));
    const running = step && step < 2 * Math.ceil(order.length / AT_ONCE) + 1 ? order.slice(AT_ONCE * batch, AT_ONCE * (batch + 1)) : [];
    pixels.gray(input.map((v, i) => {
      const g = Math.floor(Math.floor(i / WIDTH) / size) * columns + Math.floor((i % WIDTH) / size);
      return finished.has(g) ? output[i] : v;
    }));
    view.clear();
    const { x, y, scale } = pixels.fit(view, { margin: 6 });
    const c = view.context;
    c.beginPath();
    for (let i = 0; i <= WIDTH; i += size) {
      c.moveTo(x + i * scale, y);
      c.lineTo(x + i * scale, y + HEIGHT * scale);
    }
    for (let j = 0; j <= HEIGHT; j += size) {
      c.moveTo(x, y + j * scale);
      c.lineTo(x + WIDTH * scale, y + j * scale);
    }
    c.strokeStyle = "rgba(255, 255, 255, 0.35)";
    c.lineWidth = 1;
    c.stroke();
    if (step < 2 * Math.ceil(order.length / AT_ONCE)) {
      for (const g of running) {
        const [left, top] = [(g % columns) * size, Math.floor(g / columns) * size];
        const box = (extra, color) => {
          const [a, b] = [Math.max(0, left - extra), Math.max(0, top - extra)];
          const [right, bottom] = [Math.min(WIDTH, left + size + extra), Math.min(HEIGHT, top + size + extra)];
          c.fillStyle = fade(color, 0.32);
          c.strokeStyle = color;
          c.lineWidth = 2;
          c.fillRect(x + a * scale, y + b * scale, (right - a) * scale, (bottom - b) * scale);
          c.strokeRect(x + a * scale, y + b * scale, (right - a) * scale, (bottom - b) * scale);
        };
        box(copies ? radius.value : 0, copies ? colors.s2 : colors.s1);
      }
    }
    const last = step >= 2 * Math.ceil(order.length / AT_ONCE);
    const side = size + 2 * radius.value;
    say(!step ? "The picture before the work. Each square of the grid is the job of one group."
      : last ? "All groups are done. Every cell now has the mean of its neighbors."
        : copies ? `${AT_ONCE} groups run at the same time. Each one copies its ${size} × ${size} cells and a border into its own fast memory, ${side} × ${side} = ${side * side} cells.`
          : "Everybody in the group waited until the copy was ready. Now each worker takes the mean of its neighbors, without another look into the slow memory.");
  }

  solve();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
