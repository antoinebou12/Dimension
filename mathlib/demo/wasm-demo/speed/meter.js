/**
 * Measures jobs of the library in a worker, one after the other, so that the page stays usable and
 * two measurements never disturb each other. worker.js has the list of jobs.
 */

let worker = null;
let line = Promise.resolve();

function ask(job) {
  worker ??= new Worker(new URL("worker.js", import.meta.url), { type: "module" });
  return new Promise((resolve, reject) => {
    worker.onmessage = ({ data }) => ("error" in data ? reject(new Error(data.error)) : resolve(data.result));
    worker.onerror = (event) => {
      worker = null;
      reject(new Error(event.message || "the worker did not start"));
    };
    worker.postMessage(job);
  });
}

/** Asks for one job, such as `["product", 64]`, when it is its turn. `wanted` can still call it off. */
export function meter(job, wanted = () => true) {
  const turn = line.then(() => (wanted() ? ask(job) : null));
  line = turn.catch(() => null);
  return turn;
}

/** Lists of jobs. A new list replaces the old one, and only a measurement that already runs goes on. */
export class Series {
  #turn = 0;

  /** Gives each result to `onResult(result, i)`. Returns false if another list came in between. */
  async run(jobs, onResult) {
    const turn = ++this.#turn;
    const wanted = () => turn === this.#turn;
    for (const [i, job] of jobs.entries()) {
      const result = await meter(job, wanted);
      if (!wanted()) return false;
      onResult(result, i);
    }
    return true;
  }
}

/** Whether the library can compute on the graphics card of this computer. */
export const hasCard = () => (navigator.gpu ? meter(["card"]).catch(() => false) : Promise.resolve(false));

/**
 * Where the second curve falls below the first one and stays there, both as `[x, time]` with the same x.
 * Between two places it reads both as straight lines on scales with powers of ten. Null if never.
 */
export function crossing(first, second) {
  const gap = first.map(([x, time], i) => [Math.log(x), Math.log(time) - Math.log(second[i][1])]);
  let last = gap.length;
  while (last > 0 && gap[last - 1][1] > 0) last--;
  if (last === gap.length) return null;
  if (last === 0) return first[0][0];
  const [[x0, y0], [x1, y1]] = [gap[last - 1], gap[last]];
  return Math.exp(x0 + ((x1 - x0) * -y0) / (y1 - y0));
}

/** Two digits, or all digits in front of the point. */
const plain = (value) => (value < 10 ? Number(value.toPrecision(2)) : Math.round(value)).toLocaleString("en-US");

/** Milliseconds for people. */
export function duration(ms) {
  if (!Number.isFinite(ms)) return "–";
  if (ms >= 1000) return `${plain(ms / 1000)} s`;
  if (ms >= 0.995) return `${plain(ms)} ms`;
  return ms >= 0.995e-3 ? `${plain(ms * 1e3)} µs` : `${plain(ms * 1e6)} ns`;
}

/** Bytes for people, with 1 KB = 1,024 bytes. */
export function memory(bytes) {
  if (bytes >= 2 ** 20) return `${plain(bytes / 2 ** 20)} MB`;
  return bytes >= 1024 ? `${plain(bytes / 1024)} KB` : `${bytes} bytes`;
}

/** A count for people: 1,024 or 4.2 million. */
export const count = (n) => (n >= 1e6 ? `${plain(n / 1e6)} million` : Math.round(n).toLocaleString("en-US"));
