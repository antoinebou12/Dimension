// Four lamps above four metal plates: the same number of rays, looking for light in four ways.

import { barChart, lineChart } from "../chart.js";
import { iconButton } from "../icons.js";
import { gallery, percent } from "../painters.js";
import { controls, h, legend } from "../ui.js";

const SIZE = [300, 200];
const WAYS = [
  ["lamp", "Rays to the lamps", "noisy where a large lamp is mirrored in polished metal", "s1", "Lamps"],
  ["surface", "Rays along the reflection", "noisy where a small lamp lights rough things", "s2", "Reflection"],
  ["balance", "Both, balance heuristic", "little noise everywhere", "s3", "Balance"],
  ["power", "Both, power heuristic", "trusts the better way even more", "ink", "Power"],
];
const MOST = 10;
const times = (v) => `× ${v.toFixed(2)}`;

export function mount(root) {
  const cells = gallery(root, WAYS.map(([, name, about, color]) => [name, about, color]), SIZE);
  const bar = controls(root);
  const scale = (label) => bar.slider(label, { min: -2, max: 1.5, step: 0.25, value: 0, format: (v) => times(2 ** v) }, () => start());
  const roughness = scale("Roughness of the metal");
  const size = scale("Size of the lamps");
  const rays = bar.slider("Rays per pixel", { min: 2, max: MOST, value: 4, format: (v) => String(2 ** v) }, () => start());
  const weights = bar.toggle("Color by finder", false, () => {
    key.hidden = !weights.checked;
    for (const { painter } of cells) painter.look(weights.checked);
  });
  iconButton(bar, "again", "Start again", () => start());
  const key = h("div", { hidden: true });
  root.append(key);
  legend(key, [["s1", "Found by a ray to a lamp"], ["s2", "Found by a ray along the reflection"]]);
  const below = h("div", { class: "pair" });
  root.append(below);
  const [left, right] = [h("div"), h("div")];
  below.append(left, right);
  const bars = barChart(left, { title: "Noise with this many rays", format: percent });
  const chart = lineChart(right, { title: "The noise falls with every ray", x: "rays per pixel", y: "noise", log: true, height: 230 });
  let history = [];

  function start() {
    history = WAYS.map(() => []);
    cells.forEach(({ painter }, i) =>
      painter.start(["plates", [2 ** roughness.value, 2 ** size.value], WAYS[i][0], [1], ...SIZE], { rounds: 2 ** (rays.value - 1), view: [weights.checked] }));
  }

  function tell() {
    bars.update(WAYS.map(([, name, , color], i) => ({ name: name.replace("heuristic", "").replace(", ", ": "), color, value: history[i].at(-1)?.[1] ?? NaN })));
    chart.update({ series: WAYS.map(([, , , color, name], i) => ({ name, color, points: history[i] })).filter(({ points }) => points.length) });
  }

  start();
  return {
    redraw() {
      for (const { view } of cells) view.dirty = true;
      tell();
    },
    frame() {
      let fresh = false;
      cells.forEach((cell, i) => {
        if (!cell.tick()) return;
        fresh = true;
        const { rounds, numbers, spent } = cell.painter;
        const count = 2 * rounds;
        cell.say(`${count} rays per pixel, noise ${percent(numbers[0])}, ${(spent / 1000).toFixed(1)} s`);
        const last = history[i].at(-1)?.[0] ?? 0;
        // One pass has no spread that could be measured. Later, close points would only hide each other.
        if (Number.isFinite(numbers[0]) && (count > 1.2 * last || (cell.painter.done && count > last))) history[i].push([count, numbers[0]]);
      });
      if (fresh) tell();
    },
  };
}
