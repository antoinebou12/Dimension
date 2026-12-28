/**
 * mathlib WASM demo: CPU vs GPU (WebGPU) verification and examples.
 * Needs a build with features `wasm gpu` (just wasm-build-gpu).
 */

import {
  initLib, byId, showError, needHttp, needBuild,
  bindExampleSelector, renderMatrixHTMLWithColors,
} from "../shared.js";

const status = byId("gpu-status");
const out = byId("out-gpu");

const table = (name, rows, cols, data, decimals = 0) =>
  `<div><strong>${name}</strong>${renderMatrixHTMLWithColors(rows, cols, Array.from(data), { decimals })}</div>`;
const row = (...parts) => `<div class="matrix-row">${parts.join("")}</div>`;

function maxDiff(a, b) {
  let d = 0;
  for (let i = 0; i < Math.min(a.length, b.length); i++) {
    const e = Math.abs(a[i] - b[i]);
    if (e > d) d = e;
  }
  return d;
}

function matmulCpu(rowsA, colsA, colsB, a, b) {
  const out = new Float32Array(rowsA * colsB);
  for (let j = 0; j < colsB; j++) {
    for (let i = 0; i < rowsA; i++) {
      let s = 0;
      for (let k = 0; k < colsA; k++) s += a[k * rowsA + i] * b[j * colsA + k];
      out[j * rowsA + i] = s;
    }
  }
  return out;
}

function matvecCpu(rows, cols, m, v) {
  const out = new Float32Array(rows);
  for (let i = 0; i < rows; i++) {
    let s = 0;
    for (let j = 0; j < cols; j++) s += m[j * rows + i] * v[j];
    out[i] = s;
  }
  return out;
}

async function start() {
  const lib = await initLib();
  const hasGpuBindings = typeof lib.initGpuAsync === "function";
  let gpuReady = false;
  if (!hasGpuBindings) {
    status.textContent = "This build has no GPU support. Showing CPU (WASM) reference results. Build with: just wasm-build-gpu";
  } else {
    gpuReady = await lib.initGpuAsync();
    if (gpuReady) {
      status.textContent = "WebGPU ready: comparing CPU (WASM f32) and GPU compute shader results.";
    } else {
      const err = typeof lib.gpuLastError === "function" ? lib.gpuLastError() : null;
      status.textContent = `WebGPU unavailable in this browser (${err ? err.trim() : "no adapter"}). Showing CPU (WASM f32) reference results.`;
    }
  }

  const matrix = (rows, cols, data) => lib.WasmMatrix32.fromArray(rows, cols, data);
  const A = [1, 0, 0, 1, 0, 2, 0, 0, 0, 0, 3, 0, 0, 0, 0, 4];
  const B = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
  const [a, b] = [[1, 2, 3], [4, 5, 6]];
  const M = [1, 0, 2, 0, 1, 1];
  const v = [3, 4];

  const examples = {
    "Matrix × matrix": async () => {
      const t0 = performance.now();
      const cpuRes = matmulCpu(4, 4, 4, A, B);
      const cpuMs = performance.now() - t0;
      let gpuRes = null;
      let gpuMs = null;
      if (gpuReady) {
        const g0 = performance.now();
        const C = await lib.matmulF32GpuAsync(matrix(4, 4, A), matrix(4, 4, B));
        gpuMs = performance.now() - g0;
        if (C) gpuRes = C.toArray();
      }
      const meta = gpuRes
        ? `CPU ${cpuMs.toFixed(2)} ms · GPU ${gpuMs.toFixed(2)} ms · max |GPU - CPU| = ${maxDiff(gpuRes, cpuRes).toExponential(2)}`
        : `CPU reference ${cpuMs.toFixed(2)} ms (WebGPU unavailable)`;
      return `<p class="hint" style="margin-bottom:0.5rem;">${meta}</p>` +
        row(table("A", 4, 4, A), table("B", 4, 4, B), table(gpuRes ? "A×B (GPU)" : "A×B (CPU)", 4, 4, gpuRes || cpuRes));
    },
    "Matrix × vector": async () => {
      const t0 = performance.now();
      const cpuRes = matvecCpu(3, 2, M, v);
      const cpuMs = performance.now() - t0;
      let gpuRes = null;
      let gpuMs = null;
      if (gpuReady) {
        const g0 = performance.now();
        const y = await lib.matvecF32GpuAsync(matrix(3, 2, M), new Float32Array(v));
        gpuMs = performance.now() - g0;
        if (y) gpuRes = y;
      }
      const meta = gpuRes
        ? `CPU ${cpuMs.toFixed(2)} ms · GPU ${gpuMs.toFixed(2)} ms · max |GPU - CPU| = ${maxDiff(gpuRes, cpuRes).toExponential(2)}`
        : `CPU reference ${cpuMs.toFixed(2)} ms (WebGPU unavailable)`;
      return `<p class="hint" style="margin-bottom:0.5rem;">${meta}</p>` +
        row(table("A", 3, 2, M), table("v", 2, 1, v), table(gpuRes ? "A×v (GPU)" : "A×v (CPU)", 3, 1, gpuRes || cpuRes));
    },
    "Dot product": async () => {
      const t0 = performance.now();
      const cpuVal = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
      const cpuMs = performance.now() - t0;
      let gpuVal = null;
      let gpuMs = null;
      if (gpuReady) {
        const g0 = performance.now();
        gpuVal = await lib.dotF32GpuAsync(new Float32Array(a), new Float32Array(b));
        gpuMs = performance.now() - g0;
      }
      const meta = gpuVal != null
        ? `CPU ${cpuMs.toFixed(2)} ms · GPU ${gpuMs.toFixed(2)} ms · |GPU - CPU| = ${Math.abs(gpuVal - cpuVal).toExponential(2)}`
        : `CPU reference ${cpuMs.toFixed(2)} ms (WebGPU unavailable)`;
      return `<p class="hint" style="margin-bottom:0.5rem;">${meta}</p>` +
        row(table("a", 1, 3, a), table("b", 1, 3, b), table(gpuVal != null ? "a·b (GPU)" : "a·b (CPU)", 1, 1, [gpuVal != null ? gpuVal : cpuVal]));
    },
    "Vector add": async () => {
      const t0 = performance.now();
      const cpuRes = a.map((x, i) => x + b[i]);
      const cpuMs = performance.now() - t0;
      let gpuRes = null;
      let gpuMs = null;
      if (gpuReady && typeof lib.addF32GpuAsync === "function") {
        const g0 = performance.now();
        gpuRes = await lib.addF32GpuAsync(new Float32Array(a), new Float32Array(b));
        gpuMs = performance.now() - g0;
      }
      const meta = gpuRes
        ? `CPU ${cpuMs.toFixed(2)} ms · GPU ${gpuMs.toFixed(2)} ms · max |GPU - CPU| = ${maxDiff(gpuRes, cpuRes).toExponential(2)}`
        : `CPU reference ${cpuMs.toFixed(2)} ms (WebGPU unavailable)`;
      return `<p class="hint" style="margin-bottom:0.5rem;">${meta}</p>` +
        row(table("a", 1, 3, a), table("b", 1, 3, b), table(gpuRes ? "a+b (GPU)" : "a+b (CPU)", 1, 3, gpuRes || cpuRes));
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
