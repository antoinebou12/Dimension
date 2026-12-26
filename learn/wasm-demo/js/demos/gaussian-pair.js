// Two bell curves: the sum of two random numbers, and the product of both curves.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { choice, controls, h, legend, readouts, stage } from "../ui.js";
import { fixed, formula, fraction, live } from "../language.js";
import { part } from "../blobs.js";

const REACH = 10;
const TOP = 1.2;
const PLACES = Float64Array.from({ length: 251 }, (_, i) => (REACH * i) / 250);
const square = (name) => `<var>σ</var><sub>${name}</sub><sup>2</sup>`;

export function mount(root, { gaussianHeights, gaussianPair }) {
  const what = choice(root, "What to do with two Gaussians", [["product", "Multiply the curves"], ["sum", "Add two random numbers"]], "product", () => show());
  const canvas = stage(root, "Two bell curves and their result. The top and the side of both can be dragged.");
  legend(root, [["s1", "A"], ["s2", "B"], ["s3", "The result"]]);
  const bar = controls(root);
  const redraw = () => (dirty = true);
  const format = (v) => fixed(v);
  const bells = [["A", "s1", 2, 1], ["B", "s2", 4, 0.6]].map(([name, color, mean, deviation]) => ({
    name, color,
    mean: bar.slider(`Middle of ${name}`, { min: 0.5, max: 5, step: 0.05, value: mean, format }, redraw),
    deviation: bar.slider(`Width of ${name}`, { min: 0.5, max: 1.5, step: 0.05, value: deviation, format }, redraw),
  }));
  const numbers = readouts(root, { middle: "Middle of the result", width: "Width of the result" });
  const box = h("div");
  root.append(box);

  const view = new View(canvas, { flat: true });
  let plot = null;
  let showNumbers = null;
  let dirty = true;

  /** The formula belongs to the choice, so it is built again. */
  function show() {
    box.replaceChildren();
    showNumbers = formula(box, what.value === "sum"
      ? part(`middle = <var>μ</var><sub>A</sub> + <var>μ</var><sub>B</sub>`) + part(`width<sup>2</sup> = ${square("A")} + ${square("B")}`)
      : part(`middle = ${fraction(`<var>μ</var><sub>A</sub> · ${square("B")} + <var>μ</var><sub>B</sub> · ${square("A")}`, `${square("A")} + ${square("B")}`)}`) + part(`width<sup>2</sup> = ${fraction(`${square("A")} · ${square("B")}`, `${square("A")} + ${square("B")}`)}`));
    dirty = true;
  }

  const height = (mean, deviation, x) => gaussianHeights(mean, deviation, Float64Array.of(x))[0];
  draggable(view, () => (plot ? bells.flatMap(({ mean, deviation }) => {
    const [m, s] = [mean.value, deviation.value];
    return [
      plot.handle([m, height(m, s, m)], (x) => ((mean.value = x), redraw()), 30),
      plot.handle([m + s, height(m, s, m + s)], (x) => ((deviation.value = x - m), redraw()), 30),
    ];
  }) : []));

  function draw() {
    const [a, b] = bells.map(({ mean, deviation }) => [mean.value, deviation.value]);
    const [sumMiddle, sumWidth, middle, width] = gaussianPair(...a, ...b);
    const sum = what.value === "sum";
    const result = sum ? [sumMiddle, sumWidth] : [middle, width];
    view.clear();
    plot = new Plot(view, { x: [0, REACH], y: [0, TOP], box: [38, 24, -14, -28] });
    plot.axes({ y: "Height" });
    const curve = (m, s) => Array.from(gaussianHeights(m, s, PLACES), (v, i) => [PLACES[i], v]);
    plot.clip(() => {
      plot.band(curve(...result).map(([x, v]) => [x, 0, v]), fade(colors.s3, 0.25));
      plot.line(curve(...result), colors.s3, 3);
      plot.line(curve(...a), colors.s1, 2.5);
      plot.line(curve(...b), colors.s2, 2.5);
    });
    for (const { name, color, mean, deviation } of bells) {
      const [m, s] = [mean.value, deviation.value];
      plot.dot([m, height(m, s, m)], 8, colors[color]);
      plot.dot([m + s, height(m, s, m + s)], 6, colors[color]);
      plot.label(plot.px(m), plot.py(height(m, s, m)) - 13, name, { align: "center", color: colors[color] });
    }
    const top = height(...result, result[0]);
    plot.label(plot.px(result[0]), plot.py(top) - 9, sum ? "A + B" : "A · B", { align: "center", color: colors.s3 });

    numbers.set({ middle: fixed(result[0]), width: fixed(result[1]) });
    const [ma, mb] = [live(fixed(a[0]), "s1"), live(fixed(b[0]), "s2")];
    const [sa, sb] = [live(`${fixed(a[1])}²`, "s1"), live(`${fixed(b[1])}²`, "s2")];
    const [m, s] = [live(fixed(result[0]), "s3"), live(`${fixed(result[1])}²`, "s3")];
    showNumbers(sum
      ? part(`middle = ${ma} + ${mb} = ${m}`) + part(`width<sup>2</sup> = ${sa} + ${sb} = ${s}`)
      : part(`middle = ${fraction(`${ma} · ${sb} + ${mb} · ${sa}`, `${sa} + ${sb}`)} = ${m}`) + part(`width<sup>2</sup> = ${fraction(`${sa} · ${sb}`, `${sa} + ${sb}`)} = ${s}`));
  }

  show();
  return {
    redraw,
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
