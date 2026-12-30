// The barrier alone: how its weight moves the cheapest place, and the path that it draws.

import { colors } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { note } from "../bowl.js";
import { REGIONS, RegionMap, degrees, radians } from "../region-map.js";
import { caption, choice, controls, digits, readouts } from "../ui.js";

/** Weights from 10 down to 0.0001, by powers of ten. */
const [LARGE, SMALL] = [1, -4];
const PIECES = 90;
const WALLS = { corners: 6, round: 3 };

export function mount(root, { Region }) {
  const kind = choice(root, "Region", REGIONS.filter(([id]) => id !== "many"), "corners", () => change());
  const map = new RegionMap(root, "A region between walls. The colors show the cost together with the barrier, and a dot shows where both together are lowest");
  const say = caption(root);
  const row = controls(root);
  const power = row.slider("Weight of the barrier", { min: SMALL, max: LARGE, step: 0.05, value: 0, format: (v) => digits(10 ** v, 2) }, () => move());
  const turn = row.slider("Direction where it gets cheaper", { min: 0, max: 359, value: 28, format: (v) => `${v}°` }, () => change());
  row.button("Let the weight go to zero", () => {
    power.value = LARGE;
    falling = true;
    move();
  });
  const out = readouts(root, { place: "Lowest place", above: "Cost above the best one", bound: "Weight × number of walls" });

  let region = null;
  let path = [];
  let place = [0, 0];
  let falling = false;
  const weights = Float64Array.from({ length: PIECES + 1 }, (_, i) => 10 ** (LARGE + ((SMALL - LARGE) * i) / PIECES));

  function change() {
    region?.free();
    region = new Region(kind.value, 6, radians(turn.value));
    map.show(region, radians(turn.value));
    path = groups(region.path(weights), 2);
    move();
  }

  function move() {
    if (!region) return;
    const weight = 10 ** power.value;
    // From the middle in some steps, because each place is found from the one before.
    const near = Array.from(weights).filter((w) => w > weight);
    place = groups(region.path(Float64Array.from([...near, weight])), 2).at(-1);
    const best = region.best();
    const way = [Math.cos(radians(turn.value)), Math.sin(radians(turn.value))];
    const above = way[0] * (best[0] - place[0]) + way[1] * (best[1] - place[1]);
    const show = (v) => v.toFixed(2).replace("-", "−");
    out.set({ place: `${show(place[0])}, ${show(place[1])}`, above: digits(Math.max(0, above), 2), bound: digits(weight * WALLS[kind.value], 2) });
    say(weight > 1.5 ? "A strong barrier hides the cost. The lowest place is far from all walls."
      : weight > 0.03 ? "The cost pulls the lowest place to the good side, and the barrier pushes it back from the walls."
      : "The barrier is weak now. Only close to a wall, it still gets as high as you like. The lowest place is almost the best one.");
    map.view.dirty = true;
  }

  function draw() {
    const { view } = map;
    map.ground(10 ** power.value);
    strokePath(view, path, colors.s1, 2.5, { lift: 1, dash: [2, 6] });
    map.star();
    const middle = path[Math.floor(path.length * 0.3)];
    if (Math.hypot(middle[0] - place[0], middle[1] - place[1]) * view.scale > 60) note(view, [...middle, 0], "Central path", { dx: 8, dy: 22, color: colors.s1 });
    view.dot([...place, 0], 9, colors.s1, { lift: 15 });
    view.flush();
  }

  map.drag((angle) => {
    turn.value = degrees(angle);
    change();
  });
  change();
  return {
    redraw: draw,
    frame(dt) {
      if (falling) {
        power.value = Math.max(SMALL, power.value - 1.6 * dt);
        falling = power.value > SMALL;
        move();
      }
      if (map.view.dirty) draw();
      map.view.dirty = false;
    },
  };
}
