// The games of the page about minimax, and the triangle of all mixes of three actions.

import { colors, mix } from "./view.js";
import { label } from "./plot.js";
import { table } from "./fields.js";
import { Pixels } from "./pixels.js";

const HANDS = ["Rock", "Paper", "Scissors"];

/** What the row player gets. The column player pays it. */
export const GAMES = {
  double: { name: "Rock counts double", rows: HANDS, columns: HANDS, payoffs: [0, -1, 2, 1, 0, -1, -2, 1, 0] },
  hands: { name: "Rock paper scissors", rows: HANDS, columns: HANDS, payoffs: [0, -1, 1, 1, 0, -1, -1, 1, 0] },
  kick: { name: "Penalty kick", rows: ["Left", "Middle", "Right"], columns: ["Left", "Middle", "Right"], payoffs: [5, 9, 9, 9, 1, 9, 8, 9, 4] },
  sure: { name: "One sure answer", rows: ["A", "B", "C"], columns: ["X", "Y", "Z"], payoffs: [4, 1, 7, 3, 2, 5, 6, 0, 1] },
};
export const gameOptions = Object.entries(GAMES).map(([id, { name }]) => [id, name]);

/** A name inside a sentence. Single letters stay large. */
export const inText = (name) => (name.length > 1 ? name.toLowerCase() : name);

export const percents = (parts) => Array.from(parts, (part) => `${Math.round(100 * part)}%`).join(", ");
export const signed = (v, places = 2) => (Math.abs(v) < 0.5 * 10 ** -places ? "0" : `${v < 0 ? "−" : "+"}${Math.abs(v).toFixed(places)}`);

const SIZE = 300;
const BANDS = 14;

/** Every point of the triangle is a mix. The corners are the three actions. */
export class Triangle {
  constructor(view, minimaxTriangle) {
    Object.assign(this, { view, minimaxTriangle, known: "" });
  }

  get frame() {
    const { width, height } = this.view;
    // Room for the names of the corners. The sides are equal.
    const side = Math.min(width - 70, (height - 78) / 0.866);
    return { side, left: (width - side) / 2, top: 36, tall: 0.866 * side };
  }

  /** Pixels of a mix. */
  at([first, , third]) {
    const { side, left, top, tall } = this.frame;
    return [left + side * (third + 0.5 * first), top + tall * (1 - first)];
  }

  /** The mix at a point, moved into the triangle. */
  mix([x, y]) {
    const { side, left, top, tall } = this.frame;
    const first = Math.max(0, Math.min(1, 1 - (y - top) / tall));
    const third = Math.max(0, Math.min(1 - first, (x - left) / side - 0.5 * first));
    return [first, 1 - first - third, third];
  }

  /** A handle for `draggable`. `move` gets the new mix. */
  handle(mix, move, reach = 60) {
    const { view } = this;
    const [x, y] = this.at(mix);
    return {
      at: [(x - view.width / 2) / view.scale, (view.height / 2 - y) / view.scale, 0],
      reach,
      move: ([a, b]) => move(this.mix([view.width / 2 + a * view.scale, view.height / 2 - b * view.scale])),
    };
  }

  /** Colors for what each mix guarantees, with the names of the actions at the corners. */
  draw(payoffs, names) {
    const { view } = this;
    const c = view.context;
    const key = [...payoffs, colors.stage].join();
    if (key !== this.known) {
      this.known = key;
      const values = this.minimaxTriangle(Float64Array.from(payoffs), 3, SIZE);
      let [low, high] = [Infinity, -Infinity];
      for (const v of values) {
        if (v < low) low = v;
        if (v > high) high = v;
      }
      const palette = table(mix(colors.stage, colors.s3, 0.04), mix(colors.stage, colors.s3, 0.3), mix(colors.stage, colors.s3, 0.85));
      this.pixels = new Pixels(SIZE, SIZE);
      const { data } = this.pixels.image;
      values.forEach((v, i) => {
        const band = Math.min(BANDS - 1, Math.floor(((v - low) / (high - low || 1)) * BANDS)) / (BANDS - 1);
        const slot = 3 * Math.round(255 * band);
        for (let k = 0; k < 3; k++) data[4 * i + k] = palette[slot + k];
        data[4 * i + 3] = Number.isNaN(v) ? 0 : 255;
      });
      this.pixels.context.putImageData(this.pixels.image, 0, 0);
    }
    const { side, left, top, tall } = this.frame;
    this.pixels.draw(c, left, top, side, tall, { smooth: true });
    c.beginPath();
    c.moveTo(left + side / 2, top);
    c.lineTo(left, top + tall);
    c.lineTo(left + side, top + tall);
    c.closePath();
    c.strokeStyle = colors.muted;
    c.lineWidth = 1.5;
    c.lineJoin = "round";
    c.stroke();
    label(c, left + side / 2, top - 12, names[0], { align: "center" });
    label(c, left - 24, top + tall + 22, names[1]);
    label(c, left + side + 24, top + tall + 22, names[2], { align: "right" });
  }

  dot(mix, radius, color) {
    const { context: c } = this.view;
    c.beginPath();
    c.arc(...this.at(mix), radius, 0, 7);
    c.strokeStyle = colors.stage;
    c.lineWidth = 3;
    c.stroke();
    c.fillStyle = color;
    c.fill();
  }

  /** A star for the best mix. */
  star(mix, color) {
    const { context: c } = this.view;
    const [x, y] = this.at(mix);
    c.beginPath();
    for (let i = 0; i < 10; i++) {
      const [angle, radius] = [(i * Math.PI) / 5 - Math.PI / 2, i % 2 ? 4.5 : 11];
      c.lineTo(x + radius * Math.cos(angle), y + radius * Math.sin(angle));
    }
    c.closePath();
    c.lineJoin = "round";
    c.strokeStyle = colors.stage;
    c.lineWidth = 3;
    c.stroke();
    c.fillStyle = color;
    c.fill();
  }

  path(mixes, color, width) {
    const { context: c } = this.view;
    c.beginPath();
    mixes.forEach((mix, i) => (i ? c.lineTo(...this.at(mix)) : c.moveTo(...this.at(mix))));
    c.strokeStyle = color;
    c.lineWidth = width;
    c.lineJoin = c.lineCap = "round";
    c.stroke();
  }
}
