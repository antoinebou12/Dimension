// Thousands of starts at once: where Newton's method ends, and where it ends with a circle.

import { colors, mix, rgb } from "../view.js";
import { Pixels } from "../pixels.js";
import { SearchMap, placeOptions } from "../search-map.js";
import { caption, choice, h, legend } from "../ui.js";

const METHODS = [["newton", "Newton's method"], ["circle", "With a circle"]];
const COLUMNS = 220;
const LOST = 255;
/** A color for each valley. Red is for starts that do not end in a valley. */
const VALLEYS = ["s1", "s3", "s2", "shape"];

export function mount(root, wasm) {
  const land = choice(root, "Landscape", placeOptions("hills", "pass", "four"), "hills", () => load());
  const grid = h("div", { class: "pair" });
  root.append(grid);
  const panels = METHODS.map(([id, name]) => {
    const box = h("div");
    const title = h("figcaption", {}, name);
    const share = h("p", { class: "caption", "data-value": id });
    box.append(h("figure", { class: "chart" }, title));
    grid.append(box);
    const map = new SearchMap(box, wasm, `${name}: the color of each start shows the valley where the search ends`, "low");
    box.append(share);
    return { id, map, share, pixels: null, key: "" };
  });
  legend(root, [["bad", "Does not end in a valley"], ["s1", "One color for each valley"]]);
  const say = caption(root);

  function load() {
    for (const panel of panels) panel.map.show(land.value);
    say({
      pass: "Between both valleys, the bowl does not open to the top, and Newton's method runs to the pass instead of away from it. Outside of this band, it can still be thrown into it.",
      hills: "Newton's method only works close to the three lowest points. From most starts, it goes to a hilltop, to a pass, or far away.",
      four: "With a circle, each start ends in a valley, and mostly in one that is close.",
    }[land.value]);
  }

  function compute(panel) {
    const { area, view } = { area: panel.map.relief.area, view: panel.map.view };
    const rows = Math.max(1, Math.round((COLUMNS * view.height) / view.width));
    const key = [land.value, rows, view.width].join();
    if (panel.key !== key) {
      panel.key = key;
      panel.rows = rows;
      panel.ends = wasm.valleysOfStarts(land.value, panel.id, area, COLUMNS, rows);
      const good = panel.ends.reduce((sum, v) => sum + (v !== LOST), 0);
      panel.share.textContent = `${((100 * good) / panel.ends.length).toFixed(good === panel.ends.length ? 0 : 1)}% of ${panel.ends.length.toLocaleString("en")} starts end in a valley`;
    }
    const palette = VALLEYS.map((name) => rgb(mix(colors.stage, colors[name], 0.5)));
    const lost = rgb(mix(colors.stage, colors.bad, 0.75));
    panel.pixels = new Pixels(COLUMNS, rows).paint((i) => (panel.ends[i] === LOST ? lost : palette[panel.ends[i]]));
  }

  function draw(panel) {
    const { view, valleys } = panel.map;
    compute(panel);
    view.clear();
    view.push(-1e5, (c) => panel.pixels.draw(c, 0, 0, view.width, view.height, { smooth: true }));
    valleys.forEach((place) => panel.map.cross(place));
    view.flush();
  }

  load();
  return {
    redraw: () => panels.forEach(draw),
    frame() {
      // One picture in each frame, because each one takes a moment.
      const next = panels.find(({ map }) => map.view.dirty);
      if (!next) return;
      draw(next);
      next.map.view.dirty = false;
    },
  };
}
