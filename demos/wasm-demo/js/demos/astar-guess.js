// Diagonal steps are allowed. One guess is too short, one is right, and one is too long.

import { View } from "../view.js";
import { digits, stage } from "../ui.js";
import { WIDTH, drawMaps } from "../grid-map.js";

const GUESSES = [["No guess", "straight", 0], ["Straight line", "straight", 1], ["With diagonals", "diagonals", 1], ["Only along streets", "streets", 1]];

export function mount(root, { AstarMap }) {
  const canvas = stage(root, "The same map with four guesses. The last one leads to a longer way.", "tall");
  if (root.clientWidth < 560) canvas.style.height = "56rem";
  const view = new View(canvas, { flat: true });
  // A long wall with its nearer end at the top.
  const rows = Array.from({ length: 17 }, (_, y) => Array.from({ length: WIDTH }, (_, x) => {
    const wall = (x === 14 && y > 2 && y < 15) || (y === 14 && x > 8 && x < 15);
    return wall ? "#" : ".";
  }).join(""));
  const [start, goal] = [9 * WIDTH + 4, 9 * WIDTH + 25];
  let dirty = true;

  function draw() {
    const map = new AstarMap(rows.join("\n"));
    const searches = GUESSES.map(([name, guess, weight]) => {
      map.search(start, goal, 1, weight, guess, true);
      const flat = map.visits();
      return { name, start, goal, costs: map.costs(), visits: Array.from({ length: flat.length / 3 }, (_, i) => flat[3 * i]), path: Array.from(map.path()), cost: map.cost };
    });
    map.free();
    for (const search of searches) {
      search.worse = search.cost > searches[0].cost + 1e-9;
      search.text = `${search.name}: ${search.visits.length} places, cost ${digits(search.cost, 4)}`;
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
