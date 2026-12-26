// What the pages about language share: formulas with live numbers, text fields and small plots.

import { h } from "./ui.js";
import { colors } from "./view.js";

/** Colors for the words of a search, or for other things that come in a row. */
export const WORD_COLORS = ["s1", "s2", "s3", "word-4", "word-5"];

/** A color of the theme by its name, also for the ones that only these pages have. */
export const tone = (name) =>
  colors[name] ?? getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();

/** Makes a text safe to put between HTML tags. */
export const escape = (text) => text.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

/** A number with a fixed count of decimals and a real minus sign. */
export const fixed = (x, decimals = 2) =>
  (Number.isFinite(x) ? x.toFixed(decimals).replace(/^-(0\.?0*)$/, "$1") : x > 0 ? "∞" : x < 0 ? "-∞" : "?").replace("-", "−");

/** One thing above another, as HTML. The hidden sign is for screen readers and for copied text. */
export const fraction = (above, below) =>
  `<span class="fraction"><span>${above}</span><i> / </i><span>${below}</span></span>`;

/** A number of the picture inside of a formula, in the color of its thing. */
export const live = (text, color = "") => `<b${color ? ` style="color: var(--${color})"` : ""}>${text}</b>`;

/**
 * A formula in general, then with the numbers of the demo, and then its symbols in words.
 * `symbols` is a list of `[html, words]`. Returns a function that sets the line with the numbers.
 */
export function formula(root, general, symbols = []) {
  const numbers = h("div", { class: "formula live", "data-value": "formula" });
  const first = h("div", { class: "formula" });
  first.innerHTML = general;
  const list = h("dl", { class: "symbols" });
  for (const [symbol, words] of symbols) {
    const name = h("dt");
    name.innerHTML = symbol;
    list.append(h("div", {}, name, h("dd", {}, words)));
  }
  root.append(h("div", { class: "formulas" }, first, numbers, ...(symbols.length ? [list] : [])));
  let last = "";
  return (html) => {
    if (html !== last) numbers.innerHTML = last = html;
  };
}

/** A line to type in, with a label. `onInput` gets the text after each change. */
export function textField(root, label, value, onInput, { lines = 1, max = 400 } = {}) {
  const id = `text-${label.toLowerCase().replace(/\W+/g, "-")}`;
  const input = h(lines > 1 ? "textarea" : "input", {
    id, class: "text-field", maxlength: max, spellcheck: "false", autocomplete: "off",
    ...(lines > 1 ? { rows: lines } : { type: "text" }),
  });
  input.value = value;
  input.addEventListener("input", () => onInput(input.value));
  root.append(h("div", { class: "text-control" }, h("label", { for: id }, label), input));
  return input;
}

/** Buttons that fill a text field with an example. */
export function examples(root, list, onPick) {
  root.append(h("div", { class: "examples" }, h("span", {}, "Try:"),
    ...list.map((entry) => {
      const [name, text] = Array.isArray(entry) ? entry : [entry, entry];
      return h("button", { type: "button", onclick: () => onPick(text) }, name);
    })));
}

/**
 * A diagram in a part of a canvas. `box` is left, top, width and height in pixels, `x` and `y` are
 * the smallest and largest numbers.
 */
export class Plot {
  constructor(view, box, x, y) {
    const [left, top, width, height] = box;
    Object.assign(this, { view, c: view.context, left, top, width, height, x, y });
  }

  at(x, y) {
    const { left, top, width, height } = this;
    return [
      left + ((x - this.x[0]) / (this.x[1] - this.x[0])) * width,
      top + height - ((y - this.y[0]) / (this.y[1] - this.y[0])) * height,
    ];
  }

  /** The numbers at a place in the canvas, inside of the diagram. */
  from(px, py) {
    const inside = (t) => Math.max(0, Math.min(1, t));
    return [
      this.x[0] + inside((px - this.left) / this.width) * (this.x[1] - this.x[0]),
      this.y[0] + inside((this.top + this.height - py) / this.height) * (this.y[1] - this.y[0]),
    ];
  }

  /** Axes with their names and some numbers. */
  axes(nameX, nameY, ticksX, ticksY) {
    const { c } = this;
    c.font = "12px system-ui, sans-serif";
    c.lineWidth = 1;
    c.strokeStyle = colors.line;
    c.fillStyle = colors.muted;
    for (const y of ticksY) {
      const [px, py] = this.at(this.x[0], y);
      c.beginPath();
      c.moveTo(px, py);
      c.lineTo(px + this.width, py);
      c.stroke();
      c.textAlign = "right";
      c.fillText(String(y), px - 6, py + 4);
    }
    c.textAlign = "center";
    for (const x of ticksX) c.fillText(String(x), this.at(x, 0)[0], this.top + this.height + 16);
    c.fillText(nameX, this.left + this.width / 2, this.top + this.height + 33);
    c.textAlign = "left";
    c.fillText(nameY, this.left - 4, this.top - 8);
  }

