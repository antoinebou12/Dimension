// The steps of the fast Fourier transform, one butterfly after the other.

import { View, colors, fade } from "../../demos/js/view.js";
import { label } from "../../demos/js/plot.js";
import { barChart } from "../../demos/js/chart.js";
import { caption, controls, h, legend, player, readouts, stage } from "../../demos/js/ui.js";
import { arrow, circle, names, num, samples } from "./signals.js";

/** Numbers of one butterfly in the list of `fftTrace`. */
const FIELDS = 13;
const degrees = (re, im) => Math.round((Math.atan2(im, re) * 180) / Math.PI) || 0;

/** A complex number for people: "0.7 − 1.2 i". */
function complex([re, im]) {
  if (Math.abs(im) < 1e-9) return num(re, 2);
  if (Math.abs(re) < 1e-9) return `${num(im, 2)} i`;
  return `${num(re, 2)} ${im < 0 ? "−" : "+"} ${num(Math.abs(im), 2)} i`;
}

export function mount(root, { fftTrace }) {
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const view = new View(stage(left, "The samples on the left, the spectrum on the right, and between them the columns of the algorithm. Lines show which two values make two new ones.", "tall"), { flat: true });
  legend(left, [["s1", "First value a"], ["s2", "Second value b, it turns first"], ["s3", "The two results"]]);
  const steps = player(left, { label: "Step", interval: 1.1, onChange: () => (dirty = true) });
  const say = caption(side);
  const numbers = readouts(side, { a: "a", b: "b", turn: "Turn of b", sum: "a + turned b", difference: "a − turned b" });
  const work = barChart(side, { title: "Turns to compute" });
  const row = controls(side);
  const which = row.select("Signal", names("slope", "waves", "square", "click"), "slope", () => load());
  const size = row.select("Samples", [["8", "8"], ["16", "16"]], "8", () => load());

  let n = 8;
  let order;
  let moves;
  /** `columns[c][place]` is the value after column `c`: samples, sorted samples, then each stage. */
  let columns;
  let dirty = true;

  function load() {
    n = Number(size.value);
    // The click must hit one of the few samples.
    const signal = which.value === "click" ? Float64Array.from({ length: n }, (_, i) => Number(i === 1)) : samples(which.value, n);
    const flat = fftTrace(signal);
    order = Array.from(flat.subarray(0, n));
    moves = Array.from({ length: (flat.length - n) / FIELDS }, (_, i) => {
      const m = flat.subarray(n + FIELDS * i, n + FIELDS * (i + 1));
      const pair = (k) => [m[k], m[k + 1]];
      return { stage: Math.log2(m[0]), upper: m[1], lower: m[2], turn: pair(3), a: pair(5), b: pair(7), sum: pair(9), difference: pair(11) };
    });
    columns = [Array.from(signal, (v) => [v, 0]), order.map((i) => [signal[i], 0])];
    for (const m of moves) {
      columns[m.stage + 1] ??= [];
      columns[m.stage + 1][m.upper] = m.sum;
      columns[m.stage + 1][m.lower] = m.difference;
    }
    steps.setMax(moves.length + 1);
    dirty = true;
  }

  function sentence(step) {
    const all = Math.log2(n);
    if (step === 0) return `These are the ${n} samples, as arrows without a turn. Up means positive and down means negative.`;
    if (step === 1) return "Sort them: first those with an even number, then the odd ones, and again the same in each half. Now each value is already the transform of a signal with one sample.";
    const m = moves[step - 2];
    const block = 2 ** m.stage;
    const turned = degrees(...m.turn);
    const start = `Stage ${m.stage} of ${all}: two transforms of ${block / 2} ${block === 2 ? "sample" : "samples"} become one of ${block}. `;
    if (step === moves.length + 1) return `${start}This was the last butterfly. The right column is the spectrum of the signal.`;
    return start + (turned ? `Turn b by ${num(turned)}°, then add it for one result and subtract it for the other.` : "Here b does not turn. Add it for one result and subtract it for the other.");
  }

  function draw() {
    view.clear();
    const { context: c, width, height } = view;
    const wide = width > 460;
    const [x0, x1] = [wide ? 58 : 34, width - (wide ? 58 : 34)];
    const [y0, y1] = [44, height - 16];
    const gap = (y1 - y0) / n;
    const radius = Math.min(0.37 * gap, 0.2 * ((x1 - x0) / (columns.length - 1)), 20);
    const at = (column, place) => [x0 + ((x1 - x0) * column) / (columns.length - 1), y0 + gap * (place + 0.5)];
    const step = steps.step;
    const now = step >= 2 ? moves[step - 2] : null;
    const line = (from, to, color, thick) => {
      const [a, b] = [at(...from), at(...to)];
      c.beginPath();
      c.moveTo(a[0] + radius, a[1]);
      c.lineTo(b[0] - radius, b[1]);
      c.strokeStyle = color;
      c.lineWidth = thick;
      c.stroke();
    };
    const cross = (m, a, b, thick) => {
      for (const place of [m.upper, m.lower]) {
        line([m.stage, m.lower], [m.stage + 1, place], b, thick);
        line([m.stage, m.upper], [m.stage + 1, place], a, thick);
      }
    };

    order.forEach((from, place) => line([0, from], [1, place], step === 1 ? colors.ink : step > 1 ? fade(colors.muted, 0.5) : colors.line, step === 1 ? 2 : 1));
    moves.forEach((m, i) => cross(m, i < step - 2 ? fade(colors.muted, 0.6) : colors.line, i < step - 2 ? fade(colors.muted, 0.6) : colors.line, 1));
    if (now) cross(now, colors.s1, colors.s2, 3);

    const doneIn = (column, place) => {
      if (column === 0) return true;
      if (column === 1) return step >= 1;
      const i = moves.findIndex((m) => m.stage + 1 === column && (m.upper === place || m.lower === place));
      return i <= step - 2;
    };
    columns.forEach((column, k) => {
      const most = Math.max(1e-9, ...column.map((v) => Math.hypot(...v)));
      column.forEach((value, place) => {
        const [x, y] = at(k, place);
        const input = now && k === now.stage && (place === now.upper || place === now.lower);
        const output = now && k === now.stage + 1 && (place === now.upper || place === now.lower);
        const color = output ? colors.s3 : input ? (place === now.upper ? colors.s1 : colors.s2) : colors.ink;
        const ready = doneIn(k, place);
        circle(c, x, y, radius, { fill: colors.stage, stroke: input || output ? color : fade(colors.muted, ready ? 0.7 : 0.35), width: input || output ? 3 : 1 });
        if (!ready) return;
        // Up is a positive number, so the whole circle is turned by a quarter.
        const part = (radius - 2) / most;
        if (Math.hypot(...value) < 1e-6 * most) circle(c, x, y, 2, { fill: color });
        else arrow(c, [x, y], [x - part * value[1], y - part * value[0]], color, radius > 12 ? 2.5 : 1.8);
      });
    });

    const small = { light: true, color: colors.muted };
    for (let i = 0; i < n; i++) {
      const y = at(0, i)[1] + 4;
      label(c, x0 - radius - 6, y, String(i), { ...small, align: "right" });
      label(c, x1 + radius + 6, y, String(i), small);
    }
    const titles = columns.map((_, k) => (k === 0 ? (wide ? "Samples" : "Input") : k === 1 ? "Sorted" : k === columns.length - 1 ? "Spectrum" : wide ? `Stage ${k - 1}` : String(k - 1)));
    titles.forEach((text, k) => {
      const active = now ? k === now.stage + 1 : k === step;
      label(c, at(k, 0)[0], 22, text, { align: k === 0 && !wide ? "left" : k === columns.length - 1 && !wide ? "right" : "center", color: active ? colors.ink : colors.muted, size: wide ? 13 : 11 });
    });
    if (now && degrees(...now.turn)) {
      const [x, y] = at(now.stage, now.lower);
      const below = gap > 2 * radius + 11;
      label(c, x + (below ? 0 : radius + 8), y + (below ? radius + 12 : now.lower === n - 1 ? -8 : 16), `${num(degrees(...now.turn))}°`, { color: colors.s2, align: below ? "center" : "left", size: 12 });
    }

    say(sentence(step));
    numbers.set(now
      ? { a: complex(now.a), b: complex(now.b), turn: `${num(degrees(...now.turn))}°`, sum: complex(now.sum), difference: complex(now.difference) }
      : { a: "–", b: "–", turn: "–", sum: "–", difference: "–" });
    work.update([
      { name: "By definition", value: n * n, color: "muted" },
      { name: "FFT, all steps", value: moves.length, color: "s2" },
      { name: "FFT so far", value: Math.max(0, step - 1), color: "s2" },
    ]);
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
