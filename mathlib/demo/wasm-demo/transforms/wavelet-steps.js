// The Haar transform by hand: averages and differences of pairs, level by level, and back again.

import { View, colors, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { caption, choice, controls, legend, player, stage } from "../../demos/js/ui.js";
import { drawInto, heading, largest, num } from "./signals.js";

const N = 8;
const LEVELS = 3;
const START = {
  mixed: ["Mixed", [6, 4, 5, 5, 1, 3, 8, 8]],
  step: ["One step", [2, 2, 2, 7, 7, 7, 7, 7]],
  slope: ["Slope", [1, 2, 3, 4, 5, 6, 7, 8]],
  spike: ["One spike", [1, 1, 1, 1, 1, 9, 1, 1]],
};
const TOP = 10;

export function mount(root, { haarSteps }) {
  const way = choice(root, "Direction", [["apart", "Take apart"], ["together", "Put together again"]], "apart", () => {
    steps.restart();
    compute();
  });
  const canvas = stage(root, "Rows of blocks. The top row has the samples. Below, each row has the averages of two neighbors on the left and their differences on the right.", "high");
  canvas.id = "canvas-wavelet-steps";
  legend(root, [["s1", "Samples and averages"], ["s2", "Differences, these are kept"], ["s3", "Computed in this step"]]);
  const steps = player(root, { label: "Pair", interval: 1.6, onChange: () => (dirty = true) });
  const say = caption(root);
  const row = controls(root);
  const which = row.select("Samples", [...Object.entries(START).map(([id, [name]]) => [id, name]), ["own", "Your own"]], "mixed", (id) => {
    if (id === "own") return;
    signal = Float64Array.from(START[id][1]);
    steps.restart();
    compute();
  });

  const view = new View(canvas, { flat: true });
  let signal = Float64Array.from(START.mixed[1]);
  let pairs = [];
  let dirty = true;
  let plot = null;

  function compute() {
    const flat = haarSteps(signal, LEVELS);
    pairs = Array.from({ length: flat.length / 6 }, (_, i) => {
      const [level, index, left, right, average, difference] = flat.subarray(6 * i, 6 * i + 6);
      return { level, index, left, right, average, difference };
    });
    steps.setMax(pairs.length);
    dirty = true;
  }

  const apart = () => way.value === "apart";
  /** The pair of the current step. */
  const active = () => (steps.step ? pairs[apart() ? steps.step - 1 : pairs.length - steps.step] : null);
  /** Whether the pair with this number was already taken apart, or put together again. */
  const done = (i) => (apart() ? i < steps.step : i >= pairs.length - steps.step);

  function sentence(now) {
    if (!now) {
      return apart()
        ? "Eight samples. The algorithm looks at two neighbors at a time. Drag a block to change it."
        : "Only the last average and the seven differences are stored. That is enough to get every sample back.";
    }
    const [l, r, a, d] = [now.left, now.right, now.average, now.difference].map((v) => num(v, 3));
    const zero = Math.abs(now.difference) < 1e-9;
    if (apart()) {
      const start = `Level ${now.level}: ${l} and ${r} have the average ${a}. The difference from it to the first one is ${d}. `;
      if (steps.step === pairs.length) return `${start}One average and seven differences are left: still eight numbers.`;
      return start + (zero ? "Both are equal, so there is nothing to remember. Zeros need almost no space." : "The average goes on to the next level, the difference is kept.");
    }
    const end = steps.step === pairs.length ? " All samples are back, without any error." : "";
    const [plus, minus] = now.difference < 0 ? ["−", "+"] : ["+", "−"];
    const size = num(Math.abs(now.difference), 3);
    return `Level ${now.level}: average plus difference is ${a} ${plus} ${size} = ${l}, and average minus difference is ${a} ${minus} ${size} = ${r}.${end}`;
  }

  function draw() {
    view.clear();
    const { context: c, width, height } = view;
    const wide = width > 560;
    const now = active();
    const gap = wide ? 40 : 14;
    const half = (width - gap - 20) / 2;
    const [y0, tall] = [26, (height - 30) / (LEVELS + 1)];
    const room = tall - 44;
    const most = Math.max(TOP, 1.05 * largest(signal));
    const spread = Math.max(1, ...pairs.map((q) => Math.abs(q.difference)));
    const block = (x, y, w, h, color, text, strong) => {
      c.fillStyle = color;
      c.fillRect(x + 1.5, Math.min(y, y + h), w - 3, Math.max(1, Math.abs(h)));
      if (w > 17) plot.label(x + w / 2, h < 0 ? y + 14 : y - 5, text, { align: "center", light: !strong, color: strong ? colors.s3 : colors.ink });
    };

    for (let level = 0; level <= LEVELS; level++) {
      const base = y0 + tall * (level + 1) - 8;
      const count = N >> level;
      const w = half / count;
      const p = new Plot(view, { x: [-0.5, count - 0.5], y: [0, most], box: [10, base - room, 10 + half, base] });
      if (level === 0) plot = p;
      p.stroke([[p.left, base], [p.right, base]], colors.muted, 1);
      for (let i = 0; i < count; i++) {
        // The pair that makes this value, and the pair that uses it.
        const maker = pairs.findIndex((q) => q.level === level && q.index === i);
        const user = pairs.findIndex((q) => q.level === level + 1 && q.index === i >> 1);
        const known = apart() ? level === 0 || done(maker) : level === LEVELS || done(user);
        if (!known) {
          c.strokeStyle = colors.line;
          c.lineWidth = 1;
          c.setLineDash([3, 4]);
          c.strokeRect(10 + i * w + 2, base - room * 0.35, w - 4, room * 0.35);
          c.setLineDash([]);
          continue;
        }
        const value = level === 0 ? signal[i] : pairs[maker].average;
        const fresh = Boolean(now) && pairs[apart() ? maker : user] === now;
        const source = Boolean(now) && pairs[apart() ? user : maker] === now;
        const y = p.py(value);
        block(10 + i * w, y, w, base - y, fresh ? colors.s3 : source ? colors.s1 : fade(colors.s1, 0.5), num(value, 3), fresh);
      }
      heading(p, p.left, base - room - 18, level === 0 ? "The samples" : `Averages of ${2 ** level}`);
      if (level === 0) continue;

      const x0 = 10 + half + gap;
      const zero = base - room / 2;
      const scale = (room / 2 - 6) / spread;
      p.stroke([[x0, zero], [x0 + half, zero]], colors.muted, 1);
      pairs.forEach((q, i) => {
        if (q.level !== level || (apart() && !done(i))) return;
        const h = scale * q.difference;
        const fresh = q === now && apart();
        block(x0 + q.index * w, zero - h, w, h, fresh ? colors.s3 : fade(colors.s2, q === now ? 1 : 0.75), num(q.difference, 3), fresh);
      });
      heading(p, x0, base - room - 18, wide ? `Differences on level ${level}` : `Differences ${level}`);
    }
    if (now) links(now, { half, gap, y0, tall });
    if (wide) {
      const x = 10 + half + gap;
      ["What the transform keeps:", "all differences, and the last average."].forEach((text, i) =>
        plot.label(x, y0 + 0.36 * tall + 20 * i, text, { color: i ? colors.muted : colors.ink, light: i > 0 }));
    }
    say(sentence(now));
  }

  /** Thin lines from a pair to the average and the difference that it makes. */
  function links(now, { half, gap, y0, tall }) {
    const y = y0 + tall * now.level - 3;
    const above = half / (N >> (now.level - 1));
    const [from, to] = [10 + 2 * now.index * above + 3, 10 + (2 * now.index + 2) * above - 3];
    const right = 10 + half + gap + (now.index + 0.5) * 2 * above;
    plot.stroke([[from, y], [to, y]], colors.s3, 3);
    plot.stroke([[(from + to) / 2, y], [(from + to) / 2, y + 7]], colors.s3, 2);
    plot.stroke([[to, y], [right, y], [right, y + 7]], fade(colors.s3, 0.6), 1.5, [4, 4]);
  }

  drawInto(view, () => plot, N, (i, v) => {
    if (which.value !== "own") which.value = "own";
    signal[i] = Math.round(Math.max(0, v));
    compute();
  });
  compute();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
