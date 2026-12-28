/**
 * mathlib WASM demo: interactive FFT, DCT-II, multi-level Haar, Daubechies-4 (db4), and convolution.
 */
import {
  initLib, byId, showError, needBuild,
  bindExampleSelector,
} from "../shared.js";

const N = 64;

function isDark() {
  return document.documentElement.getAttribute("data-theme") === "dark";
}

function makeSignal(preset, noiseAmp) {
  const sig = new Float64Array(N);
  // Simple deterministic LCG so sliders stay reproducible.
  let s = 1337;
  const rand = () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return (s / 0xffffffff) * 2 - 1;
  };
  for (let i = 0; i < N; i++) {
    const t = i / N;
    let v = 0;
    if (preset === "two-sines") {
      v = Math.sin(2 * Math.PI * 3 * t) + 0.55 * Math.cos(2 * Math.PI * 9 * t);
    } else if (preset === "chirp") {
      v = Math.sin(2 * Math.PI * (2 * t + 10 * t * t));
    } else if (preset === "step-spike") {
      v = (i >= 18 && i < 42 ? 1.0 : -0.4) + (i === 52 ? 1.6 : 0);
    } else if (preset === "square") {
      v = Math.sin(2 * Math.PI * 3 * t) >= 0 ? 0.9 : -0.9;
    } else if (preset === "noisy") {
      v = Math.sin(2 * Math.PI * 4 * t) + 0.35 * rand();
    } else if (preset === "impulse") {
      v = i === 12 ? 1.0 : 0.0;
    }
    sig[i] = v + noiseAmp * rand();
  }
  return Array.from(sig);
}

function drawSignalOverlay(ctx, w, h, original, recon) {
  const dark = isDark();
  ctx.fillStyle = dark ? "#141824" : "#ffffff";
  ctx.fillRect(0, 0, w, h);

  const pad = { l: 30, r: 10, t: 10, b: 14 };
  const pw = w - pad.l - pad.r;
  const ph = h - pad.t - pad.b;

  let maxAbs = 0.5;
  for (const v of original) maxAbs = Math.max(maxAbs, Math.abs(v));
  if (recon) for (const v of recon) maxAbs = Math.max(maxAbs, Math.abs(v));
  maxAbs *= 1.1;

  const sx = (i) => pad.l + (i / Math.max(1, original.length - 1)) * pw;
  const sy = (v) => pad.t + ph * 0.5 - (v / maxAbs) * (ph * 0.48);

  // Zero axis.
  ctx.strokeStyle = dark ? "#2a3142" : "#dee2e6";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(pad.l, sy(0));
  ctx.lineTo(w - pad.r, sy(0));
  ctx.stroke();

  // Original curve.
  ctx.strokeStyle = "#2563eb";
  ctx.lineWidth = 2;
  ctx.beginPath();
  original.forEach((v, i) => (i === 0 ? ctx.moveTo(sx(i), sy(v)) : ctx.lineTo(sx(i), sy(v))));
  ctx.stroke();

  // Reconstructed overlay.
  if (recon && recon.length === original.length) {
    ctx.save();
    ctx.setLineDash([6, 4]);
    ctx.strokeStyle = "#f97316";
    ctx.lineWidth = 2;
    ctx.beginPath();
    recon.forEach((v, i) => (i === 0 ? ctx.moveTo(sx(i), sy(v)) : ctx.lineTo(sx(i), sy(v))));
    ctx.stroke();
    ctx.restore();
  }

  ctx.fillStyle = dark ? "#9aa5b8" : "#64748b";
  ctx.font = "10px system-ui, sans-serif";
  ctx.fillText(maxAbs.toFixed(1), 4, pad.t + 9);
  ctx.fillText((-maxAbs).toFixed(1), 4, h - pad.b);
}

