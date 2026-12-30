// A landscape from above for the pages about searches: its colors, the lowest points, a way through
// it, and places that you can drag.

import { colors, draggable, fade } from "./view.js";
import { Ground } from "./ground.js";
import { groups, strokePath } from "./fields.js";
import { LANDS, Relief } from "./relief.js";
import { note } from "./bowl.js";

/** What each landscape shows, and a start from which something happens. */
export const PLACES = {
  banana: { ...LANDS.banana, start: [-1.2, 1] },
  rosenbrock: { name: "Rosenbrock's valley", target: [0, 1, 0], fit: [2, 1.45], start: [-1.2, 1] },
  four: { ...LANDS.four, start: [0.6, -1.2] },
  hills: { ...LANDS.hills, start: [-0.1, 0.3] },
  pass: { name: "A pass", target: [0, 0, 0], fit: [2.1, 1.35], start: [0.25, 0.9] },
  trap: { name: "A trap", target: [0.35, 0.05, 0], fit: [0.95, 1.15], start: [0, 0] },
};
export const placeOptions = (...names) => names.map((name) => [name, PLACES[name].name]);

/** A number with a real minus sign. */
export const signed = (digits) => (v) => v.toFixed(digits).replace("-", "−");

export class SearchMap {
  constructor(root, { landscapePicture, landscapeShades, landscapeValleys }, label, className = "tall") {
    this.view = new Ground(root, label, { className });
    this.relief = new Relief(this.view, landscapePicture, { landscapeShades });
    this.landscapeValleys = landscapeValleys;
  }

  show(name) {
    this.name = name;
    this.relief.show(name, 1, PLACES[name]);
    this.valleys = groups(this.landscapeValleys(name), 2);
  }

  /** Clears the picture and draws the ground with a cross on each lowest point. */
  ground() {
    this.view.clear();
    this.relief.draw();
    this.valleys.forEach((place) => this.cross(place));
    // Names on all of them would hide the ground.
    if (this.valleys.length === 1) note(this.view, [...this.valleys[0], 0], "Lowest point", { dx: 11, dy: 19, lift: 8 });
  }

  cross([x, y], size = 5) {
    const [a, b] = this.view.project([x, y, 0]);
    this.view.push(3, (c) => {
      c.beginPath();
      c.moveTo(a - size, b - size);
      c.lineTo(a + size, b + size);
      c.moveTo(a - size, b + size);
      c.lineTo(a + size, b - size);
      c.lineCap = "round";
      for (const [color, width] of [[colors.stage, 6], [colors.ink, 2.5]]) {
        c.strokeStyle = color;
        c.lineWidth = width;
        c.stroke();
      }
    });
  }

  /** The way that was walked until `now`, and faintly the rest of it. */
  way(points, now, color = colors.ink) {
    const { view } = this;
    strokePath(view, points.slice(now), fade(color, 0.25), 1.5, { lift: 2 });
    strokePath(view, points.slice(0, now + 1), color, 2.5, { lift: 4 });
    points.slice(1, now).forEach((p) => view.dot([...p, 0], 3, color, { lift: 5 }));
  }

  /** Calls `move(place, i)` when somebody drags number `i` of the `places()`. */
  drag(places, move) {
    draggable(this.view, () => places().map((place, i) => ({ at: [...place, 0], move: (to) => move(this.relief.inside(to), i) })));
  }

  distance([x, y]) {
    return Math.min(...this.valleys.map(([a, b]) => Math.hypot(x - a, y - b)));
  }
}