  /** A curve through the points `f(x)`, or straight through a list of points. */
  curve(points, color, width = 2.5, dash = []) {
    const { c } = this;
    c.save();
    c.beginPath();
    c.rect(this.left, this.top - 2, this.width, this.height + 4);
    c.clip();
    c.beginPath();
    points.forEach(([x, y], i) => c[i ? "lineTo" : "moveTo"](...this.at(x, y)));
    c.strokeStyle = color;
    c.lineWidth = width;
    c.lineJoin = "round";
    c.setLineDash(dash);
    c.stroke();
    c.restore();
  }

  /** A dot, with thin lines to both axes. */
  dot(x, y, color, { lines = true, radius = 7 } = {}) {
    const { c } = this;
    const [px, py] = this.at(x, y);
    if (lines) {
      c.beginPath();
      c.moveTo(px, this.top + this.height);
      c.lineTo(px, py);
      c.lineTo(this.left, py);
      c.strokeStyle = colors.muted;
      c.lineWidth = 1;
      c.setLineDash([4, 4]);
      c.stroke();
      c.setLineDash([]);
    }
    c.beginPath();
    c.arc(px, py, radius, 0, 7);
    c.fillStyle = color;
    c.strokeStyle = colors.stage;
    c.lineWidth = 3;
    c.stroke();
    c.fill();
  }
}

/** Writes on a canvas with a thin edge in the background color, so that it is readable everywhere. */
export function write(c, text, x, y, { color = colors.ink, align = "left", font = "600 13px system-ui, sans-serif", edge = true } = {}) {
  c.font = font;
  c.textAlign = align;
  if (edge) {
    c.lineWidth = 4;
    c.lineJoin = "round";
    c.strokeStyle = colors.stage;
    c.strokeText(text, x, y);
  }
  c.fillStyle = color;
  c.fillText(text, x, y);
}

/** A rectangle with round corners. */
export function block(c, x, y, width, height, { fill, stroke, radius = 3, line = 1.5 } = {}) {
  c.beginPath();
  c.roundRect(x, y, width, height, Math.min(radius, width / 2, height / 2));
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

/**
 * A table of numbers as colored cells. `value(row, column)` gives a number, `-Infinity` for a closed
 * cell, or `undefined` for a cell that is still empty.
 */
export function numberTable(c, { x, y, cell: [w, h], rows, columns, value, color, decimals = 1, title }) {
  if (title) write(c, title, x, y - 8, { edge: false, color: colors.muted, font: "600 12px system-ui, sans-serif" });
  for (let i = 0; i < rows; i++) {
    for (let j = 0; j < columns; j++) {
      const number = value(i, j);
      const known = Number.isFinite(number);
      const fill = known ? color(number) : colors.stage;
      block(c, x + j * w, y + i * h, w - 2, h - 2, { fill, stroke: known ? undefined : colors.line, line: 1 });
      if (number === undefined) continue;
      const text = known ? fixed(number, decimals) : "−∞";
      const size = Math.min(13, (w - 6) / (text.length * 0.56), h * 0.6);
      write(c, text, x + (j + 0.5) * w - 1, y + (i + 0.5) * h + size * 0.35 - 1, {
        align: "center", edge: false, color: known ? readable(fill) : colors.muted, font: `${size}px system-ui, sans-serif`,
      });
    }
  }
}

/** Calls `move(x, y, first)` with pixels of the canvas while the pointer is down on it. */
export function onDrag(canvas, move) {
  let down = false;
  const go = (e, first) => {
    const box = canvas.getBoundingClientRect();
    return move(e.clientX - box.left, e.clientY - box.top, first);
  };
  canvas.addEventListener("pointerdown", (e) => {
    down = go(e, true) !== false;
    if (down) canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => down && go(e, false));
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (down = false));
}

/** What a piece of bytes looks like: its letters, or numbers in base 16 if it is only a part of one. */
export function pieceText(bytes) {
  try {
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes).replaceAll(" ", "␣").replaceAll("\n", "↵");
  } catch {
    return [...bytes].map((byte) => byte.toString(16).toUpperCase().padStart(2, "0")).join(" ");
  }
}

/** Puts boxes with the given widths into lines. Returns the left side and the line of each box. */
export function flow(widths, width, gap) {
  let [x, line] = [0, 0];
  const places = widths.map((w) => {
    if (x > 0 && x + w > width) [x, line] = [0, line + 1];
    const place = [x, line];
    x += w + gap;
    return place;
  });
  return { places, lines: line + 1 };
}

/** Black or white, whichever is easier to read on a color like `#336699`. */
export function readable(hex) {
  const n = parseInt(hex.slice(1), 16);
  const light = 0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255);
  return light > 150 ? "#111418" : "#ffffff";
}
