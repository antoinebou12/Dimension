// The same map four times, with four ways to choose the next place.

import { View } from "../view.js";
import { choice, digits, stage } from "../ui.js";
import { MAPS, drawMaps } from "../grid-map.js";

const RULES = [["Dijkstra", 1, 0], ["A*", 1, 1], ["Guess counts double", 1, 2], ["Only the guess", 0, 1]];

export function mount(root, { AstarMap }) {
  const place = choice(root, "Map", Object.entries(MAPS).map(([id, [name]]) => [id, name]), "mud", () => (dirty = true));
  const canvas = stage(root, "Four maps with the places that each rule looked at, and the way that it found", "tall");
  if (root.clientWidth < 560) canvas.style.height = "56rem";
  const view = new View(canvas, { flat: true });
  let dirty = true;

  function draw() {
    const [, picture, start, goal] = MAPS[place.value];
    const map = new AstarMap(picture);
    const searches = RULES.map(([name, walked, guessed]) => {
      map.search(start, goal, walked, guessed, "streets", false);
      const flat = map.visits();
      return { name, start, goal, costs: map.costs(), visits: Array.from({ length: flat.length / 3 }, (_, i) => flat[3 * i]), path: Array.from(map.path()), cost: map.cost };
    });
    map.free();
    const best = searches[0].cost;
    for (const search of searches) {
      search.worse = search.cost > best + 1e-9;
      search.text = `${search.name}: ${search.visits.length} places, cost ${digits(search.cost)}`;
    }
    drawMaps(view, searches);
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
