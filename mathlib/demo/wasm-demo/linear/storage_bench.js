// Interactive cache-line visualizer and live stride-1 vs strided traversal benchmark for #sec-storage.

import { getCanvasThemeColors } from "../shared.js";

const VALID_N = [256, 512, 1024];

function median(xs) {
  const s = [...xs].sort((a, b) => a - b);
  return s[Math.floor(s.length / 2)];
}

function mountStorageBench() {
  const host = document.getElementById("storage-bench-host");
  if (!host) return;

  let nVal = 512;
  let last = null;

  const wrap = document.createElement("div");
  wrap.className = "panel";
  wrap.style.padding = "0.9rem";

  const head = document.createElement("div");
  head.style.cssText = "display:flex;flex-wrap:wrap;gap:0.6rem;align-items:center;margin-bottom:0.65rem;";
  const title = document.createElement("strong");
  title.textContent = "Cache-line & stride benchmark";
  const lbl = document.createElement("label");
  lbl.style.fontSize = "0.88rem";
  lbl.textContent = "Matrix N ";
  const sel = document.createElement("select");
  sel.style.padding = "3px 6px";
  for (const n of VALID_N) {
    const opt = document.createElement("option");
    opt.value = String(n);
    opt.textContent = `${n}x${n}`;
    if (n === nVal) opt.selected = true;
    sel.appendChild(opt);
  }
  lbl.appendChild(sel);
  const runBtn = document.createElement("button");
  runBtn.type = "button";
  runBtn.className = "stepper-btn stepper-btn-primary";
  runBtn.textContent = "Run stride benchmark";
  head.append(title, lbl, runBtn);

  const canvas = document.createElement("canvas");
  canvas.width = 560;
  canvas.height = 148;
  canvas.style.cssText = "width:100%;max-width:560px;height:auto;display:block;border:1px solid var(--border);border-radius:6px;";
  canvas.setAttribute("aria-label", "Comparison of contiguous stride-1 access versus strided column-major mismatch");

  const stats = document.createElement("div");
  stats.style.cssText = "font-family:monospace;font-size:0.84rem;margin-top:0.55rem;line-height:1.45;";

  wrap.append(head, canvas, stats);
  host.appendChild(wrap);

  function draw() {
    const theme = getCanvasThemeColors();
    const ctx = canvas.getContext("2d");
    const w = canvas.width;
    const h = canvas.height;
    ctx.fillStyle = theme.bg;
    ctx.fillRect(0, 0, w, h);

    // Top diagram: two 64-byte cache lines (8 x f64 each).
    ctx.fillStyle = theme.stroke;
    ctx.font = "600 11px system-ui, sans-serif";
    ctx.fillText("64-byte cache line (8 x f64): contiguous stride-1 reads use every loaded value", 14, 18);

    const cellW = 24;
    const cellH = 18;
    for (let line = 0; line < 2; line++) {
      const lx = 14 + line * (cellW * 8 + 14);
      ctx.strokeStyle = "rgba(100,116,139,0.45)";
      ctx.strokeRect(lx - 2, 24, cellW * 8 + 4, cellH + 4);
      for (let i = 0; i < 8; i++) {
        ctx.fillStyle = line === 0 ? "rgba(13,110,253,0.78)" : "rgba(13,110,253,0.28)";
        ctx.fillRect(lx + i * cellW + 1, 26, cellW - 2, cellH);
      }
    }
    ctx.fillStyle = theme.stroke;
    ctx.fillText("Strided sweep jumps by N: touches 1 value per cache line and wastes 7/8 of bandwidth", 14, 62);
    for (let line = 0; line < 2; line++) {
      const lx = 14 + line * (cellW * 8 + 14);
      ctx.strokeStyle = "rgba(100,116,139,0.45)";
      ctx.strokeRect(lx - 2, 68, cellW * 8 + 4, cellH + 4);
      for (let i = 0; i < 8; i++) {
        ctx.fillStyle = i === 0 ? "rgba(253,126,20,0.85)" : "rgba(148,163,184,0.18)";
        ctx.fillRect(lx + i * cellW + 1, 70, cellW - 2, cellH);
      }
    }

    if (!last) return;
    const maxMs = Math.max(last.seqMs, last.strideMs, 0.01);
    const barMaxW = w - 210;
    const rowY = [102, 124];
    const bars = [
      { label: "Stride 1 (col-major)", ms: last.seqMs, color: "#0d6efd" },
      { label: `Stride ${last.n} (row-major)`, ms: last.strideMs, color: "#fd7e14" },
    ];
    bars.forEach((b, i) => {
      const y = rowY[i];
      ctx.fillStyle = theme.stroke;
      ctx.font = "11px system-ui, sans-serif";
      ctx.fillText(b.label, 14, y + 12);
      const bw = Math.max(6, (b.ms / maxMs) * barMaxW);
      ctx.fillStyle = b.color;
      ctx.fillRect(148, y, bw, 15);
      ctx.fillStyle = theme.stroke;
      ctx.font = "600 11px monospace";
      ctx.fillText(`${b.ms.toFixed(2)} ms`, 154 + bw, y + 12);
    });
  }

  function runBench() {
    const n = VALID_N.includes(nVal) ? nVal : 512;
    const data = new Float64Array(n * n);
    for (let i = 0; i < data.length; i++) data[i] = (i % 97) * 0.01;
    const reps = n >= 1024 ? 5 : 9;
    const seqTimes = [];
    const strideTimes = [];
    let sink = 0;

    for (let r = 0; r < reps; r++) {
      let s = 0;
      const t0 = performance.now();
      for (let j = 0; j < n; j++) {
        const base = j * n;
        for (let i = 0; i < n; i++) s += data[base + i];
      }
      seqTimes.push(performance.now() - t0);
      sink += s;
    }

    for (let r = 0; r < reps; r++) {
      let s = 0;
      const t0 = performance.now();
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) s += data[j * n + i];
      }
      strideTimes.push(performance.now() - t0);
      sink += s;
    }

    const seqMs = median(seqTimes);
    const strideMs = median(strideTimes);
    const bytes = n * n * 8;
    const seqGBs = bytes / (Math.max(seqMs, 1e-4) * 1e6);
    const strideGBs = bytes / (Math.max(strideMs, 1e-4) * 1e6);
    const ratio = strideMs / Math.max(seqMs, 1e-4);
    last = { n, seqMs, strideMs, sink };
    stats.textContent =
      `N=${n} (${(bytes / 1048576).toFixed(2)} MB)  |  ` +
      `Stride-1: ${seqMs.toFixed(2)} ms (${seqGBs.toFixed(1)} GB/s)  |  ` +
      `Stride-${n}: ${strideMs.toFixed(2)} ms (${strideGBs.toFixed(1)} GB/s)  |  ` +
      `Ratio: ${ratio.toFixed(2)}x`;
    draw();
  }

  sel.addEventListener("change", () => {
    const parsed = Number(sel.value);
    nVal = VALID_N.includes(parsed) ? parsed : 512;
    runBench();
  });
  runBtn.addEventListener("click", runBench);
  new MutationObserver(draw).observe(document.documentElement, { attributeFilter: ["data-theme"] });
  runBench();
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", mountStorageBench);
else mountStorageBench();
