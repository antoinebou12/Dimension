// A picture of the path tracer that several threads work on, so the page stays fast.

import { Pixels } from "./pixels.js";

const ENOUGH = 4000;
// Half of the processor, so that the rest of the computer stays fast as well.
const threads = Math.max(1, Math.min(8, Math.floor((navigator.hardwareConcurrency ?? 2) / 2)));

/** The compiled program. All threads share it, so each one starts at once. */
let program = null;
const compile = () => WebAssembly.compileStreaming(fetch(new URL("../pkg/demos_bg.wasm", import.meta.url)));

export class TracedPicture {
  constructor({ MaterialPicture }, width, height) {
    Object.assign(this, { MaterialPicture, width, height, job: 0, paths: 0, noise: Infinity, range: [0, 0], fresh: false });
    this.pixels = new Pixels(width, height);
    // Without it, each thread loads the program on its own.
    program ??= compile().catch(() => undefined);
    this.workers = Array.from({ length: threads }, (_, thread) => {
      const worker = new Worker(new URL("./materials-worker.js", import.meta.url), { type: "module" });
      worker.onmessage = ({ data }) => this.take(thread, data);
      worker.onerror = (event) => (this.problem = event.message || "a thread could not start");
      program.then((module) => worker.postMessage({ program: module }));
      return worker;
    });
  }

  /** Starts again with other settings: what to show, roughness, index of refraction, and size in mm. */
  start(what, roughness = 0, index = 1.5, millimeters = 15) {
    this.job++;
    this.sum?.free();
    this.sum = new this.MaterialPicture(this.width, this.height, threads);
    this.paths = 0;
    this.noise = Infinity;
    this.waiting = new Map();
    this.workers.forEach((worker, thread) => {
      worker.postMessage({ job: this.job, start: [what, roughness, index, millimeters, this.width, this.height, thread + 1] });
    });
    this.asked = performance.now();
  }

  take(thread, { job, light, error }) {
    if (error) this.problem = error;
    else if (job === this.job) this.waiting.set(thread, light);
  }

  /** Call this once per frame. Returns true if there is a new picture. */
  tick() {
    if (this.problem) throw new Error(this.problem);
    const now = performance.now();
    if (now - this.asked > 300 && this.paths < ENOUGH) {
      this.asked = now;
      for (const worker of this.workers) worker.postMessage({ job: this.job });
    }
    // The first pictures come quickly. Later, the difference is too small to see at once.
    if (!this.waiting.size || now - (this.shown ?? 0) < (this.paths < 8 ? 150 : 500)) return false;
    this.shown = now;
    for (const [thread, light] of this.waiting) this.sum.update(thread, light);
    this.sum.combine();
    this.waiting.clear();
    this.pixels.rgb(this.sum.pixels());
    this.paths = this.sum.paths();
    this.noise = this.sum.noise();
    this.range = this.sum.range();
    return true;
  }
}

export const percent = (v) => (Number.isFinite(v) ? `${(100 * v).toFixed(v < 0.1 ? 1 : 0)}%` : "–");
