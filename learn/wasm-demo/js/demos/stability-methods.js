// The regions of seven methods side by side, next to what the exact solution does.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { caption, h, stage } from "../ui.js";
import { METHODS, paintRegion } from "../stability.js";
import { clamp } from "../math.js";

const WINDOW = [-4, 2, -3.4, 3.4];
const [COLUMNS, ROWS] = [180, 204];

const signed = (v) => (Math.abs(v) < 0.005 ? 0 : v).toFixed(2).replace("-", "−");

export function mount(root, { stabilityRegion, stabilityGrowth }) {
  const grid = h("div", { class: "quad" });
  root.append(grid);
  const say = caption(root);
  let point = [-1, 1.2];
  let dirty = true;

  const panels = [["exact", "Exact solution"], ...METHODS].map(([id, name]) => {
    const box = h("div", {});
    grid.append(box);
    const canvas = stage(box, `Stability region: ${name}`, "small");
    const text = h("p", { class: "units" });
    text.dataset.method = id;
    box.append(text);
    const view = new View(canvas, { flat: true });
    const panel = { id, name, view, text, picture: null, growth: 0 };
    draggable(view, () => [plotOf(view).handle(point, (re, im) => {
      point = [clamp(re, WINDOW[0], WINDOW[1]), clamp(im, WINDOW[2], WINDOW[3])];
      change();
    }, 400)]);
    return panel;
  });

  function plotOf(view) {
    const [left, right, bottom, top] = WINDOW;
    const scale = Math.min((view.width - 12) / (right - left), (view.height - 12) / (top - bottom));
    const [w, tall] = [scale * (right - left), scale * (top - bottom)];
    const [x, y] = [(view.width - w) / 2, (view.height - tall) / 2];
    return new Plot(view, { x: [left, right], y: [bottom, top], box: [x, y, x + w, y + tall] });
  }

  function change() {
    for (const panel of panels) {
      panel.growth = stabilityGrowth(panel.id, ...point);
      const size = panel.growth > 99 ? "over 99" : panel.growth.toFixed(2);
      panel.text.textContent = `${panel.name}: ${size}`;
    }
    const calm = panels.slice(1).filter((p) => p.growth <= 1 + 1e-9).length;
    const real = panels[0].growth <= 1 + 1e-9;
    say(`At z = ${signed(point[0])} ${point[1] < 0 ? "−" : "+"} ${Math.abs(point[1]).toFixed(2)} i, the exact solution ${real ? "does not grow" : "grows"}, and ${calm} of 7 methods stay calm. The numbers say what one step leaves of 1.`);
    dirty = true;
  }

  change();
  return {
    redraw() {
      for (const panel of panels) panel.picture = null;
      dirty = true;
    },
    frame() {
      for (const panel of panels) {
        const { view, id, growth } = panel;
        if (!dirty && !view.dirty) continue;
        panel.picture ??= paintRegion(stabilityRegion(id, COLUMNS, ROWS, new Float64Array(WINDOW)), COLUMNS, ROWS);
        view.clear();
        const plot = plotOf(view);
        panel.picture.draw(view.context, plot.left, plot.top, plot.right - plot.left, plot.bottom - plot.top, { smooth: true });
        plot.clip(() => {
          plot.line([[WINDOW[0], 0], [WINDOW[1], 0]], fade(colors.muted, 0.6), 1);
          plot.line([[0, WINDOW[2]], [0, WINDOW[3]]], fade(colors.muted, 0.6), 1);
        });
        plot.dot(point, 5, growth > 1 + 1e-9 ? colors.s2 : colors.s1);
        view.dirty = false;
      }
      dirty = false;
    },
  };
}
