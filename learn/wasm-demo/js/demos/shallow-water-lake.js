// A lake where nothing should happen. Calculated carelessly, it starts to flow by itself.

import { View, colors, mix } from "../view.js";
import { choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

const [CELLS, SIZE, LEVEL] = [40, 1, 1.2];
const LENGTH = CELLS * SIZE;
/** The arrow of a flow of 0.1 m²/s in meters of the picture. */
const ARROW = 2;

export function mount(root, { ShallowLab }) {
  const way = choice(root, "How the slope is calculated", [["naive", "Two formulas"], ["balanced", "One formula"]], "naive", () => start());
  const canvas = stage(root, "A lake with a hill on its ground, cut into cells. Arrows show how much water flows.");
  legend(root, [["s1", "Water"], ["shape", "Ground"], ["s2", "Flow, very much enlarged"]]);
  root.append(h("h3", {}, "Its surface, enlarged"));
  const small = stage(root, "Height of the surface compared to calm water, in centimeters", "low");
  const bar = controls(root);
  const height = bar.slider("Height of the hill", { min: 0, max: 1.8, step: 0.1, value: 0.9, format: (v) => `${v} m` }, () => start());
  bar.button("Start again", () => start());
  const numbers = readouts(root, { time: "Time", fastest: "Fastest water", range: "Highest minus lowest place of the surface" });
  const [view, close] = [new View(canvas, { flat: true }), new View(small, { flat: true })];
  let lab = null;
  let clock = 0;

  function start() {
    lab?.free();
    const hill = Float64Array.from({ length: CELLS }, (_, i) => height.value * Math.exp(-(((i + 0.5) * SIZE - 17) ** 2) / 22));
    lab = new ShallowLab(hill, CELLS, SIZE);
    lab.set(0, false, way.value === "balanced");
    lab.fill(LEVEL);
    clock = 0;
  }

  function draw() {
    const [grounds, depths, speeds] = [lab.grounds(), lab.depths(), lab.speeds()];
    view.clear();
    const plot = new Plot(view, { x: [0, LENGTH], y: [0, 1.9], box: [44, 26, -14, -40] });
    plot.axes({ x: "Meters", y: "Meters" });
    plot.clip(() => {
      for (let i = 0; i < CELLS; i++) {
        const [a, b] = [i * SIZE, (i + 0.94) * SIZE];
        plot.bar(a, b, grounds[i], grounds[i] + depths[i], mix(colors.stage, colors.s1, 0.6));
        plot.bar(a, b, 0, grounds[i], colors.shape);
      }
    });
    for (let i = 0; i < CELLS; i++) {
      const flow = speeds[i] * depths[i];
      const long = Math.max(-0.9, Math.min(0.9, ARROW * 10 * flow));
      if (Math.abs(long) < 0.08) continue;
      const [x, y] = [(i + 0.47) * SIZE, grounds[i] + depths[i] / 2];
      const [from, to] = [plot.px(x - long / 2), plot.px(x + long / 2)];
      const at = plot.py(y);
      const tip = Math.sign(long) * Math.min(6, Math.abs(to - from) / 2);
      plot.stroke([[from, at], [to, at]], colors.s2, 2.5);
      plot.stroke([[to - tip, at - 4], [to, at], [to - tip, at + 4]], colors.s2, 2.5);
    }

    close.clear();
    const zoom = new Plot(close, { x: [0, LENGTH], y: [-12, 12], box: [44, 26, -14, -26] });
    zoom.axes({ y: "Centimeters", ys: [-10, 0, 10], xs: [] });
    const surface = Array.from(depths, (d, i) => [(i + 0.5) * SIZE, 100 * (grounds[i] + d - LEVEL)]);
    // A dry cell has no surface.
    const pieces = [[]];
    surface.forEach((p, i) => (depths[i] > 1e-4 ? pieces.at(-1).push(p) : pieces.push([])));
    zoom.clip(() => pieces.filter((p) => p.length).forEach((p) => zoom.line(p, colors.s1, 2.5)));
    const wet = pieces.flat().map(([, y]) => y);
    const range = Math.max(...wet) - Math.min(...wet);
    const fastest = speeds.reduce((a, b) => Math.max(a, Math.abs(b)), 0);
    numbers.set({ time: `${clock.toFixed(0)} s`, fastest: fastest < 1e-6 ? "calm" : `${digits(100 * fastest, 2)} cm/s`, range: range < 1e-4 ? "0 cm" : `${digits(range, 2)} cm` });
  }

  start();
  return {
    redraw: () => draw(),
    frame(dt) {
      clock += lab.advance(dt, 50);
      draw();
      view.dirty = close.dirty = false;
    },
  };
}