function drawCoeffBars(ctx, w, h, values, keptMask, bandBoundaries, positiveOnly) {
  const dark = isDark();
  ctx.fillStyle = dark ? "#141824" : "#ffffff";
  ctx.fillRect(0, 0, w, h);
  if (!values || values.length === 0) return;

  const pad = { l: 30, r: 10, t: 16, b: 14 };
  const pw = w - pad.l - pad.r;
  const ph = h - pad.t - pad.b;
  const n = values.length;
  const step = pw / n;
  const barW = Math.max(1.5, step - 1.5);
  const maxVal = Math.max(...values.map((v) => Math.abs(v)), 1e-10);
  const zeroY = positiveOnly ? pad.t + ph : pad.t + ph * 0.5;
  const scaleH = positiveOnly ? ph : ph * 0.48;

  // Subband dividers and labels for wavelets.
  if (bandBoundaries && bandBoundaries.length) {
    ctx.strokeStyle = dark ? "#3b445b" : "#cbd5e1";
    ctx.lineWidth = 1;
    ctx.font = "600 10px system-ui, sans-serif";
    ctx.fillStyle = dark ? "#cbd5e1" : "#475569";
    for (const [idx, label] of bandBoundaries) {
      const x = pad.l + idx * step;
      if (idx > 0) {
        ctx.beginPath();
        ctx.moveTo(x, pad.t);
        ctx.lineTo(x, pad.t + ph);
        ctx.stroke();
      }
      ctx.fillText(label, x + 3, 11);
    }
  }

  for (let i = 0; i < n; i++) {
    const x = pad.l + i * step;
    const v = values[i];
    const barH = (Math.abs(v) / maxVal) * scaleH;
    const y = positiveOnly || v >= 0 ? zeroY - barH : zeroY;
    const kept = !keptMask || keptMask[i];

    let color = "#10b981";
    if (bandBoundaries && bandBoundaries.length) {
      const approxEnd = bandBoundaries.length > 1 ? bandBoundaries[1][0] : n / 2;
      color = i < approxEnd ? "#2563eb" : "#0d9488";
    }
    ctx.fillStyle = kept ? color : dark ? "rgba(100,116,139,0.28)" : "rgba(148,163,184,0.35)";
    ctx.fillRect(x, y, barW, Math.max(1, barH));
  }

  ctx.strokeStyle = dark ? "#2a3142" : "#dee2e6";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(pad.l, zeroY);
  ctx.lineTo(w - pad.r, zeroY);
  ctx.stroke();
}

function thresholdIndices(magnitudes, keepPct) {
  const n = magnitudes.length;
  const k = Math.max(1, Math.round((keepPct / 100) * n));
  const order = Array.from({ length: n }, (_, i) => i).sort((a, b) => magnitudes[b] - magnitudes[a]);
  const kept = new Array(n).fill(false);
  for (let i = 0; i < k; i++) kept[order[i]] = true;
  return { kept, keptCount: k };
}

function metrics(original, recon, eTotal, eKept) {
  let mse = 0;
  let sigPower = 0;
  for (let i = 0; i < original.length; i++) {
    const d = original[i] - recon[i];
    mse += d * d;
    sigPower += original[i] * original[i];
  }
  mse /= original.length;
  sigPower /= original.length;
  const rmse = Math.sqrt(mse);
  const snr = mse > 1e-18 ? 10 * Math.log10(sigPower / mse) : 99.9;
  const energyPct = eTotal > 1e-18 ? (eKept / eTotal) * 100 : 100;
  return { rmse, snr, energyPct };
}

