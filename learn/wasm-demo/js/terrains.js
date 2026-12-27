// The terrains of algorithms::optimization::terrain as maps, for the pages that compare searches.

import { colors } from "./view.js";
import { Relief } from "./relief.js";

/** Names, and what is hard about each terrain. */
export const TERRAINS = {
  bowl: { name: "Bowl", about: "one round valley, and every step down leads to the lowest point" },
  canyon: { name: "Canyon", about: "a narrow valley that runs diagonally, so both numbers have to change together" },
  banana: { name: "Banana", about: "a bent valley with an almost flat floor" },
  eggs: { name: "Egg box", about: "a bowl full of dips, and each one is a dead end" },
  decoy: { name: "Decoy", about: "many deep dips, and the second best is far away from the best" },
  needle: { name: "Needle", about: "flat everywhere except for one small hole, so no height tells where to go" },
};
export const terrainOptions = (...names) => names.map((name) => [name, TERRAINS[name].name]);

/** A square map of one terrain. */
export class TerrainMap {
  constructor(view, { terrainFacts, terrainPicture }) {
    this.view = view;
    this.facts = terrainFacts;
    this.relief = new Relief(view, (name, _, ...picture) => terrainPicture(name, ...picture));
  }

  show(name) {
    const [half, x, y, goal] = this.facts(name);
    Object.assign(this, { half, lowest: [x, y], goal });
    this.relief.show(name, 1, { target: [0, 0, 0], fit: [half, half] });
  }

  /** The terrain and a cross at its lowest point. */
  draw() {
    this.relief.draw();
    const [x, y] = this.view.project([...this.lowest, 0]);
    this.view.push(2, (c) => {
      for (const [color, width] of [[colors.stage, 6], [colors.s3, 2.5]]) {
        c.beginPath();
        for (const side of [-1, 1]) {
          c.moveTo(x - 6, y - 6 * side);
          c.lineTo(x + 6, y + 6 * side);
        }
        c.strokeStyle = color;
        c.lineWidth = width;
        c.lineCap = "round";
        c.stroke();
      }
    });
  }
}
