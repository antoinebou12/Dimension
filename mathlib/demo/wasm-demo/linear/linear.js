/**
 * mathlib WASM demo — Linear algebra (vector, matrix, storage, Cholesky, SVD, LU).
 */
import {
  initLib, byId, showError, needHttp, needBuild,
  bindExampleSelector, scaleToCanvas, renderMatrixHTML, renderMatrixHTMLWithColors, drawVectorBarsGeneric,
  getCanvasThemeColors, drawSparseCSRDiagram,
} from "../shared.js";

if (window.location.protocol === "file:") {
  showError(needHttp);
  const out = byId("out-vector");
  if (out) { out.className = "error"; out.textContent = needHttp; }
} else {
  try {
    const lib = await initLib();
    const { WasmMatrix, WasmMatrix32, WasmVector, WasmCholesky, WasmLu, WasmQr } = lib;
    const initGpuAsync = lib.initGpuAsync;
    const gpuAvailable = lib.gpuAvailable;
    const gpuMatmulAvailable = typeof lib.gpuMatmulAvailable === "function" ? lib.gpuMatmulAvailable : null;

    // —— Vector add, dot, norm ——
    const VECTOR_EXAMPLES = [
      { a: [1, 2, 3], b: [4, 5, 6] },
      { a: [0, 1], b: [1, 0] },
      { a: [1, 0, 0], b: [0, 1, 0] },
    ];
    const vectorResults = VECTOR_EXAMPLES.map((ex) => {
      const a = WasmVector.fromArray(ex.a);
      const b = WasmVector.fromArray(ex.b);
      const c = a.add(b).toArray();
      let dot = "—";
      try {
        const d = a.dot(b);
        if (typeof d === "number") dot = d.toFixed(4);
      } catch (_) {}
      return { a: ex.a, b: ex.b, c, dot, normA: a.norm().toFixed(4), normB: b.norm().toFixed(4) };
    });
    function updateVectorOutput(i) {
      const r = vectorResults[i];
      let text = "a = [" + r.a.join(", ") + "]\nb = [" + r.b.join(", ") + "]\na + b = [" + r.c.join(", ") + "]";
      text += "\n\ndot(a, b) = " + r.dot + ", norm(a) = " + r.normA + ", norm(b) = " + r.normB;
      byId("out-vector").textContent = text;
      drawVectorBarsGeneric("canvas-vector", r.c);
    }
    bindExampleSelector("vector-examples", ["Example 1", "Example 2", "Example 3"], updateVectorOutput);
    updateVectorOutput(0);

    if (typeof gpuAvailable === "function") {
      const gpuVectorStatus = byId("gpu-vector-status");
      const gpuVectorBackend = byId("gpu-vector-backend");
      if (gpuVectorStatus && gpuVectorBackend) {
        gpuVectorStatus.style.display = "block";
        gpuVectorBackend.textContent = gpuAvailable() ? "Backend: GPU" : "Backend: CPU";
      }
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

    // —— Matrix × Vector ——
    const MATRIX_VECTOR_EXAMPLES = [
      { label: "Identity × v", A: [1, 0, 0, 0, 1, 0, 0, 0, 1], rows: 3, cols: 3, v: [1, 2, 3] },
      { label: "Scale 2×", A: [2, 0, 0, 2], rows: 2, cols: 2, v: [3, 4] },
      { label: "Rotate 90°", A: [0, 1, -1, 0], rows: 2, cols: 2, v: [1, 0] },
      { label: "Linear combo", A: [1, 0, 1, 0, 1, 1, 0, 0, 1], rows: 3, cols: 3, v: [1, 1, 1] },
    ];
    const matrixVectorResults = MATRIX_VECTOR_EXAMPLES.map((ex) => {
      const A = WasmMatrix.fromArray(ex.rows, ex.cols, ex.A);
      const v = WasmVector.fromArray(ex.v);
      const result = A.mulVector(v);
      return { ...ex, A, result: result ? result.toArray() : [] };
    });
    bindExampleSelector("matrix-vector-examples", MATRIX_VECTOR_EXAMPLES.map((e) => e.label), (i) => {
      const r = matrixVectorResults[i];
      const resStr = r.result.map((x) => Number(x).toFixed(2)).join(", ");
      byId("out-matrix-vector").innerHTML =
        "A:" + renderMatrixHTMLWithColors(r.rows, r.cols, r.A.toArray(), { colorBy: "value" }) +
        "v: [" + r.v.join(", ") + "]<sup>T</sup><br>y = A×v: [" + resStr + "]<sup>T</sup>";
      drawVectorBarsGeneric("canvas-matrix-vector", r.result);
    });
    (() => {
      const r = matrixVectorResults[0];
      const resStr = r.result.map((x) => Number(x).toFixed(2)).join(", ");
      byId("out-matrix-vector").innerHTML =
        "A:" + renderMatrixHTMLWithColors(r.rows, r.cols, r.A.toArray(), { colorBy: "value" }) +
        "v: [" + r.v.join(", ") + "]<sup>T</sup><br>y = A×v: [" + resStr + "]<sup>T</sup>";
      drawVectorBarsGeneric("canvas-matrix-vector", r.result);
    })();

    // —— Solve Ax = b (general) ——
    const SOLVE_EXAMPLES = [
      { A: [2, 1, 1, 2], b: [3, 3], rows: 2, cols: 2 },
      { A: [1, 1, 1, -1], b: [2, 0], rows: 2, cols: 2 },
      { A: [3, 0, 0, 0, 2, 0, 0, 0, 1], b: [6, 4, 1], rows: 3, cols: 3 },
    ];
    const solveResults = SOLVE_EXAMPLES.map((ex) => {
      try {
        const A = WasmMatrix.fromArray(ex.rows, ex.cols, ex.A);
        const b = WasmVector.fromArray(ex.b);
        const x = A.solve(b);
        return { ...ex, A, b: ex.b, x: x ? x.toArray() : [], err: null };
      } catch (e) {
        return { ...ex, A: null, b: ex.b, x: [], err: e.message || String(e) };
      }
    });
    function updateSolveOutput(i) {
      const r = solveResults[i];
      const outSolve = byId("out-solve");
      const canvasSolveX = byId("canvas-solve-x");
      if (!outSolve) return;
      if (r.err) {
        outSolve.textContent = "Error: " + r.err;
        if (canvasSolveX) drawVectorBarsGeneric("canvas-solve-x", []);
        return;
      }
      const xStr = r.x.map((v) => Number(v).toFixed(4)).join(", ");
      outSolve.innerHTML =
        "<div class=\"matrix-block\"><strong>A (" + r.rows + "×" + r.cols + "):</strong>" +
        renderMatrixHTMLWithColors(r.rows, r.cols, r.A.toArray(), { colorBy: "value" }) + "</div>" +
        "<div class=\"vector-inline\"><strong>b:</strong> [" + r.b.map((v) => Number(v).toFixed(2)).join(", ") + "]</div>" +
        "<div class=\"vector-inline\"><strong>x (solution):</strong> [" + xStr + "]</div>";
      if (canvasSolveX) drawVectorBarsGeneric("canvas-solve-x", r.x);
    }
    bindExampleSelector("solve-examples", ["2×2 (x=[1,1])", "2×2 (x=[1,1], LU)", "3×3 diagonal"], updateSolveOutput);
    updateSolveOutput(0);

    // Custom live 2x2 solver powered by WasmMatrix.solve, with geometric line-intersection plot.
    const csIds = ["cs-a00", "cs-a01", "cs-a10", "cs-a11", "cs-b0", "cs-b1"];
    const csInputs = csIds.map((id) => byId(id));
    function drawCustomSolveLines(a00, a01, a10, a11, b0, b1, sol) {
      const canvas = byId("canvas-custom-solve");
      if (!canvas) return;
      const ctx = canvas.getContext("2d");
      const w = canvas.width;
      const h = canvas.height;
      const dark = document.documentElement.getAttribute("data-theme") === "dark";
      ctx.clearRect(0, 0, w, h);
      ctx.fillStyle = dark ? "#25262b" : "#ffffff";
      ctx.fillRect(0, 0, w, h);

      const cx = sol ? sol[0] : 0;
      const cy = sol ? sol[1] : 0;
      const span = Math.max(3, Math.abs(cx) + 2, Math.abs(cy) + 2);
      const sx = (x) => w * 0.5 + ((x - cx * 0.5) / span) * (w * 0.42);
      const sy = (y) => h * 0.5 - ((y - cy * 0.5) / span) * (h * 0.42);

      // Subtle grid and axes
      ctx.strokeStyle = dark ? "rgba(255,255,255,0.12)" : "rgba(0,0,0,0.1)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(0, sy(0)); ctx.lineTo(w, sy(0));
      ctx.moveTo(sx(0), 0); ctx.lineTo(sx(0), h);
      ctx.stroke();

      const drawEq = (a, b, rhs, color) => {
        ctx.strokeStyle = color;
        ctx.lineWidth = 2.2;
        ctx.beginPath();
        if (Math.abs(b) > 1e-6) {
          const xMin = cx * 0.5 - span * 1.4;
          const xMax = cx * 0.5 + span * 1.4;
          ctx.moveTo(sx(xMin), sy((rhs - a * xMin) / b));
          ctx.lineTo(sx(xMax), sy((rhs - a * xMax) / b));
        } else if (Math.abs(a) > 1e-6) {
          const xv = rhs / a;
          ctx.moveTo(sx(xv), 0);
          ctx.lineTo(sx(xv), h);
        }
        ctx.stroke();
      };
      drawEq(a00, a01, b0, dark ? "#60a5fa" : "#0d6efd");
      drawEq(a10, a11, b1, dark ? "#fb923c" : "#fd7e14");

      if (sol) {
        ctx.fillStyle = "#16a34a";
        ctx.beginPath();
        ctx.arc(sx(sol[0]), sy(sol[1]), 5, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = dark ? "#e9ecef" : "#212529";
        ctx.font = "600 11px ui-monospace, monospace";
        ctx.fillText(`(${sol[0].toFixed(2)}, ${sol[1].toFixed(2)})`, sx(sol[0]) + 8, sy(sol[1]) - 8);
      }
    }
    function updateCustomSolve() {
      const out = byId("out-custom-solve");
      if (!out || csInputs.some((el) => !el)) return;
      const [a00, a01, a10, a11, b0, b1] = csInputs.map((el) => Number(el.value));
      const det = a00 * a11 - a01 * a10;
      const frob2 = a00 * a00 + a01 * a01 + a10 * a10 + a11 * a11;
      const condApprox = Math.abs(det) > 1e-10 ? frob2 / Math.abs(det) : Infinity;
      try {
        // Column-major layout for WasmMatrix.fromArray(rows, cols, data).
        const A = WasmMatrix.fromArray(2, 2, [a00, a10, a01, a11]);
        const b = WasmVector.fromArray([b0, b1]);
        const x = A.solve(b).toArray();
        const r0 = a00 * x[0] + a01 * x[1] - b0;
        const r1 = a10 * x[0] + a11 * x[1] - b1;
        const res = Math.hypot(r0, r1);
        out.textContent = `det(A) = ${det.toFixed(4)}   k ~ ${Number.isFinite(condApprox) ? condApprox.toFixed(2) : "inf"}   x = [${x[0].toFixed(4)}, ${x[1].toFixed(4)}]   ||Ax - b||_2 = ${res.toExponential(2)}`;
        drawCustomSolveLines(a00, a01, a10, a11, b0, b1, x);
      } catch (e) {
        out.textContent = `det(A) = ${det.toFixed(4)}   singular / error: ${e.message || e}`;
        drawCustomSolveLines(a00, a01, a10, a11, b0, b1, null);
      }
    }
    for (const el of csInputs) if (el) el.addEventListener("input", updateCustomSolve);
    updateCustomSolve();

    // —— Damped least squares ——
    const DAMPED_EXAMPLES = [
      { A: [1, 0, 1, 0, 1, 1], rows: 3, cols: 2, b: [1, 2, 3] },
      { A: [1, 0, 0, 1, 1, 1], rows: 3, cols: 2, b: [1, 1, 2] },
      { A: [1, 1, 1, 1, 2, 3], rows: 3, cols: 2, b: [1, 2, 2], lineFit: true },
    ];
    const dampedLambdaEl = byId("damped-lambda");
    const dampedLambdaValueEl = byId("damped-lambda-value");
    const outDamped = byId("out-damped");
    let currentDampedExampleIndex = 0;
    function updateDampedOutput() {
      const lambdaSq = parseFloat(dampedLambdaEl?.value || "1", 10);
      if (dampedLambdaValueEl) dampedLambdaValueEl.textContent = lambdaSq.toFixed(1);
      const ex = DAMPED_EXAMPLES[currentDampedExampleIndex];
      if (!ex || !outDamped) return;
      try {
        const A = WasmMatrix.fromArray(ex.rows, ex.cols, ex.A);
        const b = WasmVector.fromArray(ex.b);
        const x = typeof A.dampedLeastSquares === "function"
          ? A.dampedLeastSquares(b, lambdaSq)
          : null;
        if (!x) {
          outDamped.textContent = "dampedLeastSquares not available (rebuild with wasm).";
          drawVectorBarsGeneric("canvas-damped-x", []);
          return;
        }
        const xArr = x.toArray();
        const xStr = xArr.map((v) => Number(v).toFixed(4)).join(", ");
        outDamped.innerHTML =
          "<div class=\"matrix-block\"><strong>A (" + ex.rows + "×" + ex.cols + "):</strong>" +
          renderMatrixHTMLWithColors(ex.rows, ex.cols, ex.A, { colorBy: "value" }) + "</div>" +
          "<div class=\"vector-inline\"><strong>b:</strong> [" + ex.b.map((v) => Number(v).toFixed(2)).join(", ") + "]</div>" +
          "<div class=\"vector-inline\"><strong>λ²:</strong> " + lambdaSq.toFixed(2) + "</div>" +
          "<div class=\"vector-inline\"><strong>x:</strong> [" + xStr + "]</div>";
        drawVectorBarsGeneric("canvas-damped-x", xArr);
        const linefitWrap = byId("damped-linefit-wrap");
        const linefitCanvas = byId("canvas-damped-linefit");
        if (ex.lineFit && linefitWrap && linefitCanvas && xArr.length >= 2) {
          linefitWrap.style.display = "block";
          const ctx = linefitCanvas.getContext("2d");
          const w = linefitCanvas.width;
          const h = linefitCanvas.height;
          const pad = 24;
          const intercept = xArr[0];
          const slope = xArr[1];
          const t = [1, 2, 3];
          const y = ex.b;
          const xMin = 0.5, xMax = 3.5, yMin = Math.min(0, ...y) - 0.5, yMax = Math.max(...y) + 0.5;
          const scaleX = (v) => pad + ((v - xMin) / (xMax - xMin)) * (w - 2 * pad);
          const scaleY = (v) => h - pad - ((v - yMin) / (yMax - yMin)) * (h - 2 * pad);
          ctx.fillStyle = "#fff";
          ctx.fillRect(0, 0, w, h);
          ctx.strokeStyle = "#333";
          ctx.beginPath();
          ctx.moveTo(scaleX(xMin), scaleY(intercept + slope * xMin));
          ctx.lineTo(scaleX(xMax), scaleY(intercept + slope * xMax));
          ctx.stroke();
          ctx.fillStyle = "#0d6efd";
          for (let i = 0; i < t.length; i++) {
            ctx.beginPath();
            ctx.arc(scaleX(t[i]), scaleY(y[i]), 5, 0, Math.PI * 2);
            ctx.fill();
          }
        } else if (linefitWrap) {
          linefitWrap.style.display = "none";
        }
      } catch (e) {
        outDamped.textContent = "Error: " + (e.message || e);
        drawVectorBarsGeneric("canvas-damped-x", []);
      }
    }
    if (dampedLambdaEl) {
      dampedLambdaEl.addEventListener("input", updateDampedOutput);
    }
    bindExampleSelector("damped-examples", ["3×2 overdetermined", "3×2 (1,1,2)", "Line fit (t=1,2,3)"], (i) => {
      currentDampedExampleIndex = i;
      updateDampedOutput();
    });
    updateDampedOutput();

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

    // —— Cholesky ——
    const CHOLESKY_EXAMPLES = [
      { A: [4, 2, 2, 3], b: [6, 5], rows: 2, cols: 2 },
      { A: [1, 0, 0, 4], b: [1, 8], rows: 2, cols: 2 },
      { A: [1, 1, 1, 1, 1, 5, 5, 5, 1, 5, 14, 14, 1, 5, 14, 15], b: [4, 14, 32, 33], rows: 4, cols: 4 },
    ];
    const choleskyResults = CHOLESKY_EXAMPLES.map((ex) => {
      const rows = ex.rows ?? 2;
      const cols = ex.cols ?? 2;
      const A = WasmMatrix.fromArray(rows, cols, ex.A);
      const b = WasmVector.fromArray(ex.b);
      const chol = new WasmCholesky(A);
      return { A, b: ex.b, L: chol.getL(), x: chol.solve(b).toArray(), rows, cols };
    });
    function updateCholeskyOutput(i) {
      const r = choleskyResults[i];
      const rows = r.rows;
      const cols = r.cols;
      const aArr = r.A.toArray();
      const lArr = r.L.toArray();
      let ltBlock = "";
      if (rows === 4 && cols === 4) {
        const ltArr = [];
        for (let j = 0; j < cols; j++)
          for (let i = 0; i < rows; i++)
            ltArr.push(lArr[i * rows + j]);
        ltBlock = "<div class=\"matrix-block\"><strong>L<sup>T</sup>:</strong>" +
          renderMatrixHTMLWithColors(rows, cols, ltArr, { colorBy: "structure", structure: "upper", decimals: 0 }) + "</div>";
      }
      byId("out-cholesky").innerHTML =
        "<div class=\"matrix-block\"><strong>A (" + rows + "×" + cols + " SPD):</strong>" +
          renderMatrixHTMLWithColors(rows, cols, aArr, { colorBy: "value", decimals: 0 }) + "</div>" +
        "<div class=\"matrix-block\"><strong>L (Cholesky):</strong>" +
          renderMatrixHTMLWithColors(rows, cols, lArr, { colorBy: "structure", structure: "lower", decimals: 0 }) + "</div>" +
        ltBlock +
        "<div class=\"vector-inline\"><strong>b:</strong> [" + r.b.map((x) => x.toFixed(2)).join(", ") + "]</div>" +
        "<div class=\"vector-inline\"><strong>x (solution):</strong> [" + r.x.map((x) => x.toFixed(4)).join(", ") + "]</div>";
      drawVectorBarsGeneric("canvas-cholesky-x", r.x);
    }
    bindExampleSelector("cholesky-examples", ["Example 1", "Example 2", "Example 3 (4×4)"], updateCholeskyOutput);
    updateCholeskyOutput(0);

    // —— SVD ——
    const SVD_EXAMPLES = [
      { data: [1, 0, 0, 1, 1, 1], rows: 3, cols: 2 },
      { data: [1, 2, 3, 4, 5, 6], rows: 2, cols: 3 },
    ];
    const outSvdEl = byId("out-svd");
    if (outSvdEl) outSvdEl.textContent = "Computing…";
    const svdResults = await Promise.all(SVD_EXAMPLES.map(async (ex) => {
      const M = WasmMatrix.fromArray(ex.rows, ex.cols, ex.data);
      const svd = typeof M.svdEconAsync === "function" ? await M.svdEconAsync() : M.svdEcon();
      return { sigma: svd.getSigma().toArray(), u: svd.getU(), v: svd.getV(), M, rows: ex.rows, cols: ex.cols };
    }));
    function updateSvdOutput(i) {
      const r = svdResults[i];
      const mArr = r.M.toArray();
      const uArr = r.u.toArray();
      const vArr = r.v.toArray();
      byId("out-svd").innerHTML =
        "<div class=\"matrix-block\"><strong>M (input " + r.rows + "×" + r.cols + "):</strong>" +
          renderMatrixHTMLWithColors(r.rows, r.cols, mArr, { colorBy: "value" }) + "</div>" +
        "<div class=\"matrix-block\"><strong>U (" + r.u.rows + "×" + r.u.cols + "):</strong>" +
          renderMatrixHTMLWithColors(r.u.rows, r.u.cols, uArr, { colorBy: "value" }) + "</div>" +
        "<div class=\"vector-inline\"><strong>σ:</strong> [" + r.sigma.map((x) => x.toFixed(4)).join(", ") + "]</div>" +
        "<div class=\"matrix-block\"><strong>V (" + r.v.rows + "×" + r.v.cols + "):</strong>" +
          renderMatrixHTMLWithColors(r.v.rows, r.v.cols, vArr, { colorBy: "value" }) + "</div>";
      drawVectorBarsGeneric("canvas-svd-sigma", r.sigma);
    }
    bindExampleSelector("svd-examples", ["Example 1", "Example 2"], updateSvdOutput);
    updateSvdOutput(0);

    // —— LU ——
    const LU_EXAMPLES = [
      { A: [1, 1, 1, -1], b: [2, 0], rows: 2, cols: 2 },
      { A: [2, 1, 1, 1], b: [4, 3], rows: 2, cols: 2 },
      { A: [1, 0, 1, 2, 2, 0, 0, 1, 1], b: [1, 2, 2], rows: 3, cols: 3 },
      { A: [2, 1, 0, 0, 1, 2, 1, 0, 0, 1, 2, 1, 0, 0, 1, 2], b: [1, 2, 3, 4], rows: 4, cols: 4 },
    ];
    const luResults = LU_EXAMPLES.map((ex) => {
      const rows = ex.rows ?? 2;
      const cols = ex.cols ?? 2;
      const A = WasmMatrix.fromArray(rows, cols, ex.A);
      const b = WasmVector.fromArray(ex.b);
      const lu = new WasmLu(A);
      const x = lu.solve(b).toArray();
      return { A, b: ex.b, x, rows, cols };
    });
    function updateLuOutput(i) {
      const r = luResults[i];
      const rows = r.rows;
      const cols = r.cols;
      byId("out-lu").innerHTML =
        "<div class=\"matrix-block\"><strong>A (" + rows + "×" + cols + "):</strong>" +
          renderMatrixHTMLWithColors(rows, cols, r.A.toArray(), { colorBy: "value" }) + "</div>" +
        "<div class=\"vector-inline\"><strong>b:</strong> [" + r.b.map((x) => Number(x).toFixed(2)).join(", ") + "]</div>" +
        "<div class=\"vector-inline\"><strong>x (solution):</strong> [" + r.x.map((x) => x.toFixed(4)).join(", ") + "]</div>";
      drawVectorBarsGeneric("canvas-lu-x", r.x);
    }
    bindExampleSelector("lu-examples", ["Example 1", "Example 2", "Example 3 (3×3)", "Example 4 (4×4)"], updateLuOutput);
    updateLuOutput(0);

    // —— QR ——
    const QR_EXAMPLES = [
      { A: [1, 0, 0, 1], b: [1, 1], rows: 2, cols: 2 },
      { A: [1, 1, 0, 1, 0, 1], b: [1, 1, 1], rows: 3, cols: 2 },
      { A: [1, 0, 1, 2, 2, 0, 0, 1, 1], b: [1, 2, 2], rows: 3, cols: 3 },
    ];
    const qrResults = QR_EXAMPLES.map((ex) => {
      try {
        const A = WasmMatrix.fromArray(ex.rows, ex.cols, ex.A);
        const b = WasmVector.fromArray(ex.b);
        const qr = new WasmQr(A);
        const x = qr.solve(b).toArray();
        const Q = qr.getQ();
        const R = qr.getR();
        return { A, b: ex.b, x, Q: Q.toArray(), R: R.toArray(), rows: ex.rows, cols: ex.cols, qRows: Q.rows, qCols: Q.cols, rRows: R.rows, rCols: R.cols, err: null };
      } catch (e) {
        return { ...ex, err: e.message };
      }
    });
    function updateQrOutput(i) {
      const r = qrResults[i];
      if (r.err) {
        byId("out-qr").innerHTML = "<span class=\"error\">" + r.err + "</span>";
        return;
      }
      byId("out-qr").innerHTML =
        "<div class=\"matrix-block\"><strong>A (" + r.rows + "×" + r.cols + "):</strong>" +
          renderMatrixHTMLWithColors(r.rows, r.cols, r.A.toArray(), { colorBy: "value" }) + "</div>" +
        "<div class=\"matrix-block\"><strong>Q:</strong>" +
          renderMatrixHTMLWithColors(r.qRows, r.qCols, r.Q, { colorBy: "value", decimals: 3 }) + "</div>" +
        "<div class=\"matrix-block\"><strong>R:</strong>" +
          renderMatrixHTMLWithColors(r.rRows, r.rCols, r.R, { colorBy: "value", decimals: 3 }) + "</div>" +
        "<div class=\"vector-inline\"><strong>b:</strong> [" + r.b.map((x) => Number(x).toFixed(2)).join(", ") + "]</div>" +
        "<div class=\"vector-inline\"><strong>x (least-squares):</strong> [" + r.x.map((x) => x.toFixed(4)).join(", ") + "]</div>";
      drawVectorBarsGeneric("canvas-qr-x", r.x);
    }
    if (typeof WasmQr !== "undefined") {
      bindExampleSelector("qr-examples", ["QR 2×2", "QR 3×2 (tall)", "QR 3×3"], updateQrOutput);
      updateQrOutput(0);
    } else {
      byId("out-qr").innerHTML = "<span class=\"error\">WasmQr not available (rebuild with wasm)</span>";
    }

    // A small sparse matrix with its CSR arrays
    const SPARSE_TRIPLETS = [[0, 0, 1], [0, 2, 2], [1, 1, 3], [2, 0, 4]];
    const drawSmall = () => drawSparseCSRDiagram("canvas-sparse-csr", 560, 260, 3, 3, SPARSE_TRIPLETS);
    drawSmall();
    new MutationObserver(drawSmall).observe(document.documentElement, { attributeFilter: ["data-theme"] });

  } catch (e) {
    const msg = (e.message || "").toLowerCase();
    const out = byId("out-vector");
    if (out) { out.className = "error"; out.textContent = "Error: " + (e.message || String(e)); }
    showError((msg.includes("fetch") || msg.includes("import") ? needBuild + "\n\n" : "") + (e.message || String(e)));
  }
}
