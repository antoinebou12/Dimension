// Boxes and letters in the pixels of a canvas, and fields for text. For pages about data.

import { View, colors } from "./view.js";
import { h, stage } from "./ui.js";

const MONO = 'ui-monospace, "Cascadia Code", Menlo, monospace';

/** A canvas in pixels, with (0, 0) at the top left. `view.context` draws on it. */
export const sheet = (root, label, className) => new View(stage(root, label, className), { flat: true });

/** Gives a sheet the height that its content needs. */
export function setHeight(view, height) {
  const wanted = `${Math.round(height)}px`;
  if (view.canvas.style.height === wanted) return;
  view.canvas.style.height = wanted;
  view.resize();
}

export function box(c, x, y, width, height, { fill, stroke, line = 1.5, radius = 4 } = {}) {
  c.beginPath();
  c.roundRect(x, y, Math.max(0, width), Math.max(0, height), Math.min(radius, width / 2, height / 2));
  if (fill) {
    c.fillStyle = fill;
    c.fill();
  }
  if (stroke) {
    c.strokeStyle = stroke;
    c.lineWidth = line;
    c.stroke();
  }
}

/** Text with its middle at (x, y). `align` can move x to the left or right end. */
export function letters(c, text, x, y, { color = colors.ink, size = 13, align = "center", weight = 600, mono = false } = {}) {
  c.font = `${weight} ${size}px ${mono ? MONO : "system-ui, sans-serif"}`;
  c.textAlign = align;
  c.textBaseline = "middle";
  c.fillStyle = color;
  c.fillText(text, x, y + 0.06 * size);
  c.textBaseline = "alphabetic";
}

export function stroke(c, points, color, width = 1.5, { dash = [], arrow = false } = {}) {
  c.beginPath();
  points.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
  c.setLineDash(dash);
  c.strokeStyle = color;
  c.lineWidth = width;
  c.lineJoin = c.lineCap = "round";
  c.stroke();
  c.setLineDash([]);
  if (arrow) head(c, points.at(-2), points.at(-1), color);
}

/** The head of an arrow that points from `a` to `b`. */
export function head(c, a, b, color, size = 7) {
  const angle = Math.atan2(b[1] - a[1], b[0] - a[0]);
  const side = (turn) => [b[0] - size * Math.cos(angle + turn), b[1] - size * Math.sin(angle + turn)];
  c.beginPath();
  c.moveTo(...b);
  c.lineTo(...side(0.5));
  c.lineTo(...side(-0.5));
  c.closePath();
  c.fillStyle = color;
  c.fill();
}

/** Position of a pointer event on a sheet. */
export function pointer(view, event) {
  const area = view.canvas.getBoundingClientRect();
  return [event.clientX - area.left, event.clientY - area.top];
}

let counter = 0;

/** A field for text in a row of controls. With `rows`, it has several lines. */
export function field(bar, label, { value = "", rows, max = 60, size = 8, number = false, onInput, onEnter } = {}) {
  const id = `f${++counter}`;
  const input = h(rows ? "textarea" : "input", {
    id, rows, maxlength: max, size: rows ? null : size, spellcheck: "false", autocomplete: "off",
    inputmode: number ? "numeric" : null,
    oninput: () => onInput?.(input.value),
    onkeydown: (event) => {
      if (event.key !== "Enter" || rows) return;
      event.preventDefault();
      onEnter?.(input.value);
    },
  });
  input.value = value;
  bar.row.append(h("div", { class: rows ? "control wide" : "control" }, h("label", { for: id }, label), input));
  return input;
}

const encoder = new TextEncoder();
export const bytesOf = (text) => encoder.encode(text);

/** One sign for a byte, also if it is not a letter. */
export function sign(byte) {
  if (byte === 10) return "↵";
  if (byte === 32) return "␣";
  return byte > 32 && byte < 127 ? String.fromCharCode(byte) : "·";
}

/** Splits a flat array into groups of `size` numbers. */
export const groups = (flat, size) =>
  Array.from({ length: flat.length / size }, (_, i) => Array.from(flat.subarray(size * i, size * (i + 1))));

/** Calls `work(i)` for one i after the other, as long as a frame has time. Returns whether it did something. */
export class Queue {
  constructor(milliseconds = 8) {
    this.limit = milliseconds;
    this.start(0);
  }
  start(count, work = () => {}) {
    Object.assign(this, { count, work, next: 0 });
  }
  get done() {
    return this.next >= this.count;
  }
  run() {
    if (this.done) return false;
    const end = performance.now() + this.limit;
    do this.work(this.next++);
    while (!this.done && performance.now() < end);
    return true;
  }
}

/**
 * Time of `run(times)` in nanoseconds for one time. It repeats short work until the clock can see it,
 * and takes the fastest of a few tries, because other programs can only make it slower. The first
 * tries also give the browser time to compile the code well.
 */
export function nanoseconds(run, tries = 4) {
  let times = 1;
  let best = Infinity;
  while (tries > 0) {
    const start = performance.now();
    run(times);
    const spent = performance.now() - start;
    if (spent < 0.8) {
      times *= spent > 0.1 ? Math.ceil(1.2 / spent) : 8;
      continue;
    }
    best = Math.min(best, (1e6 * spent) / times);
    tries--;
    if (spent > 4) tries--;
  }
  return best;
}
