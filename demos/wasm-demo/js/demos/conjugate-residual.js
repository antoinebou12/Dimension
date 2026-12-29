// Side-by-side comparison of Steepest Descent, CG, Jacobi PCG, and Conjugate Residual.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";

const SYSTEMS = [
  ["spd-stretched", "SPD stretched (kappa=150)"],
  ["saddle-indefinite", "Saddle-point (indefinite)"],
  ["poisson-1d", "1D Poisson grid"],
];

const TRACE_COLORS = {
  "Steepest Descent": "#94a3b8",
  "Conjugate Gradient": "#ef4444",
  "Jacobi PCG": "#0d9488",
  "Conjugate Residual": "#2563eb",
};

export function mount(root, { linearSolversCompareJson }) {
  const kind = choice(root, "Matrix system", SYSTEMS, "saddle-indefinite", () => update());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Log-scale residual curves comparing Steepest Descent, Conjugate Gradient, Jacobi PCG, and Conjugate Residual.",
    "wide",
  );
  legend(left, [
    ["muted", "Steepest Descent"],
    ["bad", "Conjugate Gradient"],
    ["s3", "Jacobi PCG"],
    ["s1", "Conjugate Residual"],
  ]);

  const say = caption(right);
  const stats = readouts(right, {
    sd: "SD iters",
    cg: "CG status",
    pcg: "Jacobi PCG",
    cr: "Conjugate Residual",
  });
  const bar = controls(right);
  const size = bar.slider("Matrix size n", { min: 6, max: 40, step: 2, value: 16 }, () => update());
  const maxIter = bar.slider("Max iterations", { min: 10, max: 60, step: 5, value: 35 }, () => update());
  const exportBtn = bar.button("Export JSON", () => exportReport());
  exportBtn.setAttribute("aria-label", "Export linear solver comparison JSON");

  const view = new View(canvas, { flat: true });
  let report = null;

  function fmt(trace) {
    const last = trace.residuals[trace.residuals.length - 1];
    if (trace.diverged) return `diverged (${trace.iters})`;
    return `${trace.iters} it (${last.toExponential(1)})`;
  }

  function exportReport() {
    if (!report) return;
    const blob = new Blob([JSON.stringify(report, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = h("a", { href: url, download: `linear-solvers-${report.kind}.json` });
    document.body.append(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  }

  function update() {
    report = JSON.parse(linearSolversCompareJson(kind.value, size.value, maxIter.value));
    const [sd, cg, pcg, cr] = report.traces;
    stats.set({ sd: fmt(sd), cg: fmt(cg), pcg: fmt(pcg), cr: fmt(cr) });
    if (kind.value === "saddle-indefinite") {
      say("On an indefinite saddle-point KKT system, CG hits negative curvature and aborts. Conjugate Residual minimizes ||b - Ax||_2 monotonically and solves it.");
    } else if (kind.value === "spd-stretched") {
      say("Jacobi scaling turns a stretched diagonal bowl into a sphere so PCG converges in 1 iteration.");
    } else {
      say("On the 1D Poisson operator, CG and CR track close together while Steepest Descent stalls on low-frequency modes.");
    }
    draw();
  }

  function draw() {
    if (!report) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const padL = 56, padR = 20, padT = 22, padB = 34;
    const pw = w - padL - padR;
    const ph = ht - padT - padB;
    const minLog = -9;
    const maxLog = 2;
    const maxK = Math.max(1, maxIter.value);

    const xOf = (k) => padL + (k / maxK) * pw;
    const yOf = (r) => {
      const lg = Math.max(minLog, Math.min(maxLog, Math.log10(Math.max(r, 1e-12))));
      return padT + ((maxLog - lg) / (maxLog - minLog)) * ph;
    };

    // Grid lines.
    c.strokeStyle = colors.line;
    c.lineWidth = 0.8;
    c.font = "11px system-ui, sans-serif";
    c.fillStyle = colors["ink-2"];
    c.textAlign = "right";
    for (let e = -8; e <= 2; e += 2) {
      const y = yOf(10 ** e);
      c.beginPath();
      c.moveTo(padL, y);
      c.lineTo(w - padR, y);
      c.stroke();
      c.fillText(`1e${e}`, padL - 6, y + 4);
    }

    c.textAlign = "center";
    const step = maxK <= 20 ? 5 : 10;
    for (let k = 0; k <= maxK; k += step) {
      const x = xOf(k);
      c.beginPath();
      c.moveTo(x, padT);
      c.lineTo(x, ht - padB);
      c.stroke();
      c.fillText(String(k), x, ht - padB + 15);
    }
    c.fillText("Iteration k", padL + pw * 0.5, ht - 6);

    // Axes frame.
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.2;
    c.strokeRect(padL, padT, pw, ph);

    // Traces.
    let abortIdx = 0;
    report.traces.forEach((trace) => {
      const col = TRACE_COLORS[trace.name] || colors.ink;
      c.strokeStyle = col;
      c.lineWidth = trace.name === "Conjugate Residual" ? 2.8 : 2.1;
      if (trace.name === "Steepest Descent") c.setLineDash([5, 4]);
      else c.setLineDash([]);
      c.beginPath();
      trace.residuals.forEach((r, k) => {
        const x = xOf(k);
        const y = yOf(r);
        if (k === 0) c.moveTo(x, y);
        else c.lineTo(x, y);
      });
      c.stroke();
      c.setLineDash([]);

      if (trace.diverged && trace.residuals.length > 0) {
        const lk = trace.residuals.length - 1;
        const x = xOf(lk);
        const y = yOf(trace.residuals[lk]);
        const shortName = trace.name === "Conjugate Gradient" ? "CG" : trace.name === "Jacobi PCG" ? "PCG" : "SD";
        const labelY = Math.max(padT + 14, y - 10 - abortIdx * 14);
        abortIdx += 1;
        c.fillStyle = col;
        c.beginPath();
        c.arc(x, y, 4.5, 0, Math.PI * 2);
        c.fill();
        c.font = "600 10.5px system-ui, sans-serif";
        c.textAlign = "left";
        c.fillText(`${shortName} abort`, Math.min(x + 8, w - padR - 58), labelY);
      }
    });
    c.textAlign = "left";
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
