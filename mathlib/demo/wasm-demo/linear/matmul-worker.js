/**
 * Web Worker of large.js: times the product of matrices of growing size on the processor and on the
 * graphics card. Posts `{ doing }`, one `{ kind, n, median, low, high }` per measurement, and `{ done }`.
 */
import init, * as lib from "../pkg/mathlib.js";
import { clockStep, measure } from "../timing.js";

/** Turns the graphics card on. Returns why it is not there, or "" if it is. */
async function startGpu() {
  if (typeof lib.matmulF32GpuAsync !== "function") return "this package was built without it.";
  try {
    if (await lib.initGpuAsync()) return "";
  } catch {
    // The reason is in gpuLastError.
  }
  return lib.gpuLastError?.()?.trim() || "this browser gives no access to it.";
}

const repeat = (work) => (times) => {
  for (let i = 0; i < times; i++) work().free();
};
const repeatAsync = (work) => async (times) => {
  for (let i = 0; i < times; i++) {
    const result = await work();
    if (!result) throw new Error("the graphics card did not answer");
    result.free();
  }
};

function largestDifference(a, b) {
  let most = 0;
  for (let i = 0; i < a.length; i++) most = Math.max(most, Math.abs(a[i] - b[i]));
  return most;
}

async function run(sizes) {
  await init();
  const step = clockStep();
  let gpuMessage = await startGpu();
  let difference = null;
  for (const n of sizes) {
    const values = Array.from({ length: n * n }, (_, i) => Math.sin(0.1 * i));
    const double = lib.WasmMatrix.fromArray(n, n, values);
    const single = lib.WasmMatrix32.fromArray(n, n, values);
    const kinds = [
      ["cpu64", "the processor with f64", repeat(() => double.mul(double))],
      ["cpu32", "the processor with f32", repeat(() => single.matmulF32Cpu(single))],
    ];
    if (!gpuMessage) kinds.push(["gpu32", "the graphics card", repeatAsync(() => lib.matmulF32GpuAsync(single, single))]);
    for (const [kind, name, work] of kinds) {
      postMessage({ doing: `${n} × ${n} on ${name}` });
      try {
        postMessage({ kind, n, ...(await measure(work, { step })) });
      } catch (error) {
        if (kind !== "gpu32") throw error;
        gpuMessage = `${error.message || error}.`;
      }
    }
    if (n === sizes.at(-1) && !gpuMessage) {
      const [right, card] = [double.mul(double), await lib.matmulF32GpuAsync(single, single)];
      difference = largestDifference(right.toArray(), card.toArray());
      [right, card].forEach((m) => m.free());
    }
    [double, single].forEach((m) => m.free());
  }
  postMessage({ done: true, gpuMessage, difference });
}

onmessage = ({ data }) => run(data.sizes).catch((error) => postMessage({ error: error.message || String(error) }));
