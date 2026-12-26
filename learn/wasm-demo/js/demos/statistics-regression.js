// Drag points and see the line of least squares with its confidence band.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { controls, digits, legend, readouts, stage } from "../ui.js";

const START = [[0.8, 2.1], [1.7, 1.6], [2.4, 3.4], [3.1, 2.9], [3.9, 4.6], [4.8, 3.3], [5.6, 5.4], [6.3, 4.4], [7.2, 6.3], [8.1, 5.2], [9.1, 7.1]];
const FLAT = [[0.8, 4.4], [1.7, 6.1], [2.4, 3.0], [3.1, 5.3], [3.9, 3.7], [4.8, 6.4], [5.6, 4.1], [6.3, 3.2], [7.2, 5.9], [8.1, 4.0], [9.1, 5.2]];
const PLACES = Float64Array.from({ length: 61 }, (_, i) => i / 6);

export function mount(root, { statisticsLine }) {
  const canvas = stage(root, "Points with a straight line and a band around it", "grab");
  legend(root, [["s1", "Your points"], ["s3", "The line, with the band that contains the true line"], ["s2", "Errors: their squares are as small as possible"]]);
  const bar = controls(root);
  const which = bar.slider("Point", { min: 1, max: START.length, value: START.length }, (i) => {
    height.value = points[i - 1][1];
    dirty = true;
  });
  const height = bar.slider("Its height", { min: 0, max: 10, step: 0.1, value: 7.1, format: (v) => v.toFixed(1) }, (y) => {
    points[which.value - 1][1] = y;
    dirty = true;
  });
  const level = bar.select("Confidence", [["0.8", "80%"], ["0.95", "95%"], ["0.99", "99%"]], "0.95", () => (dirty = true));
  bar.button("Clear trend", () => use(START));
  bar.button("No trend", () => use(FLAT));
  const numbers = readouts(root, { line: "Line", slope: "Slope", interval: "Its interval", squared: "r²", luck: "Chance by luck alone" });

  const view = new View(canvas, { flat: true });
  let points = [];
  let plot = null;
  let dirty = true;

  function use(list) {
    points = list.map((p) => [...p]);
    height.value = points[which.value - 1][1];
    dirty = true;
  }
  use(START);

  const inside = (v) => Math.max(0, Math.min(10, v));
  draggable(view, () => (plot ? points.map((p, i) => plot.handle(p, (x, y) => {
    points[i] = [inside(x), inside(y)];
    which.value = i + 1;
    height.value = points[i][1];
    dirty = true;
  }, 28)) : []));

  function draw() {
    view.clear();
    plot = new Plot(view, { x: [0, 10], y: [0, 10], box: [34, 20, -14, -28] });
    plot.axes();
    const [xs, ys] = [0, 1].map((k) => Float64Array.from(points, (p) => p[k]));
    let fit = null;
    try {
      fit = statisticsLine(xs, ys, Number(level.value), PLACES);
    } catch {
      // All points on top of each other have no line.
    }
    if (fit) {
      const [intercept, slope, squared, low, high, luck] = fit;
      const band = Array.from(PLACES, (x, i) => [x, fit[6 + 2 * i] - fit[7 + 2 * i], fit[6 + 2 * i] + fit[7 + 2 * i]]);
      plot.clip(() => {
        plot.band(band, fade(colors.s3, 0.2));
        for (const [x, y] of points) plot.line([[x, y], [x, intercept + slope * x]], colors.s2, 1.5);
        plot.line([[0, intercept], [10, intercept + 10 * slope]], colors.s3, 2.5);
      });
      const sign = (v) => v.toFixed(2).replace("-", "−");
      numbers.set({
        line: `y = ${sign(intercept)} ${slope < 0 ? "−" : "+"} ${Math.abs(slope).toFixed(2)} x`,
        slope: sign(slope),
        interval: `${sign(low)} to ${sign(high)}`,
        squared: squared.toFixed(2),
        luck: luck < 1e-4 ? "< 0.01%" : `${digits(100 * luck, 2)}%`,
      });
    }
    points.forEach((p, i) => {
      const chosen = i === which.value - 1;
      plot.dot(p, chosen ? 8 : 6, colors.s1);
      if (chosen) {
        view.context.beginPath();
        view.context.arc(plot.px(p[0]), plot.py(p[1]), 12, 0, 7);
        view.context.strokeStyle = colors.s1;
        view.context.lineWidth = 1.5;
        view.context.stroke();
      }
    });
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
