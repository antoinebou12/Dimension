// The same map four times, with four searches.

import { View, colors } from "../view.js";
import { choice, digits, stage } from "../ui.js";
import { label } from "../plot.js";
import { MAPS } from "../grid-map.js";
import { METHODS, drawWay, findWay } from "../angle-map.js";

export function mount(root, { AngleMap }) {
  const place = choice(root, "Map", ["trap", "rocks", "walls"].map((id) => [id, MAPS[id][0]]), "rocks", () => load());
  const canvas = stage(root, "Four maps with the spots that each search reached, and the way that it found", "tall");
  if (root.clientWidth < 560) canvas.style.height = "56rem";
  const view = new View(canvas, { flat: true });
  let searches = [];
  let dirty = true;

  function load() {
    const map = new AngleMap(MAPS[place.value][1]);
    searches = METHODS.map(([method, name]) => ({ name, ...findWay(map, [3, 9], [27, 8], method) }));
    map.free();
    dirty = true;
  }

  function draw() {
    const [width, height] = searches[0].size;
    const columns = view.width > 560 ? 2 : 1;
    const rows = 4 / columns;
    const side = Math.min((view.width / columns - 16) / width, (view.height / rows - 34) / height);
    const best = Math.min(...searches.map((search) => search.length));
    view.clear();
    searches.forEach((search, i) => {
      const x = ((i % columns) + 0.5) * (view.width / columns) - (side * width) / 2;
      const y = Math.floor(i / columns) * (view.height / rows) + 8;
      drawWay(view.context, { x, y, side }, search);
      const worse = search.length > best + 1e-9;
      label(view.context, x, y + side * height + 18, `${search.name}: length ${digits(search.length, 4)}, ${search.reads} checks`, { color: worse ? colors.bad : colors.ink });
    });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
