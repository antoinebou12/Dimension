// A large map that fills itself.

import { View, colors, mix } from "../view.js";
import { SETS, TileSheet } from "../tiles.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS] = [48, 30];
const KINDS = ["land", "village", "rivers", "coast"].map((id) => [id, SETS[id].name]);
/** So many dead ends are enough to see that a search does not get anywhere. */
const HOPELESS = 20000;
const BUDGET = 5;

export function mount(root, { TileMap, tileEdges }) {
  const kind = choice(root, "Tiles", KINDS, "land", () => begin());
  const canvas = stage(root, "A map of 48 by 30 places that fills itself with tiles. The stronger the color of a free place, the fewer tiles are still possible there", "photo");
  const say = caption(root);
  const bar = controls(root);
  const speed = bar.slider("Speed", { min: 1, max: 40, value: 8, format: (v) => `${60 * v} choices per second` });
  const order = bar.select("Next place", [["least", "The one with the least choice"], ["any", "Any place"]], "least", () => begin());
  bar.button("New map", () => {
    seed += 1;
    begin();
  });
  const numbers = readouts(root, { done: "Decided places", choices: "Choices", ends: "Dead ends", starts: "New starts" });

  const view = new View(canvas, { flat: true });
  let sheet = null;
  let map = null;
  let seed = 1;
  let running = true;
  let dirty = true;

  function begin() {
    map?.free();
    sheet = new TileSheet(tileEdges, kind.value, 32);
    map = new TileMap(kind.value, COLUMNS, ROWS, seed, order.value === "any");
    running = dirty = true;
  }

  /** Takes the steps of this frame. The search in any order gets more, or its failure takes minutes. */
  function advance() {
    const end = performance.now() + BUDGET;
    const [choices] = map.counts();
    const goal = choices + speed.value;
    let full = false;
    while (!full && map.counts()[0] < goal && performance.now() < end) full = map.run(1);
    while (!full && map.counts()[1] > 30 && performance.now() < end) full = map.run(50);
    running = !full && map.counts()[1] < HOPELESS;
    dirty = true;
    return full;
  }

  function draw() {
    const tiles = map.tiles();
    const c = view.context;
    const cell = Math.min(view.width / COLUMNS, view.height / ROWS);
    view.clear();
    let done = 0;
    tiles.forEach((tile, i) => {
      const [x, y] = [(i % COLUMNS) * cell, Math.floor(i / COLUMNS) * cell];
      if (tile >= 0) {
        sheet.draw(c, tile, x, y, cell + 0.6);
        done += 1;
      } else {
        // From the color of the stage for all tiles to a strong color for only two.
        const free = Math.log(-tile) / Math.log(sheet.pictures.length);
        c.fillStyle = tile === 0 ? colors.bad : mix(colors["seq-1"], colors.stage, Math.min(1, free));
        c.fillRect(x, y, cell + 0.6, cell + 0.6);
      }
    });
    const [choices, ends, starts] = map.counts();
    numbers.set({ done: `${done} of ${tiles.length}`, choices: choices.toLocaleString("en"), ends: ends.toLocaleString("en"), starts });
    if (done === tiles.length) {
      say(ends
        ? `Done, after ${ends.toLocaleString("en")} dead ends.`
        : `Done without a single dead end. ${choices} choices were enough for ${tiles.length} places, because the others followed from their neighbors.`);
    } else if (!running) {
      say("This does not lead anywhere. Some hole between the finished parts cannot be filled, and the search only changes its last choices, not the ones that caused the hole.");
    } else {
      say(order.value === "any"
        ? "Any free place may be next. Finished parts grow everywhere, and in the end they have to fit together."
        : "The next place is always the one with the least choice, so the map grows outwards from its first tile.");
    }
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (running) advance();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
