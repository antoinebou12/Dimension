// A text field for a shader with the value of every line beside it, and pictures of single lines.

import { h } from "./ui.js";

const PARTS = { bool: 1, int: 1, float: 1, vec2: 2, vec3: 3, vec4: 4, mat2: 4 };

/** A short text for the value of a line. */
export function written(kind, values) {
  if (kind === "bool") return values[0] ? "yes" : "no";
  if (kind === "int") return String(values[0]);
  const short = (v) => (Number.isFinite(v) ? v.toFixed(Math.abs(v) < 10 ? 2 : 0) : "?").replace("-", "−").replace(/^−(0(\.0+)?)$/, "$1");
  return Array.from(values).slice(0, PARTS[kind]).map(short).join("  ");
}

/**
 * The colors for a picture of one line. A single number becomes a brightness, blue below 0 and
 * orange above 1. Two numbers become red and green. Pixels that skipped the line stay hatched.
 */
export function shade(kind, values, width) {
  const colors = new Uint8ClampedArray(values.length);
  const count = PARTS[kind] ?? 0;
  for (let i = 0; i < values.length; i += 4) {
    const v = values[i];
    let color;
    if (Number.isNaN(v) || !count) {
      const pixel = i / 4;
      const stripe = ((pixel % width) + Math.floor(pixel / width)) % 8 < 2;
      color = stripe ? [120, 124, 134] : [70, 74, 84];
    } else if (count === 1) {
      const over = Math.min(1, Math.abs(v < 0 ? v : v - 1));
      if (v < 0) color = [40 - 30 * over, 70 + 60 * over, 110 + 145 * over];
      else if (v > 1) color = [255, 235 - 110 * over, 205 - 190 * over];
      else color = [255 * v, 255 * v, 255 * v];
    } else if (count === 2) {
      color = [255 * v, 255 * values[i + 1], 0];
    } else {
      color = [255 * v, 255 * values[i + 1], 255 * values[i + 2]];
    }
    colors.set(color, i);
    colors[i + 3] = 255;
  }
  return colors;
}

/** What the colors of such a picture mean. */
export const meaning = (kind) => ({
  bool: "Light pixels said yes, and dark ones no.",
  int: "0 is black, 1 is white, and larger numbers are orange.",
  float: "0 is black and 1 is white. Numbers below 0 are blue, and above 1 they are orange.",
  vec2: "The first number is the red part of the color, and the second one is the green part.",
})[kind] ?? "The numbers are red, green and blue.";

const WORDS = [
  [/^(\/\/.*|\/\*[^]*?(\*\/|$))/, "note"],
  [/^#.*/, "note"],
  [/^(void|bool|int|float|vec[234]|mat2|uniform|const|precision|if|else|for|return|break|continue|true|false)\b/, "word"],
  [/^(gl_\w+|u_\w+)/, "given"],
  [/^(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?/, "number"],
  [/^([A-Za-z_]\w*|\s+|[^])/, ""],
];

/** Parts of a shader in the colors of their kinds. */
export function inked(text) {
  const out = [];
  let rest = text;
  while (rest) {
    const [found, kind] = WORDS.map(([pattern, name]) => [pattern.exec(rest)?.[0], name]).find(([m]) => m);
    out.push(kind ? h("span", { class: kind }, found) : found);
    rest = rest.slice(found.length);
  }
  return out;
}

/**
 * The text field. The colored text lies behind it, because a text field has only one color. `onEdit(text)` runs after each change, `onPick(line)` when the reader clicks the
 * number of a line. `show` takes the steps of one pixel, `pick` marks a line, and `fail` marks a
 * line with a mistake.
 */
export function editor(root, { label, onEdit, onPick, readOnly = false }) {
  const numbers = h("ol", { class: "code-lines" });
  const values = h("ol", { class: "code-values", "aria-label": "Values at the marked pixel" });
  const text = h("textarea", { "aria-label": label, spellcheck: "false", autocomplete: "off", autocapitalize: "off", wrap: "off", readonly: readOnly });
  const ink = h("pre", { "aria-hidden": "true" });
  const box = h("div", { class: "code-box" }, numbers, h("div", { class: "code-text" }, ink, text), values);
  text.addEventListener("scroll", () => (ink.style.transform = `translateX(${-text.scrollLeft}px)`));
  root.append(box);
  let picked = 0;
  let wrong = 0;
  text.addEventListener("input", () => {
    fit();
    onEdit?.(text.value);
  });

  function fit() {
    const count = text.value.split("\n").length;
    box.style.setProperty("--lines", count);
    ink.replaceChildren(...inked(text.value));
    while (numbers.children.length > count) {
      numbers.lastChild.remove();
      values.lastChild.remove();
    }
    while (numbers.children.length < count) {
      const line = numbers.children.length + 1;
      numbers.append(h("li", {}, h("button", { type: "button", "aria-label": `Show line ${line}`, onclick: () => onPick?.(line) }, String(line))));
      values.append(h("li"));
    }
    mark();
  }

  function mark() {
    [...numbers.children].forEach((li, i) => {
      li.firstChild.toggleAttribute("aria-current", i + 1 === picked);
      li.classList.toggle("wrong", i + 1 === wrong);
      values.children[i].classList.toggle("picked", i + 1 === picked);
    });
  }

  return {
    get text() {
      return text.value;
    },
    set text(value) {
      text.value = value;
      fit();
    },
    pick(line) {
      picked = line;
      mark();
    },
    fail(line) {
      wrong = line;
      mark();
      if (line) for (const li of values.children) li.replaceChildren();
    },
    /** Takes a `PixelSteps`. A line in a loop shows its last round. */
    show(steps) {
      const { lines, kinds, values: all } = steps;
      const last = new Map();
      lines.forEach((line, i) => last.set(line, i));
      [...values.children].forEach((li, k) => {
        const i = last.get(k + 1);
        if (i === undefined) return li.replaceChildren();
        const four = all.subarray(4 * i, 4 * i + 4);
        const content = [written(kinds[i], four)];
        if (kinds[i] === "vec3" || kinds[i] === "vec4") {
          const byte = (v) => Math.round(255 * Math.min(1, Math.max(0, v || 0)));
          content.unshift(h("i", { style: `background: rgb(${byte(four[0])} ${byte(four[1])} ${byte(four[2])})` }));
        }
        li.replaceChildren(...content);
      });
    },
  };
}

/** Names the variable of a line, from the steps of a pixel. */
export function nameOf(steps, line) {
  const index = steps.lines.lastIndexOf(line);
  return index < 0 ? "" : steps.names[index];
}
