// Interactive f32 vs f64 speed, memory storage, and numerical accuracy lab for #sec-precision.

import { getCanvasThemeColors } from "../shared.js";

const VALID_SIZES = [128, 256, 384];
const SCENARIOS = [
  ["harmonic", "Harmonic sum 1/k"],
  ["cancel", "Catastrophic cancellation"],
  ["quadratic", "Quadratic roots"],
  ["illcond", "Ill-conditioned 2x2 solve"],
];

function median(xs) {
  const s = [...xs].sort((a, b) => a - b);
  return s[Math.floor(s.length / 2)];
}

function mountPrecisionLab() {
  const host = document.getElementById("precision-lab-host");
  if (!host) return;

  let size = 256;
  let scenario = "harmonic";
  let bench = null;

  const root = document.createElement("div");
  root.className = "panel";
  root.style.padding = "1rem";

  // 1. Storage table.
  const storeTitle = document.createElement("h3");
  storeTitle.style.margin = "0 0 0.45rem";
  storeTitle.textContent = "1. Storage & cache-line density";
  const tableWrap = document.createElement("div");
  tableWrap.style.overflowX = "auto";
  const table = document.createElement("table");
  table.className = "matrix-table";
  table.style.cssText = "width:100%;max-width:660px;font-size:0.84rem;border-collapse:collapse;";
  const thead = document.createElement("thead");
  const hr = document.createElement("tr");
  for (const h of ["Type", "Bytes", "Values / 64 B line", "Precision digits", "1024x1024 MB", "4096x4096 MB"]) {
    const th = document.createElement("th");
    th.textContent = h;
    th.style.padding = "4px 8px";
    hr.appendChild(th);
  }
  thead.appendChild(hr);
  const tbody = document.createElement("tbody");
  for (const row of [
    ["f32 (float)", "4 B", "16", "~7 digits (eps 1.19e-7)", "4.00 MB", "64.00 MB"],
    ["f64 (double)", "8 B", "8", "~16 digits (eps 2.22e-16)", "8.00 MB", "128.00 MB"],
  ]) {
    const tr = document.createElement("tr");
    for (const cell of row) {
      const td = document.createElement("td");
      td.textContent = cell;
      td.style.padding = "4px 8px";
      tr.appendChild(td);
    }
    tbody.appendChild(tr);
  }
  table.append(thead, tbody);
  tableWrap.appendChild(table);

  // 2. Speed benchmark controls + canvas.
  const benchTitle = document.createElement("h3");
  benchTitle.style.margin = "1rem 0 0.4rem";
  benchTitle.textContent = "2. Speed benchmark (Float32Array vs Float64Array)";
  const ctrl = document.createElement("div");
  ctrl.style.cssText = "display:flex;flex-wrap:wrap;gap:0.6rem;align-items:center;margin-bottom:0.5rem;";
  const lblN = document.createElement("label");
  lblN.style.fontSize = "0.88rem";
  lblN.textContent = "Matrix N ";
  const selN = document.createElement("select");
  for (const n of VALID_SIZES) {
    const opt = document.createElement("option");
    opt.value = String(n);
    opt.textContent = `${n}x${n}`;
    if (n === size) opt.selected = true;
    selN.appendChild(opt);
  }
  lblN.appendChild(selN);
  const btnRun = document.createElement("button");
  btnRun.type = "button";
  btnRun.className = "stepper-btn stepper-btn-primary";
  btnRun.textContent = "Run f32 vs f64";
  ctrl.append(lblN, btnRun);

  const benchCanvas = document.createElement("canvas");
  benchCanvas.id = "canvas-precision-bench";
  benchCanvas.width = 560;
  benchCanvas.height = 155;
  benchCanvas.style.cssText = "width:100%;max-width:560px;height:auto;display:block;border:1px solid var(--border);border-radius:6px;";
  benchCanvas.setAttribute("aria-label", "Speed comparison chart between Float32Array and Float64Array");

  const benchOut = document.createElement("div");
  benchOut.id = "out-precision-bench";
  benchOut.style.cssText = "font-family:monospace;font-size:0.83rem;margin-top:0.45rem;";

  // 3. Numerical accuracy / stability lab.
  const accTitle = document.createElement("h3");
  accTitle.style.margin = "1rem 0 0.4rem";
  accTitle.textContent = "3. Accuracy & rounding stability";
  const accCtrl = document.createElement("div");
  accCtrl.style.cssText = "display:flex;flex-wrap:wrap;gap:0.4rem;margin-bottom:0.55rem;";
  const accBtns = [];
  for (const [key, label] of SCENARIOS) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = `stepper-btn ${key === scenario ? "stepper-btn-primary" : ""}`;
    b.textContent = label;
    b.addEventListener("click", () => {
      scenario = key;
      for (const [bk, btn] of accBtns) {
        btn.classList.toggle("stepper-btn-primary", bk === scenario);
      }
      renderAccuracy();
    });
    accBtns.push([key, b]);
    accCtrl.appendChild(b);
  }

  const errCanvas = document.createElement("canvas");
  errCanvas.id = "canvas-precision-err";
  errCanvas.width = 560;
  errCanvas.height = 170;
  errCanvas.style.cssText = "width:100%;max-width:560px;height:auto;display:block;border:1px solid var(--border);border-radius:6px;";
  errCanvas.setAttribute("aria-label", "Error comparison curve for f32, Kahan f32, and f64");

  const accOut = document.createElement("pre");
  accOut.id = "out-precision-err";
  accOut.style.cssText = "margin-top:0.5rem;font-size:0.82rem;white-space:pre-wrap;";

  root.append(storeTitle, tableWrap, benchTitle, ctrl, benchCanvas, benchOut, accTitle, accCtrl, errCanvas, accOut);
  host.appendChild(root);

  function drawBench() {
    if (!bench) return;
    const theme = getCanvasThemeColors();
    const ctx = benchCanvas.getContext("2d");
    const w = benchCanvas.width;
    const h = benchCanvas.height;
    ctx.fillStyle = theme.bg;
    ctx.fillRect(0, 0, w, h);

    const groups = [
      { label: "Dot (1M)", f32: bench.dot32, f64: bench.dot64 },
      { label: `MatVec (${bench.n})`, f32: bench.mv32, f64: bench.mv64 },
      { label: `MatMul (${bench.n})`, f32: bench.mm32, f64: bench.mm64 },
    ];
    const maxV = Math.max(...groups.flatMap((g) => [g.f32, g.f64]), 0.01);
    const barW = w - 210;

    groups.forEach((g, idx) => {
      const y0 = 26 + idx * 42;
      ctx.fillStyle = theme.stroke;
      ctx.font = "600 11px system-ui, sans-serif";
      ctx.fillText(g.label, 12, y0 + 18);
      const w32 = Math.max(5, (g.f32 / maxV) * barW);
      const w64 = Math.max(5, (g.f64 / maxV) * barW);
      ctx.fillStyle = "#0d6efd";
      ctx.fillRect(118, y0, w32, 13);
      ctx.fillStyle = "#fd7e14";
      ctx.fillRect(118, y0 + 16, w64, 13);
      ctx.fillStyle = theme.stroke;
      ctx.font = "11px monospace";
      ctx.fillText(`${g.f32.toFixed(2)} ms`, 124 + w32, y0 + 11);
      ctx.fillText(`${g.f64.toFixed(2)} ms`, 124 + w64, y0 + 27);
    });

    ctx.fillStyle = "#0d6efd";
    ctx.fillRect(12, 8, 12, 8);
    ctx.fillStyle = theme.stroke;
    ctx.font = "600 11px system-ui, sans-serif";
    ctx.fillText("f32 (Float32Array)", 28, 16);
    ctx.fillStyle = "#fd7e14";
    ctx.fillRect(156, 8, 12, 8);
    ctx.fillStyle = theme.stroke;
    ctx.fillText("f64 (Float64Array)", 172, 16);
  }

  function runBench() {
    const n = VALID_SIZES.includes(size) ? size : 256;
    const len = 1_000_000;
    const a32 = new Float32Array(len);
    const b32 = new Float32Array(len);
    const a64 = new Float64Array(len);
    const b64 = new Float64Array(len);
    for (let i = 0; i < len; i++) {
      const v = (i % 101) * 0.009;
      a32[i] = v; b32[i] = 1.0 - v * 0.5;
      a64[i] = v; b64[i] = 1.0 - v * 0.5;
    }

    const dot = (u, v) => {
      let s = 0;
      for (let i = 0; i < u.length; i++) s += u[i] * v[i];
      return s;
    };
    const mat32 = new Float32Array(n * n);
    const mat64 = new Float64Array(n * n);
    const x32 = new Float32Array(n);
    const x64 = new Float64Array(n);
    const y32 = new Float32Array(n);
    const y64 = new Float64Array(n);
    const c32 = new Float32Array(n * n);
    const c64 = new Float64Array(n * n);
    for (let i = 0; i < n * n; i++) { mat32[i] = (i % 31) * 0.03; mat64[i] = mat32[i]; }
    for (let i = 0; i < n; i++) { x32[i] = 0.5 + (i % 7) * 0.1; x64[i] = x32[i]; }

    const mv = (m, x, y) => {
      for (let i = 0; i < n; i++) {
        let s = 0;
        const off = i * n;
        for (let j = 0; j < n; j++) s += m[off + j] * x[j];
        y[i] = s;
      }
    };
    const mm = (a, b, c) => {
      const mSize = Math.min(n, 160);
      for (let i = 0; i < mSize; i++) {
        for (let k = 0; k < mSize; k++) {
          const aik = a[i * n + k];
          const bOff = k * n;
          const cOff = i * n;
          for (let j = 0; j < mSize; j++) c[cOff + j] += aik * b[bOff + j];
        }
      }
    };

    const tDot32 = [], tDot64 = [], tMv32 = [], tMv64 = [], tMm32 = [], tMm64 = [];
    for (let r = 0; r < 5; r++) {
      let t0 = performance.now(); dot(a32, b32); tDot32.push(performance.now() - t0);
      t0 = performance.now(); dot(a64, b64); tDot64.push(performance.now() - t0);
      t0 = performance.now(); for (let k = 0; k < 20; k++) mv(mat32, x32, y32); tMv32.push(performance.now() - t0);
      t0 = performance.now(); for (let k = 0; k < 20; k++) mv(mat64, x64, y64); tMv64.push(performance.now() - t0);
      t0 = performance.now(); mm(mat32, mat32, c32); tMm32.push(performance.now() - t0);
      t0 = performance.now(); mm(mat64, mat64, c64); tMm64.push(performance.now() - t0);
    }

    bench = {
      n,
      dot32: median(tDot32),
      dot64: median(tDot64),
      mv32: median(tMv32),
      mv64: median(tMv64),
      mm32: median(tMm32),
      mm64: median(tMm64),
    };
    const mem32 = (n * n * 4 / 1024).toFixed(0);
    const mem64 = (n * n * 8 / 1024).toFixed(0);
    benchOut.textContent =
      `Matrix ${n}x${n} memory: f32 = ${mem32} KB vs f64 = ${mem64} KB (2.0x smaller)  |  ` +
      `MatMul timings use JS IEEE-754 double arithmetic; Float32Array cuts memory traffic in half (even larger gains in WASM SIMD / GPU).`;
    drawBench();
  }

  function renderAccuracy() {
    const theme = getCanvasThemeColors();
    const ctx = errCanvas.getContext("2d");
    const w = errCanvas.width;
    const h = errCanvas.height;
    ctx.fillStyle = theme.bg;
    ctx.fillRect(0, 0, w, h);

    const pad = { l: 54, r: 18, t: 24, b: 30 };
    const pw = w - pad.l - pad.r;
    const ph = h - pad.t - pad.b;

    const plotCurve = (xs, errs32, errsKahan, title, xLabel) => {
      const logMin = -10;
      const logMax = 0;
      const toX = (i) => pad.l + (i / (xs.length - 1)) * pw;
      const toY = (e) => {
        const lg = Math.max(logMin, Math.min(logMax, Math.log10(Math.max(e, 1e-12))));
        return pad.t + ph - ((lg - logMin) / (logMax - logMin)) * ph;
      };
      ctx.strokeStyle = theme.stroke;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(pad.l, pad.t); ctx.lineTo(pad.l, pad.t + ph); ctx.lineTo(w - pad.r, pad.t + ph);
      ctx.stroke();

      const drawLine = (vals, color) => {
        ctx.strokeStyle = color;
        ctx.lineWidth = 2.2;
        ctx.beginPath();
        vals.forEach((v, i) => (i === 0 ? ctx.moveTo(toX(i), toY(v)) : ctx.lineTo(toX(i), toY(v))));
        ctx.stroke();
      };
      drawLine(errs32, "#ef4444");
      if (errsKahan) drawLine(errsKahan, "#0d6efd");

      ctx.fillStyle = theme.stroke;
      ctx.font = "600 11px system-ui, sans-serif";
      ctx.fillText(title, pad.l, 15);
      ctx.font = "10px monospace";
      ctx.fillText("1e0", 22, toY(1) + 4);
      ctx.fillText("1e-5", 16, toY(1e-5) + 4);
      ctx.fillText("1e-10", 12, toY(1e-10) + 4);
      ctx.fillText(xLabel, w - pad.r - 120, h - 8);
    };

    if (scenario === "harmonic") {
      const counts = [1000, 10000, 50000, 200000, 500000, 1000000];
      const e32 = [];
      const ek = [];
      let lastLine = "";
      for (const m of counts) {
        let s64 = 0;
        let s32 = Math.fround(0);
        let sk = Math.fround(0);
        let comp = Math.fround(0);
        for (let k = 1; k <= m; k++) {
          s64 += 1 / k;
          const term = Math.fround(1 / k);
          s32 = Math.fround(s32 + term);
          const y = Math.fround(term - comp);
          const t = Math.fround(sk + y);
          comp = Math.fround(Math.fround(t - sk) - y);
          sk = t;
        }
        e32.push(Math.abs(s32 - s64) / s64);
        ek.push(Math.abs(sk - s64) / s64);
        lastLine = `N=${m.toLocaleString()}: f64=${s64.toFixed(9)}  f32=${s32.toFixed(9)} (rel ${e32[e32.length - 1].toExponential(2)})  Kahan f32=${sk.toFixed(9)} (rel ${ek[ek.length - 1].toExponential(2)})`;
      }
      plotCurve(counts, e32, ek, "Relative error vs N: naive f32 (red) vs Kahan f32 (blue)", "N = 1e3 .. 1e6");
      accOut.textContent = lastLine;
    } else if (scenario === "cancel") {
      const exps = [1, 2, 3, 4, 5, 6, 7];
      const e32 = [];
      let lines = [];
      for (const p of exps) {
        const x = Math.pow(10, p);
        const exact = 1 / (Math.sqrt(x * x + 1) + x);
        const x32 = Math.fround(x);
        const naive32 = Math.fround(Math.sqrt(Math.fround(Math.fround(x32 * x32) + 1)) - x32);
        const err = Math.abs(naive32 - exact) / exact;
        e32.push(err);
        if (p === 3 || p === 4 || p === 6) {
          lines.push(`x=1e${p}: exact=${exact.toExponential(4)}  naive f32=${naive32.toExponential(4)}  rel err=${err.toExponential(2)}`);
        }
      }
      plotCurve(exps, e32, null, "sqrt(x^2+1) - x: catastrophic cancellation in f32", "x = 1e1 .. 1e7");
      accOut.textContent = lines.join("\n");
    } else if (scenario === "quadratic") {
      const bs = [1e1, 1e2, 1e3, 1e4, 1e5, 1e6];
      const e32 = [];
      const eStable = [];
      for (const b of bs) {
        const exact = 2 / (b + Math.sqrt(b * b - 4));
        const bf = Math.fround(b);
        const disc = Math.fround(Math.sqrt(Math.fround(Math.fround(bf * bf) - 4)));
        const rNaive = Math.fround(Math.fround(bf - disc) / 2);
        const rSafe = Math.fround(2 / Math.fround(bf + disc));
        e32.push(Math.abs(rNaive - exact) / exact);
        eStable.push(Math.abs(rSafe - exact) / exact);
      }
      plotCurve(bs, e32, eStable, "Small root of x^2 - b*x + 1 = 0: naive f32 (red) vs Citardauq (blue)", "b = 1e1 .. 1e6");
      accOut.textContent = `At b=1e6: naive f32 rel err = ${e32[e32.length - 1].toExponential(2)} (loses all digits)  |  Citardauq 2/(b+sqrt(d)) rel err = ${eStable[eStable.length - 1].toExponential(2)}`;
    } else {
      const epsList = [1e-1, 1e-2, 1e-3, 1e-4, 1e-5, 1e-6];
      const e32 = [];
      const e64 = [];
      for (const eps of epsList) {
        // System: [1, 1; 1, 1 + eps] * [1; 1] = [2; 2 + eps]
        const ef = Math.fround(eps);
        const rhs2 = Math.fround(2 + ef);
        const x2_32 = Math.fround(Math.fround(rhs2 - 2) / ef);
        const x2_64 = ((2 + eps) - 2) / eps;
        e32.push(Math.abs(x2_32 - 1));
        e64.push(Math.abs(x2_64 - 1));
      }
      plotCurve(epsList, e32, e64, "Ill-conditioned 2x2 solve (cond ~ 4/eps): f32 (red) vs f64 (blue)", "eps = 1e-1 .. 1e-6");
      accOut.textContent = `At eps=1e-6 (cond ~ 4e6): f32 err = ${e32[e32.length - 1].toExponential(2)}  |  f64 err = ${e64[e64.length - 1].toExponential(2)}`;
    }
  }

  selN.addEventListener("change", () => {
    const parsed = Number(selN.value);
    size = VALID_SIZES.includes(parsed) ? parsed : 256;
    runBench();
  });
  btnRun.addEventListener("click", runBench);
  new MutationObserver(() => { drawBench(); renderAccuracy(); }).observe(document.documentElement, { attributeFilter: ["data-theme"] });
  runBench();
  renderAccuracy();
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", mountPrecisionLab);
else mountPrecisionLab();
