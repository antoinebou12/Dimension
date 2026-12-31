// Pictures that grow in threads of their own, so that the page stays fast while they compute.

import { Pixels } from "./pixels.js";
import { h } from "./ui.js";
import { View } from "./view.js";

/** The compiled program. All threads share it. */
let program = null;
const compile = () => WebAssembly.compileStreaming(fetch(new URL("../pkg/demos_bg.wasm", import.meta.url)));

/**
 * One picture from a class of the WASM module with `paint(pixels)`, `rounds()`, `numbers()` and
 * `picture(...view)`, which gives red, green and blue from 0 to 255.
 */
export class Painter {
  constructor(name, width, height) {
    Object.assign(this, { name, width, height, id: 0, rounds: 0, spent: 0, numbers: [], done: false, view: [] });
    this.pixels = new Pixels(width, height);
    this.worker = new Worker(new URL("./painter-worker.js", import.meta.url), { type: "module" });
    this.worker.onmessage = ({ data }) => {
      if (data.error) this.problem = data.error;
      else if (data.answer) this.answered(data);
      else if (data.id === this.id) this.next = data;
    };
    this.worker.onerror = (event) => (this.problem = event.message || "a thread could not start");
    program ??= compile().catch(() => undefined);
    program.then((module) => this.worker.postMessage({ program: module }));
  }

  /** Starts again. It stops after so many rounds or seconds of work. */
  start(options, { rounds = Infinity, seconds = Infinity, view = this.view } = {}) {
    this.id++;
    this.view = view;
    this.next = null;
    this.done = false;
    this.worker.postMessage({ id: this.id, start: { name: this.name, options, pixels: this.width * this.height, rounds, seconds, view } });
  }

  /** Shows the same light in another way. */
  look(...view) {
    this.view = view;
    this.worker.postMessage({ view });
  }

  /** Calls a method of the class in the thread. If questions come too fast, only the last one counts. */
  ask(...question) {
    if (this.asking) {
      this.waiting = question;
      return;
    }
    this.asking = true;
    this.worker.postMessage({ ask: question });
  }

  answered({ id, answer }) {
    this.asking = false;
    if (id === this.id) this.onanswer?.(answer);
    if (!this.waiting) return;
    const question = this.waiting;
    this.waiting = null;
    this.ask(...question);
  }

  /** Call this once per frame. True if there is a new picture. */
  tick() {
    if (this.problem) throw new Error(this.problem);
    if (!this.next) return false;
    const { picture, rounds, numbers, spent, done } = this.next;
    this.next = null;
    Object.assign(this, { rounds, numbers, spent, done });
    this.pixels.rgb(picture);
    if (!done) this.worker.postMessage({ more: true });
    return true;
  }
}

/** A canvas with a name above it and one line of text below it. */
export function frameOf(root, name, about, [width, height], swatch) {
  const canvas = h("canvas", { class: "stage", role: "img", "aria-label": `${name}: ${about}` });
  Object.assign(canvas.style, { height: "auto", aspectRatio: `${width} / ${height}` });
  const line = h("p", { class: "note" });
  const title = h("h3", {}, ...(swatch ? [h("i", { class: "key", style: `background: var(--${swatch})` })] : []), name);
  root.append(h("div", {}, title, canvas, line));
  const view = new View(canvas, { flat: true });
  return { canvas, view, say: (text) => line.textContent !== text && (line.textContent = text) };
}

/** Pictures side by side, each with a thread of its own. An entry is `[name, about, swatch]`. */
export function gallery(root, entries, size, name = "LightPainter") {
  const row = h("div", { class: entries.length === 4 ? "picture-row" : "pair" });
  root.append(row);
  return entries.map(([title, about, swatch]) => {
    const frame = frameOf(row, title, about, size, swatch);
    return Object.assign(frame, {
      painter: new Painter(name, ...size),
      /** Draws if something is new, and tells whether there is a new picture. */
      tick() {
        const fresh = this.painter.tick();
        if (fresh || this.view.dirty) {
          this.view.dirty = false;
          this.view.clear();
          this.place = this.painter.pixels.fit(this.view, { smooth: true });
          this.over?.(this.place);
        }
        return fresh;
      },
    });
  });
}

export const percent = (v) => (Number.isFinite(v) ? `${(100 * v).toFixed(v < 0.1 ? 1 : 0)}%` : "–");
