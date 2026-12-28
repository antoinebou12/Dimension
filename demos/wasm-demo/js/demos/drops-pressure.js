// The pressure over the density: with enough attraction it falls in the middle, and the fluid separates.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, digits, readouts, stage } from "../ui.js";

const [MOST, COUNT] = [3, 240];

export function mount(root, { dropPhases, dropPressures }) {
  const view = new View(stage(root, "The pressure over the density, with two dots at the densities of vapor and water", "low"), { flat: true });
  const say = caption(root);
  const row = controls(root);
  const pull = row.slider("How strongly dense cells attract each other", { min: 0, max: 6.5, step: 0.1, value: 5.5, format: (v) => v.toFixed(1) }, () => show());
  const out = readouts(root, { vapor: "Density of vapor", water: "Density of water", ratio: "Water is denser by" });
  let phases = [];

  function show() {
    phases = Array.from(dropPhases(pull.value));
    if (phases.length) {
      const [vapor, water] = phases;
      out.set({ vapor: digits(vapor), water: digits(water), ratio: `${digits(water / vapor, 2)} times` });
      say("Between its two turns, the curve falls: more fluid makes less pressure. Such a place sucks in even more fluid, until everything is either vapor or water. Both dots have the same pressure.");
    } else {
      out.set({ vapor: "–", water: "–", ratio: "–" });
      say(pull.value === 0 ? "Without attraction, the pressure is a third of the density, as in a gas." : "The curve rises everywhere, so each difference of the density goes away. The attraction has to be above 4.");
    }
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const values = Array.from(dropPressures(pull.value, MOST, COUNT));
    // With a strong pull, the curve goes below zero, and its lowest point has to be in the picture.
    const high = pull.value > 2.5 ? 0.24 : 1;
    const plot = new Plot(view, { x: [0, MOST], y: [Math.min(0, 1.15 * Math.min(...values)), high], box: [48, 24, -14, -40] });
    plot.axes({ x: "Density", y: "Pressure" });
    const points = values.map((p, i) => [(i / (COUNT - 1)) * MOST, p]);
    plot.clip(() => {
      if (phases.length) {
        const [vapor, water] = phases;
        plot.bar(vapor, water, plot.y[0], plot.y[1], fade(colors.muted, 0.13));
        const level = values[Math.round((vapor / MOST) * (COUNT - 1))];
        plot.line([[vapor, level], [water, level]], colors.muted, 1.5, [5, 5]);
      }
      plot.line(points, colors.ink, 2.5);
      if (phases.length) {
        for (const [density, name, color] of [[phases[0], "Vapor", "s2"], [phases[1], "Water", "s1"]]) {
          const at = [density, points[Math.round((density / MOST) * (COUNT - 1))][1]];
          plot.dot(at, 6, colors[color]);
          plot.label(plot.px(at[0]) + 10, plot.py(at[1]) + 20, name, { color: colors[color] });
        }
        plot.label(plot.px(0.5 * (phases[0] + phases[1])), plot.top + 18, "breaks up", { align: "center", color: colors.muted });
      }
    });
    view.flush();
  }

  show();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
