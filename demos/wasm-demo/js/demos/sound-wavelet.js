// Audio wavelet analysis: Morlet time-frequency scalogram + Haar DWT denoising + Web Audio playback.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["rock-riff", "Rock riff"],
  ["kick-hat", "Kick & hat"],
  ["chirp", "Chirp"],
  ["chord", "Chord"],
];

function playSamples(samples) {
  const AC = window.AudioContext || window.webkitAudioContext;
  if (!AC || !samples.length) return;
  const ctx = new AC();
  // Repeat the short 256-sample cycle smoothly so the rock riff / tone is audible.
  const rate = 8000;
  const total = rate * 0.9;
  const buf = ctx.createBuffer(1, total, rate);
  const out = buf.getChannelData(0);
  const step = samples.length / 256;
  for (let i = 0; i < total; i++) {
    const idx = Math.floor((i * 0.055 * step) % samples.length);
    out[i] = samples[idx] * 0.45;
  }
  const src = ctx.createBufferSource();
  src.buffer = buf;
  src.connect(ctx.destination);
  src.start();
}

export function mount(root, { soundWaveletJson }) {
  const pick = choice(root, "Audio preset", PRESETS, "rock-riff", () => update());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Top: noisy vs wavelet-denoised waveform. Bottom: Morlet continuous wavelet time-frequency scalogram.",
    "wide",
  );
  canvas.style.minHeight = "260px";
  const say = caption(right);
  const stats = readouts(right, {
    snrIn: "Noisy SNR",
    snrOut: "Denoised SNR",
    gain: "SNR gain",
  });
  const bar = controls(right);
  const noise = bar.slider("Noise hiss", { min: 0, max: 35, step: 2, value: 18, format: (v) => (v / 100).toFixed(2) }, () => update());
  const limit = bar.slider("Haar threshold", { min: 0, max: 45, step: 2, value: 16, format: (v) => (v / 100).toFixed(2) }, () => update());
  bar.button("Listen noisy", () => data && playSamples(data.noisy));
  bar.button("Listen denoised", () => data && playSamples(data.denoised));

  const view = new View(canvas, { flat: true });
  let data = null;

  function update() {
    data = JSON.parse(soundWaveletJson(pick.value, noise.value / 100, limit.value / 100));
    const gain = data.snr_out - data.snr_in;
    stats.set({
      snrIn: `${data.snr_in.toFixed(1)} dB`,
      snrOut: `${data.snr_out.toFixed(1)} dB`,
      gain: `${gain >= 0 ? "+" : ""}${gain.toFixed(1)} dB`,
    });
    say("Unlike a single global FFT, the Morlet scalogram pins down both WHEN a pick transient or hi-hat hit occurs and WHICH frequency it excites.");
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const narrow = w < 460;
    const padL = narrow ? 18 : 34;
    const padR = 14;
    const pw = w - padL - padR;
    const splitY = ht * 0.44;

    // Top: waveform comparison (noisy gray, denoised blue).
    c.fillStyle = colors.ink;
    c.font = narrow ? "600 10px system-ui, sans-serif" : "600 11.5px system-ui, sans-serif";
    c.fillText(narrow ? "Noisy vs Haar-denoised wave" : "Waveform: noisy (gray) vs Haar wavelet denoised (blue)", padL, 16);

    const midY = (24 + splitY - 12) * 0.5;
    const ampY = (splitY - 36) * 0.42;
    const drawWave = (arr, color, lw) => {
      c.beginPath();
      arr.forEach((v, i) => {
        const x = padL + (i / (arr.length - 1)) * pw;
        const y = midY - v * ampY;
        if (i === 0) c.moveTo(x, y);
        else c.lineTo(x, y);
      });
      c.strokeStyle = color;
      c.lineWidth = lw;
      c.stroke();
    };
    drawWave(data.noisy, colors.muted + "aa", 1.2);
    drawWave(data.denoised, "#2563eb", 1.9);

    // Bottom: Morlet time-frequency scalogram heatmap.
    const scTop = splitY + 22;
    const scH = ht - scTop - 16;
    c.fillStyle = colors.ink;
    c.font = narrow ? "600 10px system-ui, sans-serif" : "600 11.5px system-ui, sans-serif";
    c.fillText(narrow ? "Morlet wavelet scalogram" : "Morlet scalogram (top = high freq, bottom = low freq)", padL, splitY + 14);

    const cw = pw / data.bins;
    const ch = scH / data.scales;
    for (let si = 0; si < data.scales; si++) {
      for (let ti = 0; ti < data.bins; ti++) {
        const v = data.scalo[si * data.bins + ti];
        const r = Math.round(15 + 235 * Math.pow(v, 0.85));
        const g = Math.round(23 + 180 * Math.pow(v, 1.1));
        const b = Math.round(62 + 170 * (1 - Math.abs(v - 0.55) * 1.4));
        c.fillStyle = `rgb(${r},${Math.min(255, g)},${Math.max(0, Math.min(255, b))})`;
        c.fillRect(padL + ti * cw, scTop + si * ch, cw + 0.6, ch + 0.6);
      }
    }
    c.strokeStyle = colors.line;
    c.strokeRect(padL, scTop, pw, scH);
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
