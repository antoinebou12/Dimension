// One column of pixels, seen from the side: what a jump and a slope do to the distance.

import { View, colors, draggable, fade, mix } from "../view.js";
import { letters } from "../flat.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";

const COUNT = 40;
const SLOPES = new Float32Array([0.2, -0.7]);
const WALL = 6.4;
const DEEP = 0.9;

export function mount(root, { EdgeFilter }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div"), h("div")];
  pair.append(left, right);
  left.append(h("h3", {}, "The eye, a box and a wall"));
  const side = new View(stage(left, "An eye that looks at a box on a floor, from the side. Drag the eye or the box."), { flat: true, target: [3.2, 1.05, 0], fit: [3.6, 1.45] });
  right.append(h("h3", {}, "What the pixels know, from top to bottom"));
  const table = new View(stage(right, "For each pixel: one divided by the distance, and how much it changes"), { flat: true });
  legend(root, [["s1", "1 / distance"], ["s2", "Change, and a line where it is above the limit"]]);
  const say = caption(root);
  const bar = controls(root);
  const bends = bar.toggle("Forgive flat surfaces", false, () => compute());
  const limit = bar.slider("Smallest change", { min: 0.01, max: 0.4, step: 0.01, value: 0.06, format: (v) => `${Math.round(100 * v)}%` }, () => compute());
  const reach = bar.slider("Pixels to the neighbor", { min: 1, max: 4, value: 1 }, () => compute());
  const eye = bar.slider("Height of the eye", { min: 0.4, max: 2.2, step: 0.05, value: 1.1, format: (v) => `${v.toFixed(2)} m` }, () => compute());
  const out = readouts(root, { lines: "Pixels with a line", floor: "Of them on the open floor" });

  let box = [2.6, 0.75];
  let pixels = [];
  let dirty = true;

  function compute() {
    const filter = new EdgeFilter("sobel", reach.value, new Float32Array([1, limit.value, 1]), bends.checked);
    const [front, height] = box;
    const flat = filter.column(eye.value, new Float32Array([front, front + DEEP, height]), WALL, SLOPES, COUNT);
    filter.free();
    pixels = Array.from({ length: COUNT }, (_, i) => {
      const [x, y, near, change, line] = flat.subarray(6 * i, 6 * i + 6);
      return { x, y, near, change, line };
    });
    // The open floor: all neighbors that the filter reads are on the floor as well, on the same side of the box.
    const part = ({ x, y }) => (y > 0.001 ? 0 : x < front ? 1 : 2);
    const open = pixels.filter((p, i) => {
      const near = [-1, 0, 1].map((k) => pixels[Math.max(0, Math.min(COUNT - 1, i + k * reach.value))]);
      return part(p) && near.every((q) => part(q) === part(p));
    });
    const inked = (list) => list.filter(({ line }) => line > 0.5).length;
    const wrong = inked(open);
    out.set({ lines: `${inked(pixels)} of ${COUNT}`, floor: wrong });
    say(bends.checked
      ? "On a flat surface, 1 / distance grows by the same amount with every pixel. So the filter compares the step to the pixel above with the step to the pixel below. If both are equal, there is no line."
      : wrong
        ? `The pixels on the floor see very different distances, so ${wrong} of them get a line, although nothing ends there. Put the eye lower to make it worse. Then forgive flat surfaces.`
        : "With this limit, the floor stays clean. But a low step on the floor would now be missed as well.");
    dirty = true;
  }

  function drawSide() {
    side.clear();
    const { context: c } = side;
    const on = (x, y) => side.project([x, y, 0]).slice(0, 2);
    const block = (x0, y0, x1, y1, color) => {
      const [[a, b], [d, e]] = [on(x0, y1), on(x1, y0)];
      c.fillStyle = color;
      c.fillRect(a, b, d - a, e - b);
    };
    block(-0.6, -0.12, WALL + 0.2, 0, mix(colors.shape, colors.stage, 0.3));
    block(WALL, 0, WALL + 0.2, 2.5, mix(colors.shape, colors.stage, 0.3));
    block(box[0], 0, box[0] + DEEP, box[1], mix(colors.s3, colors.stage, 0.45));
    for (const { x, y, line } of pixels) {
      c.strokeStyle = line > 0.5 ? colors.s2 : fade(colors.muted, 0.35);
      c.lineWidth = line > 0.5 ? 1.8 : 1;
      c.beginPath();
      c.moveTo(...on(0, eye.value));
      c.lineTo(...on(x, y));
      c.stroke();
    }
    for (const { x, y, line } of pixels) if (line > 0.5) side.dot([x, y, 0], 3.5, colors.s2, { ring: false });
    side.dot([0, eye.value, 0], 9, colors.ink);
    side.dot([box[0], box[1], 0], 6, colors.s3);
    side.flush();
  }

  function drawTable() {
    table.clear();
    const { context: c, width, height } = table;
    const [top, tall] = [24, (height - 30) / COUNT];
    const gap = 12;
    const wide = (width - 4 * gap - 18) / 2;
    const [first, second] = [2 * gap + 18, 3 * gap + 18 + wide];
    const largest = Math.max(...pixels.map((p) => p.near));
    const most = Math.max(2.2 * limit.value, 0.35);
    letters(c, "1 / distance", first, 12, { align: "left", size: 12, color: colors["ink-2"] });
    letters(c, "change", second, 12, { align: "left", size: 12, color: colors["ink-2"] });
    pixels.forEach(({ near, change, line }, i) => {
      const y = top + i * tall;
      c.fillStyle = line > 0.5 ? colors.s2 : mix(colors.shape, colors.stage, 0.55);
      c.fillRect(gap, y, 18, tall - 1);
      c.fillStyle = colors.s1;
      c.fillRect(first, y, (wide * near) / largest, tall - 1);
      c.fillStyle = line > 0.5 ? colors.s2 : fade(colors.s2, 0.4);
      c.fillRect(second, y, wide * Math.min(1, change / most), tall - 1);
    });
    const x = second + (wide * limit.value) / most;
    c.setLineDash([5, 4]);
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.5;
    c.beginPath();
    c.moveTo(x, top - 4);
    c.lineTo(x, top + COUNT * tall);
    c.stroke();
    c.setLineDash([]);
    table.flush();
  }

  const clamp = (v, low, high) => Math.max(low, Math.min(high, v));
  draggable(side, () => [
    { at: [0, eye.value, 0], reach: 34, move: ([, y]) => ((eye.value = clamp(y, 0.4, 2.2)), compute()) },
    { at: [box[0], box[1], 0], reach: 34, move: ([x, y]) => ((box = [clamp(x, 1.4, WALL - DEEP - 0.1), clamp(y, 0.1, 1.6)]), compute()) },
  ]);

  compute();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (!dirty && !side.dirty && !table.dirty) return;
      dirty = side.dirty = table.dirty = false;
      drawSide();
      drawTable();
    },
  };
}
