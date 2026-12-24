/**
 * mathlib WASM demo — products on the GPU (WebGPU).
 * Needs a build with the feature `gpu`: just wasm-build-gpu
 */

import {
  initLib, byId, showError, needHttp, needBuild,
  bindExampleSelector, renderMatrixHTMLWithColors,
} from "../shared.js";

const status = byId("gpu-status");
const out = byId("out-gpu");

/** A matrix (numbers column by column) with its name above. */
const table = (name, rows, cols, data) =>
  `<div><strong>${name}</strong>${renderMatrixHTMLWithColors(rows, cols, Array.from(data), { decimals: 0 })}</div>`;
const row = (...parts) => `<div class="matrix-row">${parts.join("")}</div>`;

async function start() {
  const lib = await initLib();
  if (typeof lib.initGpuAsync !== "function") {
    status.textContent = "This build has no GPU support. Build it with: just wasm-build-gpu";
    return;
  }
  if (!(await lib.initGpuAsync())) {
    status.textContent = "This browser gives no access to the graphics card. Try a current Chrome or Edge.";
    return;
  }
  status.textContent = "The graphics card is ready.";

  const matrix = (rows, cols, data) => lib.WasmMatrix32.fromArray(rows, cols, data);
  const A = [1, 0, 0, 1, 0, 2, 0, 0, 0, 0, 3, 0, 0, 0, 0, 4];
  const B = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
  const [a, b] = [[1, 2, 3], [4, 5, 6]];
  const M = [1, 0, 2, 0, 1, 1];
  const v = [3, 4];
  const examples = {
    "Matrix × matrix": async () => {
      const C = await lib.matmulF32GpuAsync(matrix(4, 4, A), matrix(4, 4, B));
      return C && row(table("A", 4, 4, A), table("B", 4, 4, B), table("A×B", 4, 4, C.toArray()));
    },
    "Matrix × vector": async () => {
      const y = await lib.matvecF32GpuAsync(matrix(3, 2, M), new Float32Array(v));
      return y && row(table("A", 3, 2, M), table("v", 2, 1, v), table("A×v", 3, 1, y));
    },
    "Dot product": async () => {
      const d = await lib.dotF32GpuAsync(new Float32Array(a), new Float32Array(b));
      return d == null ? null : row(table("a", 1, 3, a), table("b", 1, 3, b), table("a·b", 1, 1, [d]));
    },
  };
  const names = Object.keys(examples);
  const show = async (i) => {
    try {
      out.innerHTML = (await examples[names[i]]()) || "The graphics card gave no result.";
    } catch (e) {
      out.textContent = "Error: " + (e.message || e);
    }
  };
  bindExampleSelector("gpu-examples", names, show);
  await show(0);
}

if (window.location.protocol === "file:") {
  showError(needHttp);
} else {
  start().catch((e) => {
    status.textContent = "";
    showError((e.message || "").toLowerCase().includes("fetch") ? needBuild : String(e.message || e));
  });
}
