// One point of rough metal, one lamp, and the rays that look for its light.

import { barChart, lineChart } from "../chart.js";
import { iconButton } from "../icons.js";
import { percent } from "../painters.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, draggable, fade, mix } from "../view.js";

const WAYS = [["lamp", "Only to the lamp", "s1", "Lamp"], ["surface", "Only along the reflection", "s2", "Reflection"], ["balance", "Both, balance", "s3", "Balance"], ["power", "Both, power", "ink", "Power"]];
/** The order of the numbers from Rust. */
const ORDER = ["surface", "lamp", "balance", "power"];
const PAIRS = 8;
const ANGLES = 901;
const REACH = 1.75;
const SAY = {
  lamp: "Every ray meets the lamp, but the metal sends most of that light somewhere else. A few rays near the mirror direction bring a lot, and the others next to nothing.",
  surface: "Every ray goes where the metal sends light, but most of them miss the lamp. The few that hit it bring a lot.",
  balance: "One ray of each kind. Where the blue chance is higher, the blue ray counts more, and where the orange chance is higher, the orange one.",
  power: "The same with squared chances. The better way counts almost alone, and that helps if one of the two is nearly perfect.",
};
const way = (angle, length) => [length * Math.sin(angle), length * Math.cos(angle), 0];

export function mount(root, { MetalPoint }) {
  const how = choice(root, "Where the rays go", WAYS, "power", () => update());
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "A point on rough metal, an eye on the left and a lamp on the right. Drag the eye and the lamp."), { flat: true, target: [0.1, 1.36, 0], fit: [3.1, 1.6] });
  const plotView = new View(stage(right, "The chance of each direction for both kinds of rays"), { flat: true });
  legend(root, [["s1", "Ray to the lamp, and its chance"], ["s2", "Ray along the reflection, and its chance"], ["muted", "Misses the lamp, or counts almost nothing"]]);
  const say = caption(root);
  const bar = controls(root);
  const roughness = bar.slider("Roughness", { min: 0.15, max: 1, step: 0.01, value: 0.42, format: (v) => v.toFixed(2) }, () => update());
  const size = bar.slider("Radius of the lamp", { min: 0.03, max: 0.9, step: 0.01, value: 0.35, format: (v) => v.toFixed(2) }, () => update());
  iconButton(bar, "dice", "Other random rays", () => (seed++, update()));
  const numbers = readouts(root, { found: `Average of ${2 * PAIRS} rays`, exact: "Exact light" });
  const lower = h("div", { class: "pair" });
  root.append(lower);
  const [barsBox, chartBox] = [h("div"), h("div")];
  lower.append(barsBox, chartBox);
  const bars = barChart(barsBox, { title: "Noise of one pair of rays, computed exactly", format: percent });
  const sweep = lineChart(chartBox, { title: "The same for every roughness", x: "roughness", y: "noise", log: true, height: 230 });

  let eye = -0.72;
  let lamp = [1.55, 1.75];
  let seed = 1;
  let point = null;
  let rays = [];
  let chances = [];
  let dirty = true;

  const make = (rough) => new MetalPoint(eye, rough, ...lamp, size.value);

  function update() {
    point?.free();
    point = make(roughness.value);
    const flat = point.rays(how.value, PAIRS, seed);
    rays = Array.from({ length: flat.length / 4 }, (_, i) => flat.subarray(4 * i, 4 * i + 4));
    chances = point.chances(ANGLES, how.value);
    const light = point.light();
    numbers.set({ found: digits(rays.reduce((sum, r) => sum + r[3], 0) / rays.length, 3), exact: digits(light, 3) });
    const noise = point.noise();
    bars.update(WAYS.map(([id, name, color]) => ({ name, color, value: noise[ORDER.indexOf(id)], active: id === how.value })));
    const steps = Array.from({ length: 36 }, (_, i) => 0.15 + (0.85 * i) / 35);
    const all = steps.map((rough) => {
      const other = make(rough);
      const out = other.noise();
      other.free();
      return out;
    });
    sweep.update({
      series: WAYS.map(([id, , color, name]) => ({ name, color, points: steps.map((rough, i) => [rough, all[i][ORDER.indexOf(id)]]) })),
      marker: roughness.value,
    });
    say(SAY[how.value]);
    dirty = true;
  }

  draggable(view, () => [
    { at: way(eye, REACH + 0.45), move: ([x, y]) => ((eye = Math.max(-1.35, Math.min(1.35, Math.atan2(x, Math.max(y, 0.01))))), update()) },
    { at: [...lamp, 0], move: ([x, y]) => ((lamp = [Math.max(-2.9, Math.min(2.9, x)), Math.max(0.25, Math.min(2.8, y))]), update()) },
  ]);

  function drawScene() {
    view.clear();
    const ground = 0.18;
    view.polygon([[-3.4, 0, 0], [3.4, 0, 0], [3.4, -ground, 0], [-3.4, -ground, 0]], { fill: colors.shape, stroke: colors.shape });
    // The lobe: how much light the metal sends to the eye from each direction.
    let most = 0;
    for (let i = 0; i < ANGLES; i++) most = Math.max(most, chances[3 * i]);
    const lobe = [[0, 0, 0]];
    for (let i = 0; i < ANGLES; i++) lobe.push(way((i / (ANGLES - 1) - 0.5) * Math.PI, (1.25 * chances[3 * i]) / most));
    view.polygon(lobe, { fill: fade(colors.s2, 0.16), stroke: fade(colors.s2, 0.6), width: 1.2 });

    const [low, high] = span();
    if (high > low) {
      const far = Math.hypot(...lamp);
      const edge = Math.sqrt(Math.max(0, far * far - size.value ** 2));
      view.polygon([[0, 0, 0], way(low, edge), way(high, edge)], { fill: fade(colors.s1, 0.12) });
    }
    const largest = Math.max(1e-9, ...rays.map((r) => r[3]));
    for (const [angle, toLamp, weight, light] of rays) {
      const hits = angle >= low && angle <= high;
      const color = colors[toLamp ? "s1" : "s2"];
      const length = hits ? Math.max(0.3, Math.hypot(...lamp) - size.value * 0.9) : REACH;
      if (Math.abs(angle) > Math.PI / 2) continue;
      if (hits && weight > 0.02) view.line([0, 0, 0], way(angle, length), fade(color, 0.35 + 0.65 * weight), 1 + 3.4 * Math.sqrt(light / largest));
      else view.line([0, 0, 0], way(angle, length), fade(colors.muted, 0.6), 1, { dash: [3, 5] });
    }
    const at = way(eye, REACH + 0.45);
    view.arrow([0, 0, 0], way(eye, REACH + 0.2), colors.ink, 2.5);
    view.dot([0, 0, 0], 5, colors.ink);
    view.ball([...lamp, 0], size.value, colors["seq-0"]);
    view.dot([...lamp, 0], 6, colors.s1, { lift: 2 });
    view.dot(at, 9, colors.ink, { lift: 2 });
    view.text(at, "Eye", { dx: eye < 0 ? -14 : 14, dy: 5, align: eye < 0 ? "right" : "left" });
    view.text([lamp[0], lamp[1] + size.value, 0], "Lamp", { dx: 0, dy: -8, align: "center" });
    view.flush();
  }

  const span = () => {
    const half = Math.asin(Math.min(1, size.value / Math.hypot(...lamp)));
    const middle = Math.atan2(lamp[0], lamp[1]);
    return [middle - half, middle + half].map((v) => Math.max(-Math.PI / 2, Math.min(Math.PI / 2, v)));
  };

  function drawChances() {
    plotView.clear();
    const c = plotView.context;
    const [LOW, HIGH] = [-2, 2];
    const plot = new Plot(plotView, { x: [-90, 90], y: [LOW, HIGH], box: [44, 26, -12, -78] });
    plot.axes({ y: "Chance", xs: [-90, -45, 0, 45, 90], ys: [-2, -1, 0, 1, 2], formatX: (v) => `${v}°`, formatY: (v) => String(10 ** v) });
    const degrees = (i) => (i / (ANGLES - 1) - 0.5) * 180;
    [["s2", 0], ["s1", 1]].forEach(([color, k]) => {
      c.beginPath();
      c.moveTo(plot.px(-90), plot.py(LOW));
      for (let i = 0; i < ANGLES; i++) c.lineTo(plot.px(degrees(i)), plot.py(Math.max(LOW, Math.min(HIGH, Math.log10(Math.max(1e-9, chances[3 * i + k]))))));
      c.lineTo(plot.px(90), plot.py(LOW));
      c.closePath();
      c.fillStyle = fade(colors[color], 0.22);
      c.fill();
      c.strokeStyle = colors[color];
      c.lineWidth = 2;
      c.stroke();
    });
    // The weights matter only where the lamp is.
    const [top, tall] = [plotView.height - 34, 14];
    const [low, high] = span().map((v) => (v * 180) / Math.PI);
    c.fillStyle = colors.line;
    c.fillRect(plot.left, top, plot.right - plot.left, tall);
    const step = (plot.right - plot.left) / (ANGLES - 1);
    for (let i = 0; i < ANGLES; i++) {
      if (degrees(i) < low || degrees(i) > high) continue;
      c.fillStyle = mix(colors.s1, colors.s2, chances[3 * i + 2]);
      c.fillRect(plot.px(degrees(i)) - step / 2, top, step + 0.8, tall);
    }
    plot.label(plot.left, top + tall + 14, "Weights where the lamp is", { color: colors.muted, light: true });
  }

  update();
  return {
    redraw: () => update(),
    frame() {
      if (!dirty && !view.dirty && !plotView.dirty) return;
      dirty = view.dirty = plotView.dirty = false;
      drawScene();
      drawChances();
    },
  };
}