try {
  const lib = await initLib();
  const {
    fftForwardReal,
    fftInverse,
    dct2Forward,
    dct2Inverse,
    dwtHaarMultilevelForward,
    dwtHaarMultilevelInverse,
    dwtDb4Forward,
    dwtDb4Inverse,
    conv1dSame,
    hann,
    hamming,
    blackman,
    tukey,
    applyWindow,
  } = lib;

  const MODES = ["FFT (Real)", "DCT-II", "Haar (Multi-level)", "Daubechies-4 (db4)", "Convolution"];
  let currentMode = 0;

  const elPreset = byId("transforms-signal-preset");
  const elWindow = byId("transforms-window");
  const elLevels = byId("transforms-levels");
  const elKeep = byId("transforms-keep");
  const elNoise = byId("transforms-noise");
  const elValLevels = byId("val-levels");
  const elValKeep = byId("val-keep");
  const elValNoise = byId("val-noise");
  const elWrapWindow = byId("wrap-window");
  const elWrapLevels = byId("wrap-levels");
  const elWrapKeep = byId("wrap-keep");
  const elCaption = byId("transforms-output-caption");

  function buildWindow(name, len) {
    if (name === "hann") return hann(len);
    if (name === "hamming") return hamming(len);
    if (name === "blackman") return blackman(len);
    if (name === "tukey") return tukey(len, 0.5);
    return Array(len).fill(1.0);
  }

  function update() {
    try {
      const preset = elPreset.value;
      const keepPct = Number(elKeep.value);
      const levels = Number(elLevels.value);
      const noise = Number(elNoise.value);
      const winName = elWindow.value;

      elValLevels.textContent = String(levels);
      elValKeep.textContent = `${keepPct}%`;
      elValNoise.textContent = noise.toFixed(2);

      elWrapWindow.style.display = currentMode === 0 ? "flex" : "none";
      elWrapLevels.style.display = currentMode === 2 ? "flex" : "none";
      elWrapKeep.style.display = currentMode === 4 ? "none" : "flex";

      const original = makeSignal(preset, noise);
      let recon = original;
      let bars = [];
      let keptMask = null;
      let bands = null;
      let positiveOnly = false;
      let summary = "";

      if (currentMode === 0) {
        const w = buildWindow(winName, N);
        const windowed = winName === "rect" ? original : applyWindow(original, w);
        const spec = Array.from(fftForwardReal(windowed));
        const half = N / 2;
        const mags = new Array(half);
        let eTotal = 0;
        for (let k = 0; k < half; k++) {
          const re = spec[2 * k];
          const im = spec[2 * k + 1];
          const m = Math.hypot(re, im);
          mags[k] = m;
          eTotal += m * m;
        }
        const { kept, keptCount } = thresholdIndices(mags, keepPct);
        const filt = new Array(spec.length).fill(0);
        let eKept = 0;
        for (let k = 0; k < half; k++) {
          if (kept[k]) {
            filt[2 * k] = spec[2 * k];
            filt[2 * k + 1] = spec[2 * k + 1];
            eKept += mags[k] * mags[k];
            if (k > 0 && k < half) {
              const mirror = N - k;
              filt[2 * mirror] = spec[2 * mirror];
              filt[2 * mirror + 1] = spec[2 * mirror + 1];
            }
          }
        }
        const nyquist = spec[2 * half];
        if (keepPct >= 100) {
          filt[2 * half] = nyquist;
          filt[2 * half + 1] = spec[2 * half + 1];
        }
        recon = Array.from(fftInverse(filt));
        const m = metrics(windowed, recon, eTotal, eKept);
        bars = mags;
        keptMask = kept;
        positiveOnly = true;
        elCaption.textContent = `FFT magnitude bins 0..${half - 1} (window: ${winName}; dimmed bins were zeroed)`;
        summary = `FFT-64 (${winName}) | kept ${keptCount}/${half} bins | energy ${m.energyPct.toFixed(1)}% | RMSE ${m.rmse.toFixed(4)} | SNR ${m.snr.toFixed(1)} dB`;
      } else if (currentMode === 1) {
        const coeffs = Array.from(dct2Forward(original));
        const mags = coeffs.map((v) => Math.abs(v));
        const eTotal = mags.reduce((s, v) => s + v * v, 0);
        const { kept, keptCount } = thresholdIndices(mags, keepPct);
        const filt = coeffs.map((v, i) => (kept[i] ? v : 0));
        const eKept = filt.reduce((s, v) => s + v * v, 0);
        recon = Array.from(dct2Inverse(filt));
        const m = metrics(original, recon, eTotal, eKept);
        bars = coeffs;
        keptMask = kept;
        elCaption.textContent = "DCT-II orthonormal coefficients (low frequencies on left, high on right)";
        summary = `DCT-II (N=${N}) | kept ${keptCount}/${N} coeffs | energy ${m.energyPct.toFixed(1)}% | RMSE ${m.rmse.toFixed(4)} | SNR ${m.snr.toFixed(1)} dB`;
      } else if (currentMode === 2) {
        const coeffs = Array.from(dwtHaarMultilevelForward(original, levels));
        const mags = coeffs.map((v) => Math.abs(v));
        const eTotal = mags.reduce((s, v) => s + v * v, 0);
        const { kept, keptCount } = thresholdIndices(mags, keepPct);
        const filt = coeffs.map((v, i) => (kept[i] ? v : 0));
        const eKept = filt.reduce((s, v) => s + v * v, 0);
        recon = Array.from(dwtHaarMultilevelInverse(filt, levels));
        const m = metrics(original, recon, eTotal, eKept);
        bars = coeffs;
        keptMask = kept;
        bands = [[0, `cA${levels}`]];
        let size = N >> levels;
        for (let l = levels; l >= 1; l--) {
          bands.push([size, `cD${l}`]);
          size *= 2;
        }
        elCaption.textContent = `Multi-level Haar layout: [cA${levels} (blue), detail bands cD${levels}..cD1 (teal)]`;
        summary = `Haar (${levels} levels) | kept ${keptCount}/${N} coeffs | energy ${m.energyPct.toFixed(1)}% | RMSE ${m.rmse.toFixed(4)} | SNR ${m.snr.toFixed(1)} dB`;
      } else if (currentMode === 3) {
        const coeffs = Array.from(dwtDb4Forward(original));
        const mags = coeffs.map((v) => Math.abs(v));
        const eTotal = mags.reduce((s, v) => s + v * v, 0);
        const { kept, keptCount } = thresholdIndices(mags, keepPct);
        const filt = coeffs.map((v, i) => (kept[i] ? v : 0));
        const eKept = filt.reduce((s, v) => s + v * v, 0);
        recon = Array.from(dwtDb4Inverse(filt));
        const m = metrics(original, recon, eTotal, eKept);
        bars = coeffs;
        keptMask = kept;
        bands = [[0, "cA (db4)"], [N / 2, "cD (db4)"]];
        elCaption.textContent = "Daubechies-4 (db4) 4-tap orthogonal wavelets: [approx (blue), detail (teal)]";
        summary = `Daubechies-4 (db4) | kept ${keptCount}/${N} coeffs | energy ${m.energyPct.toFixed(1)}% | RMSE ${m.rmse.toFixed(4)} | SNR ${m.snr.toFixed(1)} dB`;
      } else {
        const kernel = [0.1, 0.2, 0.4, 0.2, 0.1];
        const out = Array.from(conv1dSame(original, kernel));
        recon = out;
        bars = out;
        elCaption.textContent = "1D smoothing convolution result with kernel [0.1, 0.2, 0.4, 0.2, 0.1]";
        summary = `conv1dSame (N=${N}) | 5-tap Gaussian-like smoothing kernel`;
      }

      byId("out-transforms").textContent = summary;
      const cSig = byId("canvas-transforms-signal");
      const cOut = byId("canvas-transforms-output");
      if (cSig?.getContext) drawSignalOverlay(cSig.getContext("2d"), cSig.width, cSig.height, original, recon);
      if (cOut?.getContext) drawCoeffBars(cOut.getContext("2d"), cOut.width, cOut.height, bars, keptMask, bands, positiveOnly);
    } catch (err) {
      byId("out-transforms").textContent = "Error: " + (err.message || err);
    }
  }

  bindExampleSelector("transforms-examples", MODES, (i) => {
    currentMode = i;
    update();
  });
  for (const el of [elPreset, elWindow, elLevels, elKeep, elNoise]) {
    el.addEventListener("input", update);
    el.addEventListener("change", update);
  }
  new MutationObserver(update).observe(document.documentElement, { attributeFilter: ["data-theme"] });
  update();
} catch (e) {
  const out = byId("out-transforms");
  if (out) { out.className = "error"; out.textContent = "Error: " + (e.message || String(e)); }
  showError(((e.message || "").toLowerCase().includes("fetch") || (e.message || "").toLowerCase().includes("import") ? needBuild + "\n\n" : "") + (e.message || String(e)));
}
