/**
 * Time of large matrix products on the processor with f64 and f32, and on the graphics card. A worker
 * measures, so the page stays usable.
 */
import { chart, controls, digits, el, time } from "../figure.js";

const SIZES = [64, 128, 256, 512, 1024, 2048];
const SERIES = [["cpu64", "processor, f64", 1], ["cpu32", "processor, f32", 2], ["gpu32", "graphics card, f32", 3]];

export function large(host) {
  const bar = controls(host);
  const largest = bar.choice("Up to", [[512, "512"], [1024, "1024"], [2048, "2048"]], 512);
  const run = bar.button("Run", start, { primary: true, id: "large-matrix-run", icon: "play" });
  const plot = chart(host, {
    label: "Time of one matrix product over the size of the matrices, on the processor and on the graphics card",
    id: "canvas-matmul",
    x: { label: "rows and columns", log: true, format: String, ticks: SIZES, range: [SIZES[0], 512] },
    y: { label: "time of one product", log: true, format: time, space: 52, range: [0.01, 1000] },
  });
  const note = el("p", { class: "lab-note", id: "out-large-matrix", "aria-live": "polite" }, "Press Run to measure.");
  host.append(note, el("p", { class: "lab-note quiet" },
    "Median of 3 to 15 rounds after a warm-up. The thin bars show the middle half. The time of the graphics card includes the way of the numbers to the card and back, which is what costs most for small matrices. It only computes with f32 here, because WebGPU has no f64."));

  let worker = null;
  function start() {
    run.disabled = true;
    const sizes = SIZES.filter((n) => n <= largest.value);
    const points = Object.fromEntries(SERIES.map(([key]) => [key, []]));
    const update = () => plot.update(SERIES.filter(([key]) => points[key].length).map(([key, name, color]) => ({ name, color, points: points[key], dots: true })),
      { x: { range: [sizes[0], sizes.at(-1)] }, y: { range: undefined } });
    worker?.terminate();
    worker = new Worker(new URL("matmul-worker.js", import.meta.url), { type: "module" });
    worker.onerror = (event) => finish(`The worker stopped: ${event.message || "unknown reason"}`);
    worker.onmessage = ({ data }) => {
      if (data.error) return finish(`Could not measure: ${data.error}`);
      if (data.doing) return void (note.textContent = `Measuring ${data.doing} …`);
      if (data.done) return finish(verdict(points, sizes, data));
      points[data.kind].push([data.n, data.median, data.low, data.high]);
      update();
    };
    worker.postMessage({ sizes });
  }
  function finish(text) {
    note.textContent = text;
    run.disabled = false;
    worker.terminate();
    worker = null;
  }
}

function verdict({ cpu64, cpu32, gpu32 }, sizes, { gpuMessage, difference }) {
  const n = sizes.at(-1);
  const [slow, fast] = [cpu64.at(-1)[1], cpu32.at(-1)[1]];
  const start = `${n} × ${n}: f64 takes ${time(slow)}, f32 ${time(fast)}. `;
  if (!gpu32.length) return `${start}The graphics card was not measured: ${gpuMessage}`;
  const from = gpu32.findIndex(([, ms], i) => ms < cpu32[i][1]);
  return start + (from < 0
    ? "The processor was faster at every size. Try larger matrices. "
    : `The graphics card takes ${time(gpu32.at(-1)[1])} and wins from ${gpu32[from][0]} rows on. `) +
    `Its result differs from f64 by at most ${digits(difference, 2)}.`;
}
