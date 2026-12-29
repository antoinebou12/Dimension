/**
 * mathlib WASM demo: Numerical roots, quadrature, differentiation, and ODEs (Euler, RK4, BDF1, BDF2).
 */
import {
  initLib,
  byId,
  showError,
  needBuild,
  needRebuild,
  getCanvasThemeColors,
  bindExampleSelector,
} from "../shared.js";

function makeTable(headers, rows) {
  const table = document.createElement("table");
  table.className = "matrix-table";
  table.style.cssText = "width:100%;max-width:620px;font-size:0.82rem;border-collapse:collapse;";
  const thead = document.createElement("thead");
  const trH = document.createElement("tr");
  for (const h of headers) {
    const th = document.createElement("th");
    th.textContent = h;
    th.style.padding = "4px 8px";
    trH.appendChild(th);
  }
  thead.appendChild(trH);
  const tbody = document.createElement("tbody");
  for (const r of rows) {
    const tr = document.createElement("tr");
    for (const c of r) {
      const td = document.createElement("td");
      td.textContent = c;
      td.style.padding = "4px 8px";
      tr.appendChild(td);
    }
    tbody.appendChild(tr);
  }
  table.append(thead, tbody);
  return table;
}

try {
  const lib = await initLib();
  const bisectionRoot = lib.bisectionRoot;
  const newtonRoot = lib.newtonRoot;
  const secantRoot = lib.secantRoot;
  const brentRoot = lib.brentRoot;
  const trapezoidalQuad = lib.trapezoidalQuad;
  const simpsonQuad = lib.simpsonQuad;
  const gaussLegendreQuad = lib.gaussLegendreQuad;
  const diffCentral = lib.diffCentral;
  const eulerOde = lib.eulerOde;
  const rk4Ode = lib.rk4Ode;

  const hasRoots =
    typeof bisectionRoot === "function" && typeof brentRoot === "function";
  const hasQuad =
    typeof trapezoidalQuad === "function" && typeof simpsonQuad === "function";
  const hasDiff = typeof diffCentral === "function";
  const hasOde = typeof eulerOde === "function" && typeof rk4Ode === "function";

  // 1. Roots
  const ROOTS_EXAMPLES = [
    {
      name: "Kepler orbit (e=0.5)",
      f: (e) => e - 0.5 * Math.sin(e) - 1.0,
      df: (e) => 1.0 - 0.5 * Math.cos(e),
      a: 0.5,
      b: 2.2,
      exact: null,
    },
    {
      name: "Projectile angle (R=80m)",
      f: (a) => (30 * 30 * Math.sin(2 * a)) / 9.81 - 80.0,
      df: (a) => (2 * 30 * 30 * Math.cos(2 * a)) / 9.81,
      a: 0.2,
      b: 0.78,
      exact: 0.5 * Math.asin((80 * 9.81) / 900),
    },
    {
      name: "Pipe friction (Colebrook)",
      f: (x) => x + 2 * Math.log10(0.0002 / 3.7 + 2.51 * x / 1e5),
      df: (x) => 1 + (2 / Math.LN10) * (2.51 / 1e5) / (0.0002 / 3.7 + 2.51 * x / 1e5),
      a: 4.0,
      b: 10.0,
      exact: null,
    },
    {
      name: "x^2 - 2 (sqrt 2)",
      f: (x) => x * x - 2,
      df: (x) => 2 * x,
      a: 1,
      b: 2,
      exact: Math.SQRT2,
    },
    {
      name: "cos(x) - x",
      f: (x) => Math.cos(x) - x,
      df: (x) => -Math.sin(x) - 1,
      a: 0,
      b: 1,
      exact: 0.7390851332151607,
    },
  ];

  function runRoots(ex, method) {
    if (!hasRoots) return null;
    const f = (x) => ex.f(x);
    const df = (x) => ex.df(x);
    const tol = 1e-10;
    const maxIter = 100;
    if (method === "bisection") return bisectionRoot(f, ex.a, ex.b, tol);
    if (method === "newton") return newtonRoot(f, df, (ex.a + ex.b) / 2, tol, maxIter);
    if (method === "secant") return secantRoot(f, ex.a, ex.b, tol, maxIter);
    return brentRoot(f, ex.a, ex.b, tol, maxIter);
  }

  function drawRootsCanvas(ex, result) {
    const canvas = byId("canvas-roots");
    if (!canvas) return;
    const w = canvas.width;
    const h = canvas.height;
    const theme = getCanvasThemeColors();
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = theme.bg;
    ctx.fillRect(0, 0, w, h);
    const pad = { left: 48, right: 20, top: 20, bottom: 35 };
    const plotW = w - pad.left - pad.right;
    const plotH = h - pad.top - pad.bottom;
    const n = 200;
    let minF = Infinity;
    let maxF = -Infinity;
    const pts = [];
    for (let i = 0; i <= n; i++) {
      const x = ex.a + (i / n) * (ex.b - ex.a);
      const y = ex.f(x);
      pts.push([x, y]);
      minF = Math.min(minF, y);
      maxF = Math.max(maxF, y);
    }
    const rangeY = (maxF - minF || 1) * 1.15;
    minF -= rangeY * 0.075;
    const toX = (x) => pad.left + ((x - ex.a) / (ex.b - ex.a)) * plotW;
    const toY = (y) => pad.top + plotH - ((y - minF) / rangeY) * plotH;
    ctx.strokeStyle = theme.stroke;
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    pts.forEach(([x, y], i) => (i === 0 ? ctx.moveTo(toX(x), toY(y)) : ctx.lineTo(toX(x), toY(y))));
    ctx.stroke();

    ctx.strokeStyle = "rgba(128,128,128,0.45)";
    ctx.setLineDash([3, 3]);
    const zeroY = toY(0);
    ctx.beginPath();
    ctx.moveTo(pad.left, zeroY);
    ctx.lineTo(w - pad.right, zeroY);
    ctx.stroke();
    ctx.setLineDash([]);

    if (result && result.getConverged()) {
      const rx = result.getX();
      ctx.fillStyle = "#0d6efd";
      ctx.beginPath();
      ctx.arc(toX(rx), zeroY, 6, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = theme.bg;
      ctx.lineWidth = 1.5;
      ctx.stroke();
    }
  }

  function updateRoots(i, method) {
    const ex = ROOTS_EXAMPLES[i];
    const result = runRoots(ex, method);
    drawRootsCanvas(ex, result);
    let text = "";
    if (!hasRoots) text = needRebuild;
    else if (result) {
      text = `x = ${result.getX().toFixed(10)}  f(x) = ${result.getFx().toExponential(3)}  converged = ${result.getConverged()}  iters = ${result.getIterations()}`;
      if (ex.exact != null) {
        text += `  |x - exact| = ${Math.abs(result.getX() - ex.exact).toExponential(3)}`;
      }
      const holder = byId("roots-table");
      if (holder) {
        holder.innerHTML = "";
        const rows = ["bisection", "newton", "secant", "brent"].map((m) => {
          const r = runRoots(ex, m);
          return [
            m,
            r ? r.getX().toFixed(9) : "-",
            r ? Math.abs(r.getFx()).toExponential(2) : "-",
            r ? String(r.getIterations()) : "-",
          ];
        });
        holder.appendChild(makeTable(["Method", "Root x", "|f(x)|", "Iterations"], rows));
      }
    }
    byId("out-roots").textContent = text;
  }

  if (hasRoots) {
    bindExampleSelector("roots-examples", ROOTS_EXAMPLES.map((e) => e.name), (i) =>
      updateRoots(i, byId("roots-method").value)
    );
    byId("roots-method").addEventListener("change", () => {
      const idx = byId("roots-examples").querySelector("button.active");
      const i = idx ? Array.from(byId("roots-examples").children).indexOf(idx) : 0;
      updateRoots(i, byId("roots-method").value);
    });
    updateRoots(0, "bisection");
  } else {
    byId("out-roots").textContent = needRebuild;
  }

  // 2. Quadrature
  const QUAD_EXAMPLES = [
    {
      name: "Normal CDF Phi(1.96)",
      f: (x) => Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI),
      a: 0,
      b: 1.96,
      exact: 0.4750021048517795,
    },
    {
      name: "Ellipse perimeter (a=2,b=1)",
      f: (t) => Math.sqrt(4 * Math.sin(t) * Math.sin(t) + Math.cos(t) * Math.cos(t)) * 4,
      a: 0,
      b: Math.PI / 2,
      exact: 9.688448220547676,
    },
    {
      name: "Nonlinear spring work",
      f: (x) => 120 * x + 45 * x * x * x,
      a: 0,
      b: 0.5,
      exact: 120 * 0.125 + 45 * (0.0625 / 4),
    },
    {
      name: "sin(x) on [0, pi]",
      f: (x) => Math.sin(x),
      a: 0,
      b: Math.PI,
      exact: 2,
    },
  ];

  function runQuad(ex, rule, n) {
    if (!hasQuad) return null;
    const f = (x) => ex.f(x);
    if (rule === "trapezoidal") return trapezoidalQuad(f, ex.a, ex.b, n);
    if (rule === "simpson") return simpsonQuad(f, ex.a, ex.b, n % 2 === 0 ? n : n + 1);
    return gaussLegendreQuad(f, ex.a, ex.b, Math.min(n, 10));
  }

  function drawQuadCanvas(ex, n) {
    const canvas = byId("canvas-quad");
    if (!canvas) return;
    const w = canvas.width;
    const h = canvas.height;
    const theme = getCanvasThemeColors();
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = theme.bg;
    ctx.fillRect(0, 0, w, h);
    const pad = { left: 48, right: 20, top: 20, bottom: 32 };
    const plotW = w - pad.left - pad.right;
    const plotH = h - pad.top - pad.bottom;
    const nSample = 150;
    let maxF = -Infinity;
    const pts = [];
    for (let i = 0; i <= nSample; i++) {
      const x = ex.a + (i / nSample) * (ex.b - ex.a);
      const y = ex.f(x);
      pts.push([x, y]);
      maxF = Math.max(maxF, y);
    }
    const toX = (x) => pad.left + ((x - ex.a) / (ex.b - ex.a)) * plotW;
    const toY = (y) => pad.top + plotH - (y / (maxF || 1)) * plotH;

    // Draw panel strips for visual clarity.
    const strips = Math.min(n, 24);
    for (let k = 0; k < strips; k++) {
      const x0 = ex.a + (k / strips) * (ex.b - ex.a);
      const x1 = ex.a + ((k + 1) / strips) * (ex.b - ex.a);
      ctx.fillStyle = k % 2 === 0 ? "rgba(13,110,253,0.20)" : "rgba(13,110,253,0.11)";
      ctx.strokeStyle = "rgba(13,110,253,0.45)";
      ctx.lineWidth = 0.8;
      ctx.beginPath();
      ctx.moveTo(toX(x0), pad.top + plotH);
      ctx.lineTo(toX(x0), toY(ex.f(x0)));
      ctx.lineTo(toX(x1), toY(ex.f(x1)));
      ctx.lineTo(toX(x1), pad.top + plotH);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
    }

    ctx.strokeStyle = theme.stroke;
    ctx.lineWidth = 1.8;
    ctx.beginPath();
    pts.forEach(([x, y], i) => (i === 0 ? ctx.moveTo(toX(x), toY(y)) : ctx.lineTo(toX(x), toY(y))));
    ctx.stroke();
  }

  function updateQuad(i, rule, n) {
    const ex = QUAD_EXAMPLES[i];
    const integral = runQuad(ex, rule, n);
    drawQuadCanvas(ex, n);
    let text = "";
    if (!hasQuad) text = needRebuild;
    else {
      text = `Integral approx = ${integral.toFixed(10)}`;
      if (ex.exact != null) {
        text += `  exact = ${ex.exact.toFixed(10)}  error = ${Math.abs(integral - ex.exact).toExponential(3)}`;
      }
      const holder = byId("quad-table");
      if (holder) {
        holder.innerHTML = "";
        const rows = ["trapezoidal", "simpson", "gauss"].map((r) => {
          const val = runQuad(ex, r, n);
          const err = ex.exact != null ? Math.abs(val - ex.exact).toExponential(2) : "-";
          return [r, val.toFixed(10), err];
        });
        holder.appendChild(makeTable(["Rule", "Estimate", "|Error|"], rows));
      }
    }
    byId("out-quad").textContent = text;
  }

  if (hasQuad) {
    bindExampleSelector("quad-examples", QUAD_EXAMPLES.map((e) => e.name), (i) =>
      updateQuad(i, byId("quad-rule").value, parseInt(byId("quad-n").value, 10) || 12)
    );
    for (const id of ["quad-rule", "quad-n"]) {
      byId(id).addEventListener("change", () => {
        const idx = byId("quad-examples").querySelector("button.active");
        updateQuad(idx ? Array.from(byId("quad-examples").children).indexOf(idx) : 0, byId("quad-rule").value, parseInt(byId("quad-n").value, 10) || 12);
      });
    }
    updateQuad(0, "simpson", 12);
  } else {
    byId("out-quad").textContent = needRebuild;
  }

  // 3. Differentiation + V-curve
  const DIFF_EXAMPLES = [
    {
      name: "Damped velocity",
      f: (t) => Math.exp(-0.3 * t) * Math.cos(2 * t),
      df: (t) => Math.exp(-0.3 * t) * (-0.3 * Math.cos(2 * t) - 2 * Math.sin(2 * t)),
    },
    {
      name: "Gaussian heat flux",
      f: (x) => Math.exp(-0.5 * x * x),
      df: (x) => -x * Math.exp(-0.5 * x * x),
    },
    {
      name: "Logistic growth",
      f: (t) => 1 / (1 + Math.exp(-1.5 * (t - 1.5))),
      df: (t) => {
        const s = 1 / (1 + Math.exp(-1.5 * (t - 1.5)));
        return 1.5 * s * (1 - s);
      },
    },
    { name: "sin(x)", f: (x) => Math.sin(x), df: (x) => Math.cos(x) },
  ];

  function drawVCurve(ex, xMid, currentH) {
    const canvas = byId("canvas-diff-vcurve");
    if (!canvas) return;
    const w = canvas.width;
    const h = canvas.height;
    const theme = getCanvasThemeColors();
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = theme.bg;
    ctx.fillRect(0, 0, w, h);
    const pad = { l: 46, r: 14, t: 18, b: 28 };
    const pw = w - pad.l - pad.r;
    const ph = h - pad.t - pad.b;

    const exps = [];
    for (let e = -13; e <= -1; e += 0.5) exps.push(e);
    const exact = ex.df(xMid);
    const fwd = [];
    const cen = [];
    const rich = [];
    for (const e of exps) {
      const hv = Math.pow(10, e);
      const f1 = (ex.f(xMid + hv) - ex.f(xMid)) / hv;
      const c2 = (ex.f(xMid + hv) - ex.f(xMid - hv)) / (2 * hv);
      const r4 = (-ex.f(xMid + 2 * hv) + 8 * ex.f(xMid + hv) - 8 * ex.f(xMid - hv) + ex.f(xMid - 2 * hv)) / (12 * hv);
      fwd.push(Math.abs(f1 - exact));
      cen.push(Math.abs(c2 - exact));
      rich.push(Math.abs(r4 - exact));
    }
    const toX = (e) => pad.l + ((e + 13) / 12) * pw;
    const toY = (err) => {
      const lg = Math.max(-14, Math.min(0, Math.log10(Math.max(err, 1e-15))));
      return pad.t + ph - ((lg + 14) / 14) * ph;
    };

    ctx.strokeStyle = theme.stroke;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(pad.l, pad.t); ctx.lineTo(pad.l, pad.t + ph); ctx.lineTo(w - pad.r, pad.t + ph);
    ctx.stroke();

    const draw = (arr, color) => {
      ctx.strokeStyle = color;
      ctx.lineWidth = 1.9;
      ctx.beginPath();
      arr.forEach((v, i) => (i === 0 ? ctx.moveTo(toX(exps[i]), toY(v)) : ctx.lineTo(toX(exps[i]), toY(v))));
      ctx.stroke();
    };
    draw(fwd, "#ef4444");
    draw(cen, "#0d6efd");
    draw(rich, "#16a34a");

    // Current h marker.
    const curE = Math.max(-13, Math.min(-1, Math.log10(Math.max(currentH, 1e-13))));
    ctx.strokeStyle = "rgba(128,128,128,0.5)";
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(toX(curE), pad.t); ctx.lineTo(toX(curE), pad.t + ph);
    ctx.stroke();
    ctx.setLineDash([]);

    ctx.font = "600 10px system-ui, sans-serif";
    ctx.fillStyle = "#ef4444"; ctx.fillText("O(h)", pad.l + 6, 13);
    ctx.fillStyle = "#0d6efd"; ctx.fillText("O(h^2)", pad.l + 44, 13);
    ctx.fillStyle = "#16a34a"; ctx.fillText("O(h^4)", pad.l + 92, 13);
    ctx.fillStyle = theme.stroke;
    ctx.fillText("1e-13", pad.l, h - 8);
    ctx.fillText("1e-1", w - pad.r - 26, h - 8);
    ctx.fillText("1e-14", 8, toY(1e-14) + 3);
    ctx.fillText("1e0", 16, toY(1) + 4);
  }

  function updateDiff(i) {
    const ex = DIFF_EXAMPLES[i];
    const a = parseFloat(byId("diff-a").value) || 0;
    const b = parseFloat(byId("diff-b").value) || 3;
    const h = parseFloat(byId("diff-h").value) || 1e-4;
    const canvas = byId("canvas-diff");
    if (!canvas) return;
    const w = canvas.width;
    const hc = canvas.height;
    const theme = getCanvasThemeColors();
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = theme.bg;
    ctx.fillRect(0, 0, w, hc);
    const pad = { left: 45, right: 16, top: 18, bottom: 28 };
    const plotW = w - pad.left - pad.right;
    const plotH = hc - pad.top - pad.bottom;
    const n = 100;
    let minF = Infinity;
    let maxF = -Infinity;
    const ptsF = [];
    const ptsDf = [];
    for (let k = 0; k <= n; k++) {
      const x = a + (k / n) * (b - a);
      ptsF.push([x, ex.f(x)]);
      const dfVal = hasDiff ? diffCentral((v) => ex.f(v), x, h) : ex.df(x);
      ptsDf.push([x, dfVal]);
      minF = Math.min(minF, ex.f(x), dfVal);
      maxF = Math.max(maxF, ex.f(x), dfVal);
    }
    const rangeY = maxF - minF || 1;
    const toX = (x) => pad.left + ((x - a) / (b - a)) * plotW;
    const toY = (y) => pad.top + plotH - ((y - minF) / rangeY) * plotH;
    ctx.strokeStyle = "#0d6efd";
    ctx.lineWidth = 1.8;
    ctx.beginPath();
    ptsF.forEach(([x, y], k) => (k === 0 ? ctx.moveTo(toX(x), toY(y)) : ctx.lineTo(toX(x), toY(y))));
    ctx.stroke();
    ctx.strokeStyle = "#fd7e14";
    ctx.setLineDash([4, 2]);
    ctx.beginPath();
    ptsDf.forEach(([x, y], k) => (k === 0 ? ctx.moveTo(toX(x), toY(y)) : ctx.lineTo(toX(x), toY(y))));
    ctx.stroke();
    ctx.setLineDash([]);

    const xMid = (a + b) / 2;
    drawVCurve(ex, xMid, h);

    if (!hasDiff) {
      byId("out-diff").textContent = needRebuild;
    } else {
      const dfFwd = (ex.f(xMid + h) - ex.f(xMid)) / h;
      const dfCen = diffCentral((v) => ex.f(v), xMid, h);
      const dfRich = (-ex.f(xMid + 2 * h) + 8 * ex.f(xMid + h) - 8 * ex.f(xMid - h) + ex.f(xMid - 2 * h)) / (12 * h);
      const exact = ex.df(xMid);
      byId("out-diff").textContent =
        `x=${xMid.toFixed(3)}, h=${h.toExponential(1)}  exact=${exact.toFixed(8)}\n` +
        `Forward O(h):   err=${Math.abs(dfFwd - exact).toExponential(2)}\n` +
        `Central O(h^2): err=${Math.abs(dfCen - exact).toExponential(2)}\n` +
        `4th-ord O(h^4): err=${Math.abs(dfRich - exact).toExponential(2)}`;
    }
  }

  if (hasDiff) {
    bindExampleSelector("diff-examples", DIFF_EXAMPLES.map((e) => e.name), updateDiff);
    for (const id of ["diff-h", "diff-a", "diff-b"]) {
      byId(id).addEventListener("change", () => {
        const idx = byId("diff-examples").querySelector("button.active");
        updateDiff(idx ? Array.from(byId("diff-examples").children).indexOf(idx) : 0);
      });
    }
    updateDiff(0);
  } else {
    byId("out-diff").textContent = needRebuild;
  }

  // 4. ODEs (Euler, RK4 via WASM + BDF1, BDF2 overlay)
  const ODE_EXAMPLES = [
    {
      name: "Stiff RC decay (lam=25)",
      dydt: (t, y) => [-25 * (y[0] - Math.cos(t)) - Math.sin(t)],
      y0: [1.5],
      exact: (t) => Math.cos(t) + 0.5 * Math.exp(-25 * t),
      lam: 25,
      forcing: (t) => 25 * Math.cos(t) - Math.sin(t),
    },
    {
      name: "Logistic harvesting",
      dydt: (_t, y) => [1.2 * y[0] * (1 - y[0] / 4) - 0.5],
      y0: [0.9],
      exact: null,
      lam: 0,
    },
    {
      name: "Damped oscillator",
      dydt: (_t, y) => [y[1], -0.4 * y[1] - 6.0 * y[0]],
      y0: [1.0, 0.0],
      exact: (t) => Math.exp(-0.2 * t) * Math.cos(Math.sqrt(5.96) * t),
      lam: 0,
    },
    {
      name: "Exponential decay",
      dydt: (_t, y) => [-y[0]],
      y0: [1.0],
      exact: (t) => Math.exp(-t),
      lam: 1,
      forcing: () => 0,
    },
  ];

  function implicitOverlay(ex, dt, n) {
    if (ex.lam <= 0 || !ex.forcing) return null;
    const lam = ex.lam;
    const bdf1 = [ex.y0[0]];
    const bdf2 = [ex.y0[0]];
    let y1 = ex.y0[0];
    let y2p = ex.y0[0];
    let y2 = ex.y0[0];
    for (let k = 0; k < n; k++) {
      const tn = (k + 1) * dt;
      const fn = ex.forcing(tn);
      y1 = (y1 + dt * fn) / (1 + dt * lam);
      bdf1.push(y1);
      const next = k === 0
        ? (y2 + dt * fn) / (1 + dt * lam)
        : (4 * y2 - y2p + 2 * dt * fn) / (3 + 2 * dt * lam);
      y2p = y2;
      y2 = next;
      bdf2.push(y2);
    }
    return { bdf1, bdf2 };
  }

  function updateOde(i) {
    const ex = ODE_EXAMPLES[i];
    const dt = parseFloat(byId("ode-dt").value) || 0.08;
    const n = parseInt(byId("ode-n").value, 10) || 40;
    let eulerRes = null;
    let rk4Res = null;
    if (hasOde) {
      const dydt = (t, y) => new Float64Array(ex.dydt(t, y instanceof Float64Array ? Array.from(y) : y));
      const y0Arr = new Float64Array(ex.y0);
      eulerRes = eulerOde(dydt, y0Arr, 0, dt, n);
      rk4Res = rk4Ode(dydt, y0Arr, 0, dt, n);
    }
    const imp = implicitOverlay(ex, dt, n);
    const canvas = byId("canvas-ode");
    if (!canvas) return;
    const w = canvas.width;
    const h = canvas.height;
    const theme = getCanvasThemeColors();
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = theme.bg;
    ctx.fillRect(0, 0, w, h);
    const pad = { left: 46, right: 18, top: 20, bottom: 30 };
    const plotW = w - pad.left - pad.right;
    const plotH = h - pad.top - pad.bottom;
    const tMax = n * dt;
    const dim = ex.y0.length;
    const getSeries = (flat) => {
      const arr = [];
      for (let k = 0; k <= n; k++) arr.push(flat[k * dim]);
      return arr;
    };
    const eY = eulerRes ? getSeries(eulerRes.getY()) : [];
    const rY = rk4Res ? getSeries(rk4Res.getY()) : [];
    let minY = -1.2;
    let maxY = 1.6;
    if (ex.lam === 0) {
      minY = Math.min(...eY.slice(0, n + 1), ...rY.slice(0, n + 1), -0.5);
      maxY = Math.max(...eY.slice(0, n + 1), ...rY.slice(0, n + 1), 1.2);
    }
    const rangeY = Math.max(maxY - minY, 0.5);
    const toX = (t) => pad.left + (t / tMax) * plotW;
    const toY = (y) => pad.top + plotH - ((Math.max(minY - 0.4, Math.min(maxY + 0.4, y)) - minY) / rangeY) * plotH;

    ctx.save();
    ctx.beginPath();
    ctx.rect(pad.left, pad.top, plotW, plotH);
    ctx.clip();
    const drawCurve = (ys, color, dash = [], lw = 1.9) => {
      ctx.save();
      ctx.strokeStyle = color;
      ctx.lineWidth = lw;
      ctx.setLineDash(dash);
      ctx.beginPath();
      ys.forEach((y, k) => {
        const px = toX(k * dt);
        const py = toY(y);
        if (k === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
      });
      ctx.stroke();
      ctx.restore();
    };
    if (eY.length) drawCurve(eY, "#ef4444", [], 1.5);
    if (rY.length) drawCurve(rY, "#fd7e14", [], 1.8);
    if (imp) {
      drawCurve(imp.bdf1, "#8b5cf6", [], 1.9);
      drawCurve(imp.bdf2, "#0d6efd", [], 2.3);
    }
    if (ex.exact) {
      const exPts = [];
      for (let k = 0; k <= n; k++) exPts.push(ex.exact(k * dt));
      drawCurve(exPts, theme.stroke, [3, 3], 1.7);
    }
    ctx.restore();

    if (!hasOde) byId("out-ode").textContent = needRebuild;
    else {
      const tLast = n * dt;
      let text = `t=${tLast.toFixed(2)}  Euler=${eY[n].toFixed(4)}  RK4=${rY[n].toFixed(4)}`;
      if (imp) text += `  BDF1=${imp.bdf1[n].toFixed(4)}  BDF2=${imp.bdf2[n].toFixed(4)}`;
      if (ex.exact) text += `  exact=${ex.exact(tLast).toFixed(4)}`;
      byId("out-ode").textContent = text;
    }
  }

  if (hasOde) {
    bindExampleSelector("ode-examples", ODE_EXAMPLES.map((e) => e.name), updateOde);
    for (const id of ["ode-dt", "ode-n"]) {
      byId(id).addEventListener("change", () => {
        const idx = byId("ode-examples").querySelector("button.active");
        updateOde(idx ? Array.from(byId("ode-examples").children).indexOf(idx) : 0);
      });
    }
    updateOde(0);
  } else {
    byId("out-ode").textContent = needRebuild;
  }
} catch (e) {
  const out = byId("out-roots");
  if (out) {
    out.className = "error";
    out.textContent = "Error: " + (e.message || String(e));
  }
  showError(((e.message || "").toLowerCase().includes("fetch") || (e.message || "").toLowerCase().includes("import") ? needBuild + "\n\n" : "") + (e.message || String(e)));
}
