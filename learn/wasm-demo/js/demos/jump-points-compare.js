// The same maps with single steps and with jumps.

import { View } from "../view.js";
import { choice, stage } from "../ui.js";
import { groups } from "../flat.js";
import { MAPS, drawMaps } from "../grid-map.js";

export function mount(root, { jumpSearch }) {
  const place = choice(root, "Map", ["trap", "walls", "rocks"].map((id) => [id, MAPS[id][0]]), "trap", () => (dirty = true));
  const canvas = stage(root, "The same map twice, with all places that came out of the list", "low");
  if (root.clientWidth < 560) canvas.style.height = "28rem";
  const view = new View(canvas, { flat: true });
  let dirty = true;

  function draw() {
    const [, picture, start, goal] = MAPS[place.value];
    const costs = [...picture.replaceAll("\n", "")].map((letter) => (letter === "#" ? Infinity : 1));
    drawMaps(view, [["A*", false], ["Jump points", true]].map(([name, jumps]) => {
      const found = jumpSearch(picture, start, goal, jumps);
      const visits = groups(found.stops(), 2).map(([cell]) => cell);
      const search = { start, goal, costs, visits, path: Array.from(found.path()), text: `${name}: ${visits.length} places, cost ${found.cost.toFixed(1)}` };
      found.free();
      return search;
    }));
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
