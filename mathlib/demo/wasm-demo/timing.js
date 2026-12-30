/**
 * Honest timing in a browser. The clock of a browser moves in steps of up to a millisecond, on
 * purpose, and the browser first runs WebAssembly from a quick translation and swaps in a faster one
 * later. So each measurement
 *   1. warms up, until the work does not get faster any more,
 *   2. repeats the work so often that one round takes many steps of the clock,
 *   3. measures several rounds and reports the median and the middle half of them.
 */

/** Length of one step of the clock, in milliseconds. */
export function clockStep() {
  let step = Infinity;
  for (let i = 0; i < 5; i++) {
    const start = performance.now();
    let now = start;
    while (now === start) now = performance.now();
    step = Math.min(step, now - start);
  }
  return step;
}

const quantile = (sorted, q) => {
  const at = q * (sorted.length - 1);
  const low = Math.floor(at);
  return sorted[low] + (at - low) * ((sorted[low + 1] ?? sorted[low]) - sorted[low]);
};

/** Median, middle half and count of some times. */
export function summary(times) {
  const sorted = [...times].sort((a, b) => a - b);
  return { median: quantile(sorted, 0.5), low: quantile(sorted, 0.25), high: quantile(sorted, 0.75), rounds: sorted.length };
}

/**
 * Times `run(times)`, which repeats the work `times` times. For work on the graphics card it returns
 * a promise. The result holds milliseconds for one repetition:
 * `{ median, low, high, rounds, repeats }`. `rounds` is the number of measured rounds, less if they
 * take longer than `budget` milliseconds together, but at least 3. On a slow computer one round has to
 * do, if warm-up and rounds take longer than `limit` milliseconds.
 */
export async function measure(run, { rounds = 15, budget = 600, limit = 1500, step = clockStep() } = {}) {
  const once = async (times) => {
    const start = performance.now();
    await run(times);
    return performance.now() - start;
  };
  // A round takes at least 4 ms and at least 40 steps of the clock, so that the clock adds less
  // than 3 % of error.
  const wanted = Math.max(4, 40 * step);
  let repeats = 1;
  let spent = 0;
  let best = Infinity;
  for (let calls = 0; calls < 200; calls++) {
    const took = await once(repeats);
    spent += took;
    const each = took / repeats;
    const settled = took >= wanted && calls >= 3 && each > 0.9 * best;
    if (took > 0) best = Math.min(best, each);
    if (settled || spent > budget) break;
    if (took < wanted) repeats = Math.min(repeats * 8, Math.max(repeats, Math.ceil((1.2 * wanted) / Math.max(each, step / repeats / 4))));
  }
  const times = [];
  const warmUp = spent;
  spent = 0;
  const enough = () => times.length >= 3 ? spent >= budget : times.length > 0 && warmUp + spent >= limit;
  while (times.length < rounds && !enough()) {
    const took = await once(repeats);
    spent += took;
    times.push(took / repeats);
  }
  return { ...summary(times), repeats };
}

/** How far an element is from the visible part of the page. */
const away = (node) => {
  if (!node?.getClientRects().length) return Infinity;
  const { top, bottom } = node.getBoundingClientRect();
  return Math.max(0, top - innerHeight, -bottom);
};

/**
 * Runs jobs of the library in a worker, one after the other, so that the page stays usable and two
 * measurements never disturb each other. The section that is in view goes first.
 */
export class Bench {
  static #worker = null;
  static #waiting = [];
  static #busy = false;
  #node;
  #request = null;

  /** `node` is the element that shows the results. */
  constructor(node) {
    this.#node = node;
  }

  /**
   * Measures a list of jobs `[name of the constructor, ...arguments]` of `BenchJob`. `onResult(i,
   * result)` gets `{ median, low, high, rounds, repeats, bytes, operations }` for each. A second call
   * replaces the first one, which then returns false.
   */
  measure(jobs, onResult) {
    this.cancel();
    return new Promise((resolve, reject) => {
      this.#request = { node: this.#node, jobs, next: 0, onResult, resolve, reject };
      Bench.#waiting.push(this.#request);
      Bench.#work();
    });
  }

  /** Forgets the jobs that did not start yet. */
  cancel() {
    if (this.#request) Bench.#end(this.#request).resolve(false);
    this.#request = null;
  }

  static async #work() {
    if (Bench.#busy) return;
    Bench.#busy = true;
    while (Bench.#waiting.length) {
      const request = Bench.#nearest();
      const index = request.next++;
      try {
        const result = await Bench.#ask(request.jobs[index]);
        if (!Bench.#waiting.includes(request)) continue;
        request.onResult(index, result);
        if (request.next === request.jobs.length) Bench.#end(request).resolve(true);
      } catch (error) {
        Bench.#end(request).reject(error);
      }
    }
    Bench.#busy = false;
  }

  /** The request whose section is nearest to the visible part of the page, then the one whose picture is. */
  static #nearest() {
    return Bench.#waiting
      .map((request) => [request, away(request.node.closest("section")), away(request.node)])
      .reduce((a, b) => (b[1] < a[1] || (b[1] === a[1] && b[2] < a[2]) ? b : a))[0];
  }

  static #end(request) {
    Bench.#waiting = Bench.#waiting.filter((r) => r !== request);
    return request;
  }

  static #ask(job) {
    Bench.#worker ??= new Worker(new URL("bench-worker.js", import.meta.url), { type: "module" });
    const worker = Bench.#worker;
    return new Promise((resolve, reject) => {
      worker.onmessage = ({ data }) => (data.error ? reject(new Error(data.error)) : resolve(data));
      worker.onerror = (event) => {
        Bench.#worker = null;
        reject(new Error(event.message || "the worker could not start"));
      };
      worker.postMessage(job);
    });
  }
}
