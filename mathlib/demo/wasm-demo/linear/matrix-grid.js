/**
 * What the demos about matrices share: a grid of numbers that one can edit, with marked cells, a
 * player that walks through the steps of an algorithm, and the start of a demo. Pictures and
 * controls come from the algorithm pages (`demos/js/view.js` and `ui.js`, look there first).
 *
 *     import { lab, matrixGrid, split, stepper } from "./matrix-grid.js";
 *
 *     lab("sec-lu", (root, lib) => {              // fills [data-demo] in this section
 *       const { picture, numbers } = split(root); // the picture next to the numbers
 *       const A = matrixGrid(numbers, { name: "A", rows: 2, cols: 2, onEdit: change });
 *       A.set([2, 1, 4, 3], { mark: (r, c) => (r === c ? "pivot" : "") });
 *       const walk = stepper(root, { show: draw });
 *       walk.set([{ text: "Start with A." }, { text: "Subtract row 1 twice." }]);
 *       return { frame: (dt) => walk.tick(dt) && draw(), redraw: draw };
 *     });
 *
 * Marks (several with spaces): `pivot` is the number that decides now, `row` and `col` are the
 * active row and column, `new` was computed in this step, `stored` is kept for later, `zero` is
 * empty by now, `done` never changes again, `dim` is not known yet.
 *
 * A section with `data-subtitle` shows that text below the title when it is shown alone.
 */
import { initLib } from "../shared.js";
import { readColors } from "../../demos/js/view.js";
import { caption, digits, h, player } from "../../demos/js/ui.js";

const styled = new Promise((done) => {
  const href = new URL("matrix-grid.css", import.meta.url).href;
  document.head.append(h("link", { rel: "stylesheet", href, onload: done, onerror: done }));
});

/** A number for people: three digits, whole numbers in full, a real minus sign, and no rounding noise. */
export function num(x) {
  if (Math.abs(x) < 1e-12) return "0";
  const text = Number.isInteger(x) && Math.abs(x) < 1e5 ? String(x) : digits(x).replace(/\.?0+e/, "e");
  return text.replace("-", "−");
}

/** Reads what a person types: "-1.5", "−1,5" or "1/3". Null if it is not a number yet. */
export function parse(text) {
  const parts = text.replace("−", "-").replace(",", ".").split("/").map((part) => (part.trim() ? Number(part) : NaN));
  const value = parts.length === 1 ? parts[0] : parts.length === 2 ? parts[0] / parts[1] : NaN;
  return Number.isFinite(value) ? value : null;
}

/** The field of one cell. `edit(value)` runs for every number that is typed or chosen. */
function field(td, label, edit) {
  const input = h("input", { type: "text", autocomplete: "off", spellcheck: "false", "aria-label": label });
  const nudge = (by) => {
    const value = Number(((parse(input.value) ?? 0) + by).toFixed(6));
    input.value = String(value);
    input.removeAttribute("aria-invalid");
    edit(value);
  };
  // The buttons must not take the focus, or they would vanish before the click.
  const button = (text, by, about) =>
    h("button", { type: "button", tabindex: -1, "aria-label": about, onpointerdown: (e) => e.preventDefault(), onclick: () => nudge(by) }, text);
  const buttons = h("span", { class: "nudge" }, button("−", -1, "One less"), button("+", 1, "One more"));
  input.addEventListener("input", () => {
    const value = parse(input.value);
    if (value === null) return input.setAttribute("aria-invalid", "true");
    input.removeAttribute("aria-invalid");
    edit(value);
  });
  input.addEventListener("focus", () => {
    input.value = String(td.value);
    input.select();
    td.append(buttons);
  });
  input.addEventListener("blur", () => {
    buttons.remove();
    input.removeAttribute("aria-invalid");
    input.value = num(td.value);
  });
  input.addEventListener("keydown", (e) => {
    const by = { ArrowUp: 1, ArrowDown: -1 }[e.key];
    if (e.key === "Enter") input.blur();
    if (!by) return;
    e.preventDefault();
    nudge(e.shiftKey ? by / 10 : by);
  });
  td.append(input);
}

/**
 * A matrix as a table of numbers. With `onEdit(row, column, value)` each cell takes a number: type
 * it, use the arrow keys up and down, or the buttons below the cell. `bar` draws a line before that
 * column, for [A | b], and `heads` are names above the columns. `color` is the one of the name, such
 * as "s1". Values are flat, row by row, and NaN leaves a cell empty.
 */
export function matrixGrid(root, { name = "", rows, cols, bar = -1, heads, color, onEdit }) {
  const label = h("figcaption", { style: color ? `color: var(--${color})` : null }, name);
  const table = h("table");
  if (heads) table.append(h("tr", { class: "heads" }, h("th", { hidden: true }), ...heads.map((head) => h("th", { scope: "col" }, head))));
  const element = h("figure", { class: "matrix-grid" }, label, table);
  const cells = [];
  const tags = [];
  for (let r = 0; r < rows; r++) {
    tags[r] = h("th", { scope: "row", hidden: true });
    const line = h("tr", {}, tags[r]);
    for (let c = 0; c < cols; c++) {
      const td = h("td");
      if (onEdit) field(td, `${name} row ${r + 1} column ${c + 1}`, (value) => onEdit(r, c, value));
      cells.push(td);
      line.append(td);
    }
    table.append(line);
  }
  root.append(element);

  return {
    element,
    /**
     * Shows numbers. `mark(row, column)` names the marks of a cell. `tags` are names in front of
     * the rows, as `[text, color]` with a CSS color of the page such as "s1". `name` is a new title.
     */
    set(values, { mark = () => "", tags: names, name: title } = {}) {
      if (title !== undefined) label.textContent = title;
      if (heads) table.rows[0].cells[0].hidden = !names;
      tags.forEach((tag, r) => {
        tag.hidden = !names;
        if (!names) return;
        tag.textContent = names[r][0];
        tag.style.setProperty("--tag", `var(--${names[r][1] ?? "muted"})`);
      });
      cells.forEach((td, i) => {
        const [r, c] = [Math.floor(i / cols), i % cols];
        td.value = values[i];
        td.className = `${c === bar ? "bar " : ""}${mark(r, c) || ""}`.trim();
        const text = Number.isNaN(values[i]) ? "" : num(values[i]);
        const input = onEdit && td.firstChild;
        if (!input) td.textContent = text;
        else if (input !== document.activeElement) input.value = text;
      });
    },
  };
}

