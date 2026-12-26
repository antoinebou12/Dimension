// What the pages about networks and distributed systems share: text fields, bytes, and boxes on a
// canvas in the pixels of the page.

import { colors } from "./view.js";
import { h } from "./ui.js";

let counter = 0;

/** A text field in a row of controls. `value` reads it and `fail` marks it as wrong. */
export function field(bar, label, value, onChange, { wide = false, max = 60 } = {}) {
  const id = `t${++counter}`;
  const input = h("input", { id, type: "text", class: wide ? "wide" : "", value, maxlength: max, spellcheck: "false", autocomplete: "off" });
  input.addEventListener("input", () => onChange(input.value));
  bar.row.append(h("div", { class: "control" }, h("label", { for: id }, label), input));
  return {
    input,
    get value() {
      return input.value;
    },
    set value(text) {
      input.value = text;
    },
    fail(wrong) {
      input.setAttribute("aria-invalid", String(wrong));
    },
  };
}

/** A line for the message about a wrong input. It keeps its place, so that nothing jumps. */
export function problem(root) {
  const line = h("p", { class: "problem", role: "status" });
  root.append(line);
  return (text) => (line.textContent = text);
}

export const hexByte = (byte) => byte.toString(16).padStart(2, "0");
export const hexWord = (word) => word.toString(16).padStart(4, "0");
export const hexLong = (word) => (word >>> 0).toString(16).padStart(8, "0");
export const hexBytes = (bytes) => Array.from(bytes, hexByte).join("");

/** Bitcoin shows its hashes back to front. */
export const hexReversed = (bytes) => hexBytes(Array.from(bytes).reverse());

/** Splits a flat array into groups. */
export const groups = (flat, size) =>
  Array.from({ length: flat.length / size }, (_, i) => Array.from(flat.slice(i * size, (i + 1) * size)));

/** Text on a canvas. */
export function write(c, text, x, y, { color = colors.ink, size = 13, align = "center", weight = 600, mono = false, halo = false } = {}) {
  c.font = `${weight} ${size}px ${mono ? 'ui-monospace, "Cascadia Code", Menlo, monospace' : "system-ui, sans-serif"}`;
  c.textAlign = align;
  c.textBaseline = "middle";
  if (halo) {
    c.lineWidth = 4;
    c.lineJoin = "round";
    c.strokeStyle = colors.stage;
    c.strokeText(text, x, y);
  }
  c.fillStyle = color;
  c.fillText(text, x, y);
  c.textBaseline = "alphabetic";
}

/** A box with round corners. */
export function box(c, x, y, w, height, { fill, stroke, width = 1.5, radius = 4 } = {}) {
  c.beginPath();
  c.roundRect(x, y, w, height, radius);
  if (fill) {
    c.fillStyle = fill;
    c.fill();
  }
  if (stroke) {
    c.strokeStyle = stroke;
    c.lineWidth = width;
    c.stroke();
  }
}

export function segment(c, x0, y0, x1, y1, color, width = 1.5, dash = []) {
  c.beginPath();
  c.moveTo(x0, y0);
  c.lineTo(x1, y1);
  c.setLineDash(dash);
  c.strokeStyle = color;
  c.lineWidth = width;
  c.lineCap = "round";
  c.stroke();
  c.setLineDash([]);
}

/** A line with a head at its end. */
export function pointer(c, x0, y0, x1, y1, color, width = 2) {
  const length = Math.hypot(x1 - x0, y1 - y0);
  if (length < 1) return;
  const [ux, uy] = [(x1 - x0) / length, (y1 - y0) / length];
  const head = Math.min(5 + 2 * width, 0.7 * length);
  segment(c, x0, y0, x1 - 0.8 * head * ux, y1 - 0.8 * head * uy, color, width);
  c.beginPath();
  c.moveTo(x1, y1);
  c.lineTo(x1 - head * ux - 0.5 * head * uy, y1 - head * uy + 0.5 * head * ux);
  c.lineTo(x1 - head * ux + 0.5 * head * uy, y1 - head * uy - 0.5 * head * ux);
  c.fillStyle = color;
  c.fill();
}

export function disc(c, x, y, radius, fill, stroke, width = 2) {
  c.beginPath();
  c.arc(x, y, radius, 0, 7);
  c.fillStyle = fill;
  c.fill();
  if (stroke) {
    c.strokeStyle = stroke;
    c.lineWidth = width;
    c.stroke();
  }
}

/** A small cross, for something that got lost. */
export function cross(c, x, y, size, color, width = 2.5) {
  segment(c, x - size, y - size, x + size, y + size, color, width);
  segment(c, x - size, y + size, x + size, y - size, color, width);
}

/** Position of a pointer event in the pixels of a canvas. */
export function place(event, canvas) {
  const area = canvas.getBoundingClientRect();
  return [event.clientX - area.left, event.clientY - area.top];
}
