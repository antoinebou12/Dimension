// Controls and readouts. Every control has a label and works with the keyboard.

import { icon } from "./icons.js";

let counter = 0;
const id = () => `c${++counter}`;

/** Creates an element: `h("p", { class: "note" }, "text", child)`. */
export function h(tag, attributes = {}, ...children) {
  const el = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (name.startsWith("on")) el.addEventListener(name.slice(2), value);
    else if (value === true) el.setAttribute(name, "");
    else if (value !== false && value != null) el.setAttribute(name, value);
  }
  el.append(...children);
  return el;
}

/** A canvas with a description for screen readers. */
export function stage(root, label, className = "") {
  const canvas = h("canvas", { class: `stage ${className}`, role: "img", "aria-label": label });
  root.append(canvas);
  return canvas;
}

/** Row of controls. Its methods add a control and return an object with a `value`. */
export function controls(root) {
  const row = h("div", { class: "controls" });
  root.append(row);
  return {
    row,
    select(label, options, value, onChange) {
      const key = id();
      const items = options.map(([v, text]) => h("option", { value: v, selected: v === value }, text));
      const input = h("select", { id: key, onchange: () => onChange?.(input.value) }, ...items);
      row.append(h("div", { class: "control" }, h("label", { for: key }, label), input));
      return input;
    },
    slider(label, { min, max, step = 1, value, format = String }, onChange) {
      const key = id();
      const shown = h("output", { for: key }, format(value));
      const input = h("input", { id: key, type: "range", min, max, step, value });
      input.addEventListener("input", () => {
        shown.textContent = format(Number(input.value));
        onChange?.(Number(input.value));
      });
      row.append(h("div", { class: "control" }, h("label", { for: key }, label, " ", shown), input));
      return {
        input,
        get value() {
          return Number(input.value);
        },
        set value(v) {
          input.value = v;
          shown.textContent = format(Number(input.value));
        },
      };
    },
    toggle(label, checked, onChange) {
      const key = id();
      const input = h("input", { id: key, type: "checkbox", onchange: () => onChange?.(input.checked) });
      input.checked = checked;
      row.append(h("div", { class: "control toggle" }, input, h("label", { for: key }, label)));
      return input;
    },
    button(label, onClick) {
      const button = h("button", { type: "button", onclick: onClick }, label);
      row.append(button);
      return button;
    },
  };
}

/**
 * A row of buttons to pick the algorithm, with the active one filled in. It goes above the picture,
 * as on the other demo pages.
 */
export function choice(root, label, options, value, onChange) {
  const row = h("div", { class: "example-selector", role: "group", "aria-label": label });
  const buttons = new Map();
  const mark = () => {
    for (const [id, button] of buttons) {
      button.classList.toggle("active", id === value);
      button.setAttribute("aria-pressed", id === value);
    }
  };
  for (const [id, text] of options) {
    const button = h("button", { type: "button", onclick: () => ((state.value = id), onChange?.(id)) }, text);
    buttons.set(id, button);
    row.append(button);
  }
  const state = {
    get value() {
      return value;
    },
    set value(id) {
      value = id;
      mark();
    },
  };
  mark();
  root.append(row);
  return state;
}

