/**
 * mathlib WASM demo: small numbers (f32), long vectors on the CPU and the GPU, and a small sparse matrix.
 */
import { initLib, byId, showError, needHttp, needBuild, drawSparseCSRDiagram } from "../shared.js";

if (window.location.protocol === "file:") {
  showError(needHttp);
} else {
  try {
    const lib = await initLib();
    const { WasmMatrix32, WasmVector } = lib;
    const initGpuAsync = lib.initGpuAsync;
    const gpuAvailable = lib.gpuAvailable;

    if (typeof gpuAvailable === "function") {
      const gpuVectorCpuGpuStatus = byId("gpu-vector-cpu-gpu-status");
      const gpuVectorCpuGpuBackend = byId("gpu-vector-cpu-gpu-backend");
      if (gpuVectorCpuGpuStatus && gpuVectorCpuGpuBackend) {
        gpuVectorCpuGpuStatus.style.display = "block";
        gpuVectorCpuGpuBackend.textContent = gpuAvailable() ? "Backend: GPU" : "Backend: CPU";
      }
    }

    function updateGpuBackendLabel() {
      if (typeof gpuAvailable !== "function") return;
      const ready = gpuAvailable();
      const backend = ready ? "Backend: GPU" : "Backend: CPU";
      for (const id of ["gpu-vector-backend", "gpu-vector-cpu-gpu-backend", "gpu-basic-f32-backend"]) {
        const el = byId(id);
        if (el) el.textContent = backend;
      }
    }

    function median(arr) {
      if (arr.length === 0) return 0;
      const s = arr.slice().sort((a, b) => a - b);
      const m = Math.floor(s.length / 2);
      return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
    }

    function yieldToEventLoop() {
      return new Promise((r) => setTimeout(r, 0));
    }

    // —— Basic f32 ops (add, scale, dot, matvec) with backend indicator ——
    const outBasicF32 = byId("out-basic-f32");
    const gpuBasicF32Status = byId("gpu-basic-f32-status");
    const gpuBasicF32Backend = byId("gpu-basic-f32-backend");
    if (outBasicF32 && typeof WasmMatrix32 !== "undefined") {
      gpuBasicF32Status.style.display = "block";
      gpuBasicF32Backend.textContent = (typeof gpuAvailable === "function" && gpuAvailable()) ? "Backend: GPU" : "Backend: CPU";
      try {
        const A = WasmMatrix32.fromArray(2, 2, [1, 2, 3, 4]);
        const B = WasmMatrix32.fromArray(2, 2, [0.5, 1, 1.5, 2]);
        const addResult = A.add(B);
        const scaleResult = A.scale(2);
        const dotVal = typeof lib.dotF32 === "function"
          ? lib.dotF32(new Float32Array([1, 2, 3]), new Float32Array([4, 5, 6]))
          : null;
        const matvecY = A.mulVectorF32(new Float32Array([1, 0]));
        let html = "A + B (2×2): " + (addResult && addResult.toArray ? addResult.toArray().map((x) => x.toFixed(2)).join(", ") : "—") + "<br>";
        html += "2×A: " + (scaleResult && scaleResult.toArray ? scaleResult.toArray().map((x) => x.toFixed(2)).join(", ") : "—") + "<br>";
        html += "dot([1,2,3], [4,5,6]) = " + (dotVal != null ? dotVal.toFixed(4) : "—") + "<br>";
        html += "A×[1,0]<sup>T</sup> = [" + (matvecY && matvecY.length ? matvecY.map((x) => x.toFixed(2)).join(", ") : "—") + "]<sup>T</sup>";
        outBasicF32.innerHTML = html;
      } catch (e) {
        outBasicF32.textContent = "Error: " + (e.message || e);
      }
    } else if (outBasicF32) {
      outBasicF32.textContent = "WasmMatrix32 not available (build with wasm + gpu features for f32 ops).";
    }

    // —— Basic f32 CPU vs GPU benchmark ——
    const basicF32BenchRun = byId("basic-f32-bench-run");
    const outBasicF32Bench = byId("out-basic-f32-bench");
    const basicF32VecSize = byId("basic-f32-vec-size");
    if (basicF32BenchRun && outBasicF32Bench && typeof WasmMatrix32 !== "undefined") {
      const dotF32 = typeof lib.dotF32 === "function" ? lib.dotF32 : null;
      const dotF32GpuAsync = typeof lib.dotF32GpuAsync === "function" ? lib.dotF32GpuAsync : null;
      const normF32GpuAsync = typeof lib.normF32GpuAsync === "function" ? lib.normF32GpuAsync : null;
      const matvecF32GpuAsync = typeof lib.matvecF32GpuAsync === "function" ? lib.matvecF32GpuAsync : null;
      const addF32GpuAsync = typeof lib.addF32GpuAsync === "function" ? lib.addF32GpuAsync : null;
      const scaleF32GpuAsync = typeof lib.scaleF32GpuAsync === "function" ? lib.scaleF32GpuAsync : null;
      const NUM_BASIC_RUNS = 5;
      const MATVEC_SIZE = 256;
      basicF32BenchRun.addEventListener("click", async () => {
        basicF32BenchRun.disabled = true;
        outBasicF32Bench.textContent = "Running…";
        await yieldToEventLoop();
        try {
          const n = Math.max(1000, Math.min(10_000_000, parseInt(basicF32VecSize.value, 10) || 100_000));
          const vecA = new Float32Array(n);
          const vecB = new Float32Array(n);
          for (let i = 0; i < n; i++) {
            vecA[i] = Math.sin(i * 0.1) * 0.5 + 0.5;
            vecB[i] = Math.cos(i * 0.07) * 0.5 + 0.5;
          }
          if (typeof initGpuAsync === "function" && typeof gpuAvailable === "function" && !gpuAvailable()) {
            outBasicF32Bench.textContent = "Initializing GPU…";
            try { await initGpuAsync(); updateGpuBackendLabel(); } catch (_) {}
            await yieldToEventLoop();
          }
          let addCpuMs = 0, addGpuMs = 0, scaleCpuMs = 0, scaleGpuMs = 0;
          let dotCpuMs = 0, dotGpuMs = 0, normCpuMs = 0, normGpuMs = 0, matvecCpuMs = 0, matvecGpuMs = 0;
          const addOut = new Float32Array(n);
          const scaleAlpha = 2.5;
          const addCpuTimes = [];
          for (let r = 0; r < NUM_BASIC_RUNS; r++) {
            const t0 = performance.now();
            for (let i = 0; i < n; i++) addOut[i] = vecA[i] + vecB[i];
            addCpuTimes.push(performance.now() - t0);
          }
          addCpuMs = median(addCpuTimes);
          if (addF32GpuAsync && (typeof gpuAvailable === "function" && gpuAvailable())) {
            await addF32GpuAsync(vecA, vecB);
            await yieldToEventLoop();
            const times = [];
            for (let r = 0; r < NUM_BASIC_RUNS; r++) {
              const t0 = performance.now();
              const res = await addF32GpuAsync(vecA, vecB);
              if (res != null) times.push(performance.now() - t0);
            }
            if (times.length > 0) addGpuMs = median(times);
          }
          const scaleCpuTimes = [];
          for (let r = 0; r < NUM_BASIC_RUNS; r++) {
            const t0 = performance.now();
            for (let i = 0; i < n; i++) addOut[i] = scaleAlpha * vecA[i];
            scaleCpuTimes.push(performance.now() - t0);
          }
          scaleCpuMs = median(scaleCpuTimes);
          if (scaleF32GpuAsync && (typeof gpuAvailable === "function" && gpuAvailable())) {
            await scaleF32GpuAsync(scaleAlpha, vecA);
            await yieldToEventLoop();
            const times = [];
            for (let r = 0; r < NUM_BASIC_RUNS; r++) {
              const t0 = performance.now();
              const res = await scaleF32GpuAsync(scaleAlpha, vecA);
              if (res != null) times.push(performance.now() - t0);
            }
            if (times.length > 0) scaleGpuMs = median(times);
          }
          if (dotF32) {
            dotF32(vecA, vecB);
            const times = [];
            for (let r = 0; r < NUM_BASIC_RUNS; r++) {
              const t0 = performance.now();
              dotF32(vecA, vecB);
              times.push(performance.now() - t0);
            }
            dotCpuMs = median(times);
          }
          if (dotF32GpuAsync && (typeof gpuAvailable === "function" && gpuAvailable())) {
            await dotF32GpuAsync(vecA, vecB);
            await yieldToEventLoop();
            const times = [];
            for (let r = 0; r < NUM_BASIC_RUNS; r++) {
              const t0 = performance.now();
              const res = await dotF32GpuAsync(vecA, vecB);
              if (res != null) times.push(performance.now() - t0);
            }
            if (times.length > 0) dotGpuMs = median(times);
          }
          const vecForNorm = WasmVector.fromArray(Array.from(vecA));
          vecForNorm.norm();
          await yieldToEventLoop();
          const normTimes = [];
          for (let r = 0; r < NUM_BASIC_RUNS; r++) {
            const t0 = performance.now();
            vecForNorm.norm();
            normTimes.push(performance.now() - t0);
          }
          normCpuMs = median(normTimes);
          if (normF32GpuAsync && (typeof gpuAvailable === "function" && gpuAvailable())) {
            await normF32GpuAsync(vecA);
            await yieldToEventLoop();
            const times = [];
            for (let r = 0; r < NUM_BASIC_RUNS; r++) {
              const t0 = performance.now();
              const res = await normF32GpuAsync(vecA);
              if (res != null) times.push(performance.now() - t0);
            }
            if (times.length > 0) normGpuMs = median(times);
          }
          const matSize = MATVEC_SIZE * MATVEC_SIZE;
          const matData = new Float32Array(matSize);
          const vec256 = new Float32Array(MATVEC_SIZE);
          for (let i = 0; i < matSize; i++) matData[i] = Math.sin(i * 0.1) * 0.5 + 0.5;
          for (let i = 0; i < MATVEC_SIZE; i++) vec256[i] = Math.sin(i * 0.1) * 0.5 + 0.5;
          const A256 = WasmMatrix32.fromArray(MATVEC_SIZE, MATVEC_SIZE, Array.from(matData));
          A256.mulVectorF32(vec256);
          await yieldToEventLoop();
          const matvecCpuTimes = [];
          for (let r = 0; r < NUM_BASIC_RUNS; r++) {
            const t0 = performance.now();
            A256.mulVectorF32(vec256);
            matvecCpuTimes.push(performance.now() - t0);
          }
          matvecCpuMs = median(matvecCpuTimes);
          if (matvecF32GpuAsync && (typeof gpuAvailable === "function" && gpuAvailable())) {
            await matvecF32GpuAsync(A256, vec256);
            await yieldToEventLoop();
            const times = [];
            for (let r = 0; r < NUM_BASIC_RUNS; r++) {
              const t0 = performance.now();
              const res = await matvecF32GpuAsync(A256, vec256);
              if (res != null) times.push(performance.now() - t0);
            }
            if (times.length > 0) matvecGpuMs = median(times);
          }
          let text = "Basic f32 (median of " + NUM_BASIC_RUNS + " runs)\n";
          text += "add (n=" + n + "): CPU " + addCpuMs.toFixed(2) + " ms";
          if (addGpuMs > 0) text += ", GPU " + addGpuMs.toFixed(2) + " ms";
          text += "\n";
          text += "scale (n=" + n + "): CPU " + scaleCpuMs.toFixed(2) + " ms";
          if (scaleGpuMs > 0) text += ", GPU " + scaleGpuMs.toFixed(2) + " ms";
          text += "\n";
          text += "dot (n=" + n + "): CPU " + dotCpuMs.toFixed(2) + " ms";
          if (dotGpuMs > 0) text += ", GPU " + dotGpuMs.toFixed(2) + " ms";
          text += "\n";
          text += "norm (n=" + n + "): CPU " + normCpuMs.toFixed(2) + " ms";
          if (normGpuMs > 0) text += ", GPU " + normGpuMs.toFixed(2) + " ms";
          text += "\n";
          text += "matvec (" + MATVEC_SIZE + "×" + MATVEC_SIZE + "): CPU " + matvecCpuMs.toFixed(2) + " ms";
          if (matvecGpuMs > 0) text += ", GPU " + matvecGpuMs.toFixed(2) + " ms";
          text += "\n";
          if (typeof gpuAvailable === "function" && !gpuAvailable()) text += "This browser gives no access to the graphics card.";
          outBasicF32Bench.textContent = text;
        } catch (e) {
          outBasicF32Bench.textContent = "Error: " + (e.message || e);
        } finally {
          basicF32BenchRun.disabled = false;
        }
      });
    } else if (outBasicF32Bench) {
      outBasicF32Bench.textContent = "WasmMatrix32 not available.";
    }

    // —— Vector CPU vs GPU (top section) ——
    const vectorCpuGpuRun = byId("vector-cpu-gpu-run");
    const outVectorCpuGpu = byId("out-vector-cpu-gpu");
    const vectorCpuGpuVecSize = byId("vector-cpu-gpu-vec-size");
    const NUM_VECTOR_RUNS = 5;
    if (vectorCpuGpuRun && outVectorCpuGpu) {
      const dotF32 = typeof lib.dotF32 === "function" ? lib.dotF32 : null;
      const dotF32GpuAsync = typeof lib.dotF32GpuAsync === "function" ? lib.dotF32GpuAsync : null;
      const normF32GpuAsync = typeof lib.normF32GpuAsync === "function" ? lib.normF32GpuAsync : null;
      const addF32GpuAsync = typeof lib.addF32GpuAsync === "function" ? lib.addF32GpuAsync : null;
      vectorCpuGpuRun.addEventListener("click", async () => {
        vectorCpuGpuRun.disabled = true;
        outVectorCpuGpu.textContent = "Running…";
        await yieldToEventLoop();
        try {
          const n = Math.max(1000, Math.min(100_000_000, parseInt(vectorCpuGpuVecSize?.value, 10) || 100_000));
          const vecA = new Float32Array(n);
          const vecB = new Float32Array(n);
          for (let i = 0; i < n; i++) {
            vecA[i] = Math.sin(i * 0.1) * 0.5 + 0.5;
            vecB[i] = Math.cos(i * 0.07) * 0.5 + 0.5;
          }
          if (typeof initGpuAsync === "function" && typeof gpuAvailable === "function" && !gpuAvailable()) {
            outVectorCpuGpu.textContent = "Initializing GPU…";
            try { await initGpuAsync(); updateGpuBackendLabel(); } catch (_) {}
            await yieldToEventLoop();
          }
          let addCpuMs = 0, addGpuMs = 0, dotCpuMs = 0, dotGpuMs = 0, normCpuMs = 0, normGpuMs = 0;
          const addOut = new Float32Array(n);
          const addCpuTimes = [];
          for (let r = 0; r < NUM_VECTOR_RUNS; r++) {
            const t0 = performance.now();
            for (let i = 0; i < n; i++) addOut[i] = vecA[i] + vecB[i];
            addCpuTimes.push(performance.now() - t0);
          }
          addCpuMs = median(addCpuTimes);
          if (addF32GpuAsync && (typeof gpuAvailable === "function" && gpuAvailable())) {
            await addF32GpuAsync(vecA, vecB);
            await yieldToEventLoop();
            const times = [];
            for (let r = 0; r < NUM_VECTOR_RUNS; r++) {
              const t0 = performance.now();
              const res = await addF32GpuAsync(vecA, vecB);
              if (res != null) times.push(performance.now() - t0);
            }
            if (times.length > 0) addGpuMs = median(times);
          }
          if (dotF32) {
            dotF32(vecA, vecB);
            const times = [];
            for (let r = 0; r < NUM_VECTOR_RUNS; r++) {
              const t0 = performance.now();
              dotF32(vecA, vecB);
              times.push(performance.now() - t0);
            }
            dotCpuMs = median(times);
          }
          if (dotF32GpuAsync && (typeof gpuAvailable === "function" && gpuAvailable())) {
            await dotF32GpuAsync(vecA, vecB);
            await yieldToEventLoop();
            const times = [];
            for (let r = 0; r < NUM_VECTOR_RUNS; r++) {
              const t0 = performance.now();
              const res = await dotF32GpuAsync(vecA, vecB);
              if (res != null) times.push(performance.now() - t0);
            }
            if (times.length > 0) dotGpuMs = median(times);
          }
          const vecForNorm = WasmVector.fromArray(Array.from(vecA));
          vecForNorm.norm();
          await yieldToEventLoop();
          const normTimes = [];
          for (let r = 0; r < NUM_VECTOR_RUNS; r++) {
            const t0 = performance.now();
            vecForNorm.norm();
            normTimes.push(performance.now() - t0);
          }
          normCpuMs = median(normTimes);
          if (normF32GpuAsync && (typeof gpuAvailable === "function" && gpuAvailable())) {
            await normF32GpuAsync(vecA);
            await yieldToEventLoop();
            const times = [];
            for (let r = 0; r < NUM_VECTOR_RUNS; r++) {
              const t0 = performance.now();
              const res = await normF32GpuAsync(vecA);
              if (res != null) times.push(performance.now() - t0);
            }
            if (times.length > 0) normGpuMs = median(times);
          }
          let text = "Vector f32 (median of " + NUM_VECTOR_RUNS + " runs)\n";
          text += "add (n=" + n + "): CPU " + addCpuMs.toFixed(2) + " ms";
          if (addGpuMs > 0) text += ", GPU " + addGpuMs.toFixed(2) + " ms";
          text += "\n";
          text += "dot (n=" + n + "): CPU " + dotCpuMs.toFixed(2) + " ms";
          if (dotGpuMs > 0) text += ", GPU " + dotGpuMs.toFixed(2) + " ms";
          text += "\n";
          text += "norm (n=" + n + "): CPU " + normCpuMs.toFixed(2) + " ms";
          if (normGpuMs > 0) text += ", GPU " + normGpuMs.toFixed(2) + " ms";
          text += "\n";
          if (typeof gpuAvailable === "function" && !gpuAvailable()) text += "This browser gives no access to the graphics card.";
          outVectorCpuGpu.textContent = text;
        } catch (e) {
          outVectorCpuGpu.textContent = "Error: " + (e.message || e);
        } finally {
          vectorCpuGpuRun.disabled = false;
        }
      });
    }

    // A small sparse matrix with its CSR arrays
    const SPARSE_TRIPLETS = [[0, 0, 1], [0, 2, 2], [1, 1, 3], [2, 0, 4]];
    const drawSmall = () => drawSparseCSRDiagram("canvas-sparse-csr", 560, 260, 3, 3, SPARSE_TRIPLETS);
    drawSmall();
    new MutationObserver(drawSmall).observe(document.documentElement, { attributeFilter: ["data-theme"] });

  } catch (e) {
    const msg = (e.message || "").toLowerCase();
    showError((msg.includes("fetch") || msg.includes("import") ? needBuild + "\n\n" : "") + (e.message || String(e)));
  }
}
