/** Web Worker behind the class `Bench` of timing.js: times one job of the library per message. */

import init, { BenchJob } from "./pkg/mathlib.js";
import { clockStep, measure } from "./timing.js";

const ready = init();
let step = 0;

self.onmessage = async ({ data: [kind, ...parameters] }) => {
  try {
    await ready;
    step ||= clockStep();
    const job = BenchJob[kind](...parameters);
    const result = await measure((times) => job.run(times), { step });
    self.postMessage({ ...result, bytes: job.bytes, operations: job.operations, step });
    job.free();
  } catch (error) {
    self.postMessage({ error: error.message || String(error) });
  }
};
