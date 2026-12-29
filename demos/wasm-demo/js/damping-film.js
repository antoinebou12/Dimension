// Copies of one sheet of jelly that only differ in what calms them. `DampingFilm` in Rust computes the
// pictures and keeps them, so the time may also go backward.

import { groups } from "./fields.js";
import { fade } from "./view.js";

const PICTURES = 60;

export class Copies {
  films = [];

  constructor(DampingFilm, kinds) {
    Object.assign(this, { DampingFilm, kinds });
  }

  /** All copies start again with the same motion. */
  start({ stiffness, strength, waves, size, flight, spin }) {
    this.films.forEach((film) => film.free());
    this.films = this.kinds.map((kind) => new this.DampingFilm(kind, stiffness, strength, waves, size, flight, spin));
  }

  /** The state of each copy at a time, and `past` with its states from the start until then. */
  at(time) {
    const picture = Math.round(time * PICTURES);
    return this.films.map((film) => {
      const past = groups(film.numbers(picture), 6).map(([center, speed, motion, energy, spin, angle], i) => ({ time: i / PICTURES, center, speed, motion, energy, spin, angle }));
      return { ...past[picture], past, places: film.places(picture), columns: film.columns };
    });
  }

  /** The part of the speed that the drag takes away in each second. */
  get rate() {
    return this.films[0].rate;
  }
}

/** Draws a sheet, moved by [dx, dy]: its rows and columns, and a stronger line around it. */
export function drawSheet(view, { places, columns }, [dx, dy], color) {
  const at = (i) => view.project([places[2 * i] + dx, places[2 * i + 1] + dy, 0]);
  const rows = places.length / 2 / columns;
  const row = (r) => Array.from({ length: columns }, (_, c) => at(r * columns + c));
  const column = (c) => Array.from({ length: rows }, (_, r) => at(r * columns + c));
  const inside = [];
  for (let r = 1; r < rows - 1; r++) inside.push(row(r));
  for (let c = 1; c < columns - 1; c++) inside.push(column(c));
  const edge = [...row(0), ...column(columns - 1), ...row(rows - 1).reverse(), ...column(0).reverse()];
  view.push(0, (c) => {
    const trace = (points) => points.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
    c.lineJoin = "round";
    c.beginPath();
    trace(edge);
    c.closePath();
    c.fillStyle = fade(color, 0.16);
    c.fill();
    c.strokeStyle = color;
    c.lineWidth = 2;
    c.stroke();
    c.beginPath();
    inside.forEach(trace);
    c.strokeStyle = fade(color, 0.45);
    c.lineWidth = 1;
    c.stroke();
  });
}
