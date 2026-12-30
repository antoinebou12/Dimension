// Wavelets against a low-pass filter for three sounds. Both get their best settings.

import { barChart } from "../chart.js";
import { controls, h } from "../ui.js";

const SOUNDS = [["clicks", "Clicks"], ["melody", "Melody"], ["both", "Both"]];
const CORNERS = [300, 500, 700, 1000, 1500, 2500, 3500, 5000, 7000];
const POWER = 14;

export function mount(root, { SoundCleaner }) {
  const amount = controls(root).slider("Hiss", { min: 1, max: 20, value: 5, format: (v) => (v / 100).toFixed(2) }, () => update());
  const row = h("div", { class: "triple" });
  root.append(row);
  const charts = SOUNDS.map(([, title]) => {
    const cell = h("div");
    row.append(cell);
    return barChart(cell, { title, format: (v) => `${v.toFixed(1).replace("-", "−")} dB` });
  });

  function best(tool, settings, clean) {
    return settings.map((setting) => [tool.ratio(clean(...setting)), setting]).reduce((a, b) => (b[0] > a[0] ? b : a));
  }

  function update() {
    SOUNDS.forEach(([sound], i) => {
      const tool = new SoundCleaner(sound, "hiss", amount.value / 100, POWER);
      const [filter] = best(tool, CORNERS.map((corner) => [corner]), (corner) => tool.lowPass(corner));
      const settings = ["haar", "daubechies"].flatMap((name) => [2, 4, 6].flatMap((levels) =>
        ["soft", "hard"].flatMap((rule) => [0.5, 1].map((part) => [name, levels, rule, part * tool.limit(name, levels)]))));
      const [wavelets] = best(tool, settings, (...setting) => tool.wavelets(...setting).subarray(1));
      charts[i].update([
        { name: "Before", value: tool.ratio(tool.noisy()), color: "s2" },
        { name: "Low-pass", value: filter, color: "s3", active: filter > wavelets },
        { name: "Wavelets", value: wavelets, color: "s1", active: wavelets >= filter },
      ], { max: 20 });
      tool.free();
    });
  }

  update();
  return {};
}
