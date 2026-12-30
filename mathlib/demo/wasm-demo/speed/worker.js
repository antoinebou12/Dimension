/** Web Worker behind meter.js: measures one job of the library for each message. */

import init, * as lib from "../pkg/mathlib.js";
import { clockStep, measure, summary } from "../timing.js";

const ready = init();
let step = 0;
let card = null;

/** Milliseconds of each repetition of a loop on the processor, and the memory that it uses. */
async function loop(job, budget = 150) {
  const { median, low, high } = await measure((times) => job.run(times), { step, budget });
  const { bytes } = job;
  job.free();
  return { median, low, high, bytes };
}

/** Whether the library can use the graphics card. It only asks once. */
async function hasCard() {
  if (typeof lib.initGpuAsync !== "function") return false;
  card ??= lib.initGpuAsync().catch(() => false);
  return card;
}

/** Measures one thing after the other on the card. `go` gives nothing if the card did not answer. */
async function onCard(go) {
  if (!(await hasCard())) throw new Error("no access to a graphics card");
  const { median, low, high } = await measure(async (times) => {
    for (let i = 0; i < times; i++) if (!(await go())) throw new Error("the graphics card did not answer");
  }, { step, budget: 260, limit: 900 });
  return { median, low, high };
}

const JOBS = {
  card: hasCard,
  vector: (...parameters) => loop(lib.SpeedJob.vector(...parameters)),
  product: (n) => loop(lib.SpeedJob.product(n), 260),
  trip: (n, rounds) => onCard(() => lib.gpuTrip(n, rounds, false)),

  /** The three parts of a trip, each one with a stop after it. */
  async parts(n, rounds) {
    if (!(await hasCard())) throw new Error("no access to a graphics card");
    const times = [];
    for (let i = 0; i < 9; i++) times.push(await lib.gpuTrip(n, rounds, true));
    return [0, 1, 2].map((k) => summary(times.map((parts) => parts[k])).median);
  },

  /** The product of two n × n matrices on the card, with the way there and back. */
  async productOnCard(n) {
    const a = lib.WasmMatrix32.fromArray(n, n, Float32Array.from({ length: n * n }, (_, i) => (i % 7) / 7));
    try {
      return await onCard(async () => {
        const c = await lib.matmulF32GpuAsync(a, a);
        c?.free();
        return Boolean(c);
      });
    } finally {
      a.free();
    }
  },
};

self.onmessage = async ({ data: [kind, ...parameters] }) => {
  try {
    await ready;
    step ||= clockStep();
    self.postMessage({ result: await JOBS[kind](...parameters) });
  } catch (error) {
    self.postMessage({ error: error.message || String(error) });
  }
};
