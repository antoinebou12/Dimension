// Two balloons with a tube between them, and where they are on the curve of the pressure.

import { View, colors, fade } from "../view.js";
import { caption, controls, readouts, stage } from "../ui.js";
import { Plot, label } from "../plot.js";

const RADIUS = 0.05;
const TOP = 7 ** (1 / 6);

export function mount(root, { BalloonPair }) {
  const canvas = stage(root, "Two balloons with a tube between them. Below, a curve shows how much pressure a balloon of each size has.", "tall");
  const say = caption(root);
  const numbers = readouts(root, { first: "Left balloon", second: "Right balloon", all: "Air in both" });
  const bar = controls(root);
  const fill = () => {
    valve.checked = false;
    pair.fill(first.value, second.value);
    dirty = true;
  };
  const size = (value) => ({ min: 1.02, max: 2.6, step: 0.02, value, format: (v) => `${v.toFixed(2)} ×` });
  const first = bar.slider("Left balloon", size(1.6), fill);
  const second = bar.slider("Right balloon", size(2.2), fill);
  const valve = bar.toggle("Open the valve", false, () => (dirty = true));
  const view = new View(canvas, { flat: true });
  const pair = new BalloonPair(RADIUS, first.value, second.value);
  const curve = Array.from({ length: 120 }, (_, i) => 1 + (2.3 * i) / 119).map((s) => [s, pair.pressure(s)]);
  let dirty = true;

  function balloon(c, x, y, unit, stretch, color) {
    const r = unit * stretch;
    c.beginPath();
    c.arc(x, y - r - 9, r, 0, 7);
    c.fillStyle = fade(color, Math.max(0.25, 0.95 - 0.28 * (stretch - 1)));
    c.fill();
    c.strokeStyle = color;
    // The skin gets thinner.
    c.lineWidth = Math.max(1, 6 / stretch ** 2);
    c.stroke();
  }

  function draw() {
    const { context: c, width, height } = view;
    const m = pair.measure();
    const flowing = valve.checked && Math.abs(m[1] - m[4]) > 0.003;
    view.clear();
    const floor = 0.55 * height;
    // With all of the air, one balloon gets 3.3 times as large as at rest.
    const unit = Math.min((floor - 24) / 6.6, (0.5 * width - 6) / 6.3);
    const places = [0.5 * width - 3 * unit, 0.5 * width + 3 * unit];
    // The tube with its valve.
    c.lineCap = "round";
    for (const [color, wide] of [[colors.muted, 9], [colors.stage, 5]]) {
      c.strokeStyle = color;
      c.lineWidth = wide;
      c.beginPath();
      c.moveTo(places[0], floor - 9);
      c.lineTo(places[0], floor + 4);
      c.lineTo(places[1], floor + 4);
      c.lineTo(places[1], floor - 9);
      c.stroke();
    }
    const middle = 0.5 * width;
    c.fillStyle = c.strokeStyle = valve.checked ? colors.s3 : colors.muted;
    c.lineWidth = 4;
    c.beginPath();
    c.arc(middle, floor + 4, 7, 0, 7);
    c.fill();
    c.beginPath();
    c.moveTo(middle - (valve.checked ? 12 : 0), floor + 4 - (valve.checked ? 0 : 12));
    c.lineTo(middle + (valve.checked ? 12 : 0), floor + 4 + (valve.checked ? 0 : 12));
    c.stroke();
    places.forEach((x, i) => balloon(c, x, floor, unit, m[3 * i], [colors.s1, colors.s2][i]));
    if (flowing) label(c, middle, floor - 14, m[1] > m[4] ? "air →" : "← air", { align: "center" });

    const plot = new Plot(view, { x: [1, 3.3], y: [0, 3.4], box: [48, floor + 44, -16, -38] });
    plot.axes({ x: "Radius, compared to its radius at rest", y: "More pressure than outside, kPa", ys: [0, 1, 2, 3] });
    plot.line(curve, colors.ink, 2);
    const peak = [TOP, pair.pressure(TOP)];
    plot.line([[TOP, 0], peak], colors.muted, 1, [3, 4]);
    [0, 1].forEach((i) => plot.dot([m[3 * i], m[3 * i + 1]], 7, [colors.s1, colors.s2][i]));
    view.dirty = false;

    numbers.set({ first: `${m[1].toFixed(2)} kPa`, second: `${m[4].toFixed(2)} kPa`, all: `${(m[2] + m[5]).toFixed(2)} l` });
    const [small, large] = [Math.min(m[0], m[3]), Math.max(m[0], m[3])];
    if (!valve.checked) say("Which balloon gets smaller when the valve opens? Guess first, and then open it.");
    else if (flowing) say("Air goes from more pressure to less. On the right side of the hill, the smaller balloon has more pressure, so it blows up the larger one.");
    else if (large - small > 0.02) say("Both have the same pressure now, but one is on the left side of the hill and the other one on the right side. So they rest at different sizes.");
    else say("Both have the same size now. That happens if there is too little air to get over the hill.");
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (valve.checked) {
        pair.flow(1e-6, Math.min(dt, 0.05));
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = false;
    },
  };
}
