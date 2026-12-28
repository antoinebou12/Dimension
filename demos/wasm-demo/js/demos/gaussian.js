// The bell curve: drag its middle and its width, and read the height at one place.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { controls, h, legend, readouts, stage } from "../ui.js";
import { fixed, formula, fraction, live } from "../language.js";

const REACH = 7;
const TOP = 0.72;
const PLACES = Float64Array.from({ length: 281 }, (_, i) => (REACH * (i - 140)) / 140);

export function mount(root, { gaussianHeights, gaussianBelow, gaussianShares }) {
  const canvas = stage(root, "A bell curve with three dots: its middle, its width, and a place to read the height", "tall");
  legend(root, [["s1", "Middle μ"], ["s3", "Width σ"], ["s2", "Your place x"]]);
  const bar = controls(root);
  const redraw = () => (dirty = true);
  const mean = bar.slider("Middle μ", { min: -3, max: 3, step: 0.05, value: 0, format: (v) => fixed(v) }, redraw);
  const deviation = bar.slider("Width σ", { min: 0.6, max: 2.5, step: 0.05, value: 1, format: (v) => fixed(v) }, redraw);
  const place = bar.slider("Place x", { min: -6, max: 6, step: 0.05, value: 1.5, format: (v) => fixed(v) }, redraw);
  const numbers = readouts(root, { height: "Height at x", distance: "From μ to x", below: "Values below x", top: "Highest point" });
  const box = h("div");
  root.append(box);
  const show = formula(box,
    `height = ${fraction("1", "<var>σ</var> · √(2π)")} · <i>e</i><sup> −½ · ((<var>x</var> − <var>μ</var>) / <var>σ</var>)²</sup>`,
    [["<var>μ</var>", "the middle, or mean"], ["<var>σ</var>", "the width, or standard deviation"], ["<i>e</i>", "the number 2.718…"]]);

  const view = new View(canvas, { flat: true });
  const shares = [1, 2, 3].map((k) => gaussianShares(k)[0]);
  let plot = null;
  let dirty = true;
  const heights = (places) => gaussianHeights(mean.value, deviation.value, Float64Array.from(places));

  draggable(view, () => {
    if (!plot) return [];
    const [m, s, x] = [mean.value, deviation.value, place.value];
    const [atX, atSide, atMiddle] = heights([x, m + s, m]);
    const handle = (at, set) => plot.handle(at, (v) => (set(v), redraw()), 32);
    return [
      handle([x, atX], (v) => (place.value = v)),
      handle([m + s, atSide], (v) => (deviation.value = v - m)),
      handle([m, atMiddle], (v) => (mean.value = v)),
    ];
  });

  function draw() {
    const [m, s, x] = [mean.value, deviation.value, place.value];
    const [now, side, peak] = heights([x, m + s, m]);
    view.clear();
    plot = new Plot(view, { x: [-REACH, REACH], y: [0, TOP], box: [38, 24, -14, -104] });
    plot.axes({ y: "Height" });
    plot.clip(() => {
      // From the outside in, so that the area gets stronger toward the middle.
      for (const k of [3, 2, 1]) {
        const places = [m - k * s, ...PLACES.filter((v) => Math.abs(v - m) < k * s), m + k * s];
        const tops = heights(places);
        plot.band(places.map((v, i) => [v, 0, tops[i]]), fade(colors.s1, 0.17));
      }
      const all = heights(PLACES);
      plot.line(Array.from(PLACES, (v, i) => [v, all[i]]), colors.s1, 2.5);
    });
    // One ruler for each share, below the axis.
    shares.forEach((share, i) => {
      const y = plot.bottom + 36 + 23 * i;
      const [a, b] = [-(i + 1), i + 1].map((k) => Math.max(plot.left, Math.min(plot.right, plot.px(m + k * s))));
      for (const line of [[[a, y], [b, y]], [[a, y - 5], [a, y + 5]], [[b, y - 5], [b, y + 5]]]) plot.stroke(line, colors.muted, 1.5);
      plot.label(plot.px(m), y + 5, `${(100 * share).toFixed(1)}% within ${i ? i + 1 : ""}σ`, { align: "center" });
    });

    plot.stroke([[plot.px(m), plot.bottom], [plot.px(m), plot.py(peak)]], colors.muted, 1, [4, 4]);
    plot.line([[m, side], [m + s, side]], colors.s3, 2);
    plot.label(plot.px(m + s / 2), plot.py(side) + 17, "σ", { align: "center", color: colors.s3 });
    plot.stroke([[plot.px(x), plot.bottom], [plot.px(x), plot.py(now)], [plot.left, plot.py(now)]], colors.s2, 1.5, [5, 4]);
    plot.dot([m, peak], 8, colors.s1);
    plot.dot([m + s, side], 8, colors.s3);
    plot.dot([x, now], 8, colors.s2);
    plot.label(plot.px(m), plot.py(peak) - 14, "μ", { align: "center", color: colors.s1 });
    plot.label(plot.px(x) + (x < m ? -13 : 13), plot.py(now) - 7, "x", { align: x < m ? "right" : "left", color: colors.s2 });

    const below = 100 * gaussianBelow(m, s, x);
    numbers.set({
      height: fixed(now, 3),
      distance: `${fixed((x - m) / s)} σ`,
      below: `${below.toFixed(below < 0.1 || below > 99.9 ? 4 : 1)}%`,
      top: fixed(peak, 3),
    });
    const width = live(fixed(s), "s3");
    const middle = `${m < 0 ? "+" : "−"} ${live(fixed(Math.abs(m)), "s1")}`;
    show(`height = ${fraction("1", `${width} · 2.507`)} · <i>e</i><sup> −½ · ((${live(fixed(x), "s2")} ${middle}) / ${width})²</sup> = ${fixed(peak, 3)} · ${fixed(now / peak, 3)} = ${live(fixed(now, 3), "s2")}`);
  }

  return {
    redraw,
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