/** Two columns, one above the other on a phone: the picture and the numbers. */
export function split(root) {
  const [picture, numbers] = [h("div"), h("div")];
  root.append(h("div", { class: "lab-split" }, picture, numbers));
  return { picture, numbers };
}

/** A row in which grids and signs such as "=" stand side by side. */
export function gridRow(root) {
  const row = h("div", { class: "grid-row" });
  root.append(row);
  return row;
}

/**
 * Walks through steps, each with a sentence in `text`. `show(step, index)` runs for every change.
 * For smooth motion, a picture mixes the numbers of `from` and `to` with `t`, which goes from 0 to 1.
 * It plays once by itself when it is first seen.
 */
export function stepper(root, { label = "Step", interval = 2.2, move = 0.9, show }) {
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let steps = [];
  let [from, to, index, t] = [null, null, 0, 1];
  const bar = player(root, {
    label,
    interval,
    onChange(next) {
      const jump = !to || Math.abs(next - index) > 1;
      if (jump || next !== index) t = still || !next ? 1 : 0;
      from = jump ? steps[Math.max(0, next - 1)] : to;
      to = steps[next];
      index = next;
      say(to.text);
      show(to, index);
    },
  });
  const say = caption(root); // below the buttons, so that they stay in place
  return {
    get from() { return from; },
    get to() { return to; },
    get index() { return index; },
    /** Eased from 0 to 1. */
    get t() { return t * t * (3 - 2 * t); },
    /** New steps, for example after an edit. Stays at the same step, or goes to `at`. */
    set(list, at = index) {
      steps = list;
      to = null;
      bar.setMax(list.length - 1, Math.min(at, list.length - 1));
      t = 1;
      show(to, index);
    },
    go: bar.go,
    play: bar.play,
    /** Plays the new steps from the start at the next `set`. */
    restart: bar.restart,
    /** Call once per frame. True while something moves. */
    tick(dt) {
      bar.tick(dt);
      if (t >= 1) return false;
      t = Math.min(1, t + dt / move);
      return true;
    },
  };
}

const running = new Map();

/** Canvases take their colors from the page, so they are drawn again when it gets dark. */
function followTheme() {
  readColors();
  for (const demo of running.values()) demo.redraw?.();
}
let watched = false;

function fail(root, error) {
  console.error(error);
  root.dataset.state = "failed";
  root.append(h("p", { class: "failure", role: "alert" }, `This demo stopped: ${error?.message ?? error}. Reload the page to start it again.`));
}

/**
 * Starts the demo of a section when it is first seen. `mount(root, lib)` fills the element with
 * `data-demo` and may return `{ frame(dt), redraw() }`. `lib` is the library, compiled to WebAssembly.
 * If the section has several demos, `name` is the `data-demo` of the one that is meant.
 */
export function lab(id, mount, name) {
  const root = document.querySelector(`#${id} [data-demo${name ? `="${name}"` : ""}]`);
  if (!root) return;
  root.classList.add("matrix-lab");
  let [last, visible, awake] = [0, false, false];
  const frame = (now) => {
    awake = visible && root.dataset.state === "ready";
    if (!awake) return;
    try {
      running.get(root).frame?.(Math.min((now - last) / 1000, 0.1));
      last = now;
      requestAnimationFrame(frame);
    } catch (error) {
      fail(root, error);
    }
  };
  const wake = () => {
    if (awake) return;
    awake = true;
    last = performance.now();
    requestAnimationFrame(frame);
  };
  const start = async () => {
    root.dataset.state = "loading";
    try {
      const [lib] = await Promise.all([initLib(), styled]);
      if (!watched) new MutationObserver(followTheme).observe(document.documentElement, { attributeFilter: ["data-theme"] });
      watched = true;
      readColors();
      running.set(root, mount(root, lib) ?? {});
      root.dataset.state = "ready";
      wake();
    } catch (error) {
      fail(root, error);
    }
  };
  new IntersectionObserver((entries) => {
    visible = entries.at(-1).isIntersecting;
    if (visible && !root.dataset.state) start();
    else if (visible && root.dataset.state === "ready") wake();
  }, { rootMargin: "200px" }).observe(root);
}

/** The line below the title belongs to the whole page. A section that is shown alone brings its own. */
function subtitles() {
  const line = document.querySelector(".subtitle")?.firstChild;
  if (line?.nodeType !== Node.TEXT_NODE) return;
  const all = line.textContent;
  const apply = () => {
    const section = document.querySelector(".single section.section[data-subtitle]:not([hidden])");
    line.textContent = section ? `${section.dataset.subtitle} ` : all;
  };
  addEventListener("hashchange", apply);
  apply();
}
subtitles();