/** Back, play and next buttons with a slider, for algorithms that run in steps. Plays once by itself. */
export function player(root, { label, onChange, interval = 0.7 }) {
  const key = id();
  const slider = h("input", { id: key, type: "range", min: 0, max: 1, value: 0 });
  const shown = h("output", { for: key });
  const state = { step: 0, max: 0, playing: false, wait: 0 };
  let fresh = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  const button = (name, words, onclick, look = "") => h("button", { type: "button", class: look, title: words, "aria-label": words, onclick }, icon(name));
  const play = button("play", "Play", () => toggle(), "play");
  const show = () => {
    slider.max = state.max;
    slider.value = state.step;
    shown.textContent = `${state.step} of ${state.max}`;
    const words = state.playing ? "Pause" : "Play";
    if (play.title === words) return;
    play.title = words;
    play.setAttribute("aria-label", words);
    play.replaceChildren(icon(words.toLowerCase()));
  };
  const go = (step) => {
    state.step = Math.max(0, Math.min(state.max, step));
    show();
    onChange(state.step);
  };
  const toggle = () => {
    state.playing = !state.playing;
    state.wait = 0;
    if (state.playing && state.step >= state.max) go(0);
    show();
  };
  const manual = (step) => {
    state.playing = false;
    go(step);
  };
  slider.addEventListener("input", () => manual(Number(slider.value)));
  root.append(
    h("div", { class: "player" },
      button("back", "Back", () => manual(state.step - 1)),
      play,
      button("next", "Next", () => manual(state.step + 1)),
      h("label", { for: key }, label, " ", shown),
      slider),
  );
  return {
    get step() {
      return state.step;
    },
    go: manual,
    /** Sets the number of steps and keeps the position if it still exists. */
    setMax(max, step = Math.min(state.step, max)) {
      state.max = max;
      if (fresh) {
        fresh = false;
        state.playing = true;
        go(0);
      } else {
        go(step);
      }
    },
    play() {
      if (!state.playing) toggle();
    },
    /** Plays from the start at the next `setMax`. */
    restart() {
      fresh = true;
    },
    /** Call once per frame. */
    tick(dt) {
      if (!state.playing) return;
      state.wait += dt;
      if (state.wait < interval) return;
      state.wait = 0;
      if (state.step >= state.max) {
        state.playing = false;
        show();
      } else {
        go(state.step + 1);
      }
    },
  };
}

/** Labeled numbers next to a stage. `set` updates them by name, and `rename` changes a label. */
export function readouts(root, entries) {
  const list = h("dl", { class: "readouts" });
  const cells = {};
  for (const [name, label] of Object.entries(entries)) {
    cells[name] = h("dd", { "data-value": name }, "–");
    list.append(h("div", {}, h("dt", {}, label), cells[name]));
  }
  root.append(list);
  return {
    set(values) {
      for (const [name, value] of Object.entries(values)) {
        const text = String(value);
        if (cells[name].textContent !== text) cells[name].textContent = text;
      }
    },
    rename(name, label) {
      const cell = cells[name].previousElementSibling;
      if (cell.textContent !== label) cell.textContent = label;
    },
  };
}

/** One sentence that explains the current step. */
export function caption(root) {
  const el = h("p", { class: "caption" });
  root.append(el);
  return (text) => {
    if (el.textContent !== text) el.textContent = text;
  };
}

/** Swatches with names. Colors are CSS custom properties, so they follow the theme. */
export function legend(root, entries) {
  root.append(
    h("ul", { class: "legend" },
      ...entries.map(([color, name]) => h("li", {}, h("i", { style: `background: var(--${color})` }), name))),
  );
}

/** Rounds to a few significant digits without an exponent where possible. */
export function digits(x, n = 3) {
  if (!Number.isFinite(x)) return "–";
  if (x === 0) return "0";
  const size = Math.abs(x);
  if (size >= 1e5 || size < 1e-4) return x.toExponential(Math.max(0, n - 1)).replace("e-", "e−").replace("e+", "e");
  return String(Number(x.toPrecision(n)));
}

/** Meters as millimeters. */
export const millimeters = (x) => `${digits(1000 * x)} mm`;

/** Smoothed run time of a function in milliseconds. */
export class Stopwatch {
  value = 0;
  run(work) {
    const start = performance.now();
    const result = work();
    const spent = performance.now() - start;
    this.value += (spent - this.value) * (this.value ? 0.08 : 1);
    return result;
  }
}

/**
 * Pseudocode with numbered lines. Each line is `[indent, text, comment, step]`, and `*words*` in the text
 * are keywords. The returned function marks the lines of a step.
 */
export function algorithm(root, lines) {
  const rows = lines.map(([indent, text, about = ""]) => {
    const words = text.split("*").map((part, i) => (i % 2 ? h("b", {}, part) : part));
    return h("li", { style: `--in: ${indent}` }, h("code", {}, ...words), h("span", {}, about));
  });
  root.append(h("ol", { class: "algorithm" }, ...rows));
  return (step) => rows.forEach((row, i) => (lines[i][3] === step ? row.setAttribute("aria-current", "step") : row.removeAttribute("aria-current")));
}
