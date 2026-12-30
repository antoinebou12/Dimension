// The ground that the searches of this page walk on, from mathlib, as a map or in 3D.

import { LANDS } from "../../demos/js/relief.js";
import { SearchMap } from "../../demos/js/search-map.js";

export const PLACES = {
  bowl: { name: "Stretched bowl", target: [0, 0, 0], fit: [2.6, 1.9], valleys: [[0, 0]] },
  banana: { ...LANDS.banana, valleys: [[1, 1]] },
  hills: { ...LANDS.hills, valleys: [] },
  four: { ...LANDS.four, valleys: [] },
  eggs: { name: "Egg box", target: [0, 0, 0], fit: [4.8, 3.5], valleys: [] },
};
export const landOptions = (...names) => names.map((name) => [name, PLACES[name].name]);

export class Land extends SearchMap {
  constructor(root, lib, label, className) {
    super(root, { landscapePicture: (key, narrow, ...picture) => this.land.picture(...picture) }, label, className);
    this.lib = lib;
  }

  /** `bowl` gives the stretch, the angle and the lowest place of a bowl. */
  show(name, bowl) {
    const place = PLACES[name];
    this.land?.free();
    this.land = bowl ? this.lib.WasmLandscape.bowl(...bowl) : new this.lib.WasmLandscape(name);
    this.valleys = bowl ? [bowl.slice(2)] : place.valleys;
    const key = [name, ...(bowl ?? [])].join();
    if (this.name === name) {
      this.relief.name = key;
      this.view.dirty = true;
    } else {
      this.name = name;
      this.relief.show(key, 1, place);
    }
  }

  height([x, y]) {
    return this.land.at(x, y)[0];
  }

  /** A dot with a small text next to it. */
  mark(place, text, color, { radius = 7, dx = 11, dy = -9, lift = 9 } = {}) {
    this.view.dot([...place, 0], radius, color, { lift });
    if (text) this.view.text([...place, 0], text, { dx, dy, color });
  }
}
