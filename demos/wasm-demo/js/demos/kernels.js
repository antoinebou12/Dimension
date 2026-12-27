// The curves of the smoothing kernels: weight and slope, and the volume below the weight.

import { View, colors, mix } from "../view.js";
import { caption, controls, digits, h, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";

const NAMES = [["poly6", "Poly6"], ["spiky", "Spiky"], ["viscosity", "Viscosity"], ["spline", "Cubic spline"], ["wendland", "Wendland C2"]];
const TEXTS = {
  poly6: "Poly6 only needs the square of the distance, so no square root. It is smooth, but its slope is 0 in the middle: two particles at almost the same place do not push each other apart.",
  spiky: "Spiky has its steepest slope in the middle. So the push gets stronger the closer two particles are. Its slope is used for pressure.",
  viscosity: "This kernel is made for friction between particles. Its second derivative is positive everywhere, so friction only makes speeds more equal and never faster. The weight itself gets endless in the middle.",
  spline: "The cubic spline is made of two pieces that fit smoothly. It looks like a bell curve that ends at the radius, and it is a common choice in astronomy and engineering.",
  wendland: "Wendland C2 is one short polynomial. Particles do not form pairs with it, even with many neighbors.",
};
/** The widest kernel that fits into the charts. */
const WIDEST = 1.5;
const SAMPLES = 120;

export function mount(root, { kernelCurve, kernelVolume }) {
  const bar = controls(root);
  const name = bar.select("Kernel", NAMES, "poly6", () => update());
  const dims = bar.select("Space", [["2", "2D"], ["3", "3D"]], "2", () => update());
  const radius = bar.slider("Radius h", { min: 0.6, max: WIDEST, step: 0.05, value: 1 }, () => update());
  const compare = bar.toggle("Show the others", true, () => update());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const spot = stage(pair, "The kernel from above: the darker, the more weight");
  const right = h("div");
  pair.append(right);
  const weight = lineChart(right, { title: "Weight", height: 200, x: "Distance", y: "Weight" });
  const slope = lineChart(right, { title: "Slope of the weight", height: 170, x: "Distance", y: "Slope", format: (v) => digits(v).replace("-", "−") });
  const say = caption(root);
  const numbers = readouts(root, { volume: "Volume below the weight", middle: "Weight in the middle", steepest: "Steepest slope" });
  const view = new View(spot, { flat: true, target: [0, 0, 0], fit: [WIDEST + 0.1, WIDEST + 0.1] });

  const curve = (kernel, samples = SAMPLES) => {
    const flat = kernelCurve(kernel, radius.value, Number(dims.value), WIDEST, samples);
    return Array.from({ length: flat.length / 4 }, (_, i) => flat.subarray(4 * i, 4 * i + 4));
  };

  function update() {
    const chosen = curve(name.value);
    const others = compare.checked ? NAMES.filter(([id]) => id !== name.value && id !== "viscosity").map(([id, label]) => [label, curve(id)]) : [];
    const chosenName = NAMES.find(([id]) => id === name.value)[1];
    // The viscosity kernel has no end in the middle. The chart cuts it off.
    const top = 1.15 * Math.max(...["poly6", "spiky", "spline", "wendland"].map((id) => curve(id, 60)[1][1]));
    const steep = 1.15 * Math.max(...["poly6", "spiky", "spline", "wendland"].flatMap((id) => curve(id, 60).slice(1).map((row) => -row[2])));
    const inChart = (rows, k, from, to) => rows.filter((row) => row[k] >= from && row[k] <= to).map((row) => [row[0], row[k]]);
    const lines = (k, from, to) => [
      ...others.map(([label, rows]) => ({ name: label, quiet: true, points: inChart(rows, k, from, to) })),
      { name: chosenName, color: "s1", points: inChart(chosen.slice(1), k, from, to) },
    ];
    weight.update({ series: lines(1, 0, top), marker: radius.value });
    slope.update({ series: lines(2, -steep, 0), marker: radius.value });
    const inside = chosen.slice(1);
    numbers.set({
      volume: kernelVolume(name.value, radius.value, Number(dims.value)).toFixed(4),
      middle: name.value === "viscosity" ? "endless" : digits(chosen[0][1]),
      steepest: name.value === "viscosity" ? "endless" : digits(Math.min(...inside.map((row) => row[2]))).replace("-", "−"),
    });
    say(TEXTS[name.value]);
    view.dirty = true;
  }

  function draw() {
    const rows = curve(name.value, 60);
    const top = Math.max(...rows.slice(2).map((row) => row[1]));
    view.clear();
    const { context: c } = view;
    const [x, y, , k] = view.project([0, 0, 0]);
    // Rings from the outside to the middle, each with the weight at its distance.
    for (let i = rows.length - 1; i > 0; i--) {
      if (rows[i][0] > radius.value) continue;
      c.fillStyle = mix(colors.stage, colors.s1, Math.min(1, Math.max(0, rows[i][1] / top)));
      c.beginPath();
      c.arc(x, y, rows[i][0] * k, 0, 7);
      c.fill();
    }
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.5;
    c.setLineDash([5, 5]);
    c.beginPath();
    c.arc(x, y, radius.value * k, 0, 7);
    c.stroke();
    c.setLineDash([]);
    view.arrow([0, 0, 0], [radius.value, 0, 0], colors.ink, 1.5);
    view.text([radius.value / 2, 0, 0], "h", { dx: 0, dy: -8, align: "center" });
    view.flush();
  }

  update();
  return {
    redraw() {
      update();
    },
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
