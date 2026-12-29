// 3-panel 2D FFT image filter: Original | Centered Log Spectrum + Mask | Reconstructed.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const IMAGES = [
  ["noisy-stripes", "Noisy stripes"],
  ["house", "House"],
  ["checker", "Checker"],
  ["rings", "Rings"],
];

const FILTERS = [
  ["notch", "Notch"],
  ["lowpass", "Low-pass"],
  ["highpass", "High-pass"],
  ["bandpass", "Band-pass"],
];

export function mount(root, { fftImageJson }) {
  const imgPick = choice(root, "Input image", IMAGES, "noisy-stripes", () => update());
  const filPick = choice(root, "Frequency mask", FILTERS, "notch", () => update());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Three side-by-side panels: original image, centered 2D FFT log-magnitude spectrum with active mask, and inverse-FFT reconstructed image.",
    "wide",
  );
  const say = caption(right);
  const stats = readouts(right, {
    psnr: "PSNR",
    energy: "Spectral energy kept",
    filter: "Active mask",
  });
  const bar = controls(right);
  const radius = bar.slider("Cutoff radius", { min: 2, max: 32, value: 12, format: (v) => `${v} px` }, () => update());
  const bw = bar.slider("Bandwidth / notch", { min: 2, max: 12, value: 3, format: (v) => `${v} px` }, () => update());

  const view = new View(canvas, { flat: true });
  let data = null;

  function drawGray(ctx, pixels, n, dx, dy, size, maskOverlay = null) {
    const off = document.createElement("canvas");
    off.width = n;
    off.height = n;
    const oc = off.getContext("2d");
    const img = oc.createImageData(n, n);
    for (let i = 0; i < n * n; i++) {
      const v = pixels[i];
      const o = i * 4;
      if (maskOverlay && maskOverlay[i] === 0) {
        // Tint blocked frequency regions softly red so the active mask is unmistakable.
        img.data[o] = Math.min(255, Math.round(v * 0.45 + 115));
        img.data[o + 1] = Math.round(v * 0.25);
        img.data[o + 2] = Math.round(v * 0.25);
      } else {
        img.data[o] = v;
        img.data[o + 1] = v;
        img.data[o + 2] = v;
      }
      img.data[o + 3] = 255;
    }
    oc.putImageData(img, 0, 0);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(off, dx, dy, size, size);
    ctx.strokeStyle = colors.line;
    ctx.lineWidth = 1.2;
    ctx.strokeRect(dx, dy, size, size);
  }

  function update() {
    data = JSON.parse(fftImageJson(imgPick.value, filPick.value, radius.value, bw.value));
    stats.set({
      psnr: `${data.psnr_db.toFixed(1)} dB`,
      energy: `${data.energy_pct.toFixed(1)}%`,
      filter: filPick.value,
    });
    if (imgPick.value === "noisy-stripes" && filPick.value === "notch") {
      say("Notch zeroes out the two bright diagonal stripe peaks in the 2D spectrum while leaving all real edges crisp.");
    } else if (filPick.value === "lowpass") {
      say("Low-pass keeps only the central DC region, blurring sharp edges into smooth shading.");
    } else if (filPick.value === "highpass") {
      say("High-pass removes the central DC shading and keeps only sharp edges and fine textures.");
    } else {
      say("Band-pass isolates spatial frequencies inside a narrow ring around the cutoff radius.");
    }
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const gap = 12;
    const top = 30;
    const panelSize = Math.floor(Math.min((w - gap * 4) / 3, ht - top - 16));
    const startX = (w - (panelSize * 3 + gap * 2)) * 0.5;
    const y = top + (ht - top - 16 - panelSize) * 0.5;

    const titles = ["Original", "2D FFT (shifted)", "Reconstructed"];
    c.font = w < 460 ? "600 10px system-ui, sans-serif" : "600 12px system-ui, sans-serif";
    c.fillStyle = colors.ink;
    c.textAlign = "center";

    drawGray(c, data.original, data.size, startX, y, panelSize);
    drawGray(c, data.spectrum, data.size, startX + panelSize + gap, y, panelSize, data.mask);
    drawGray(c, data.reconstructed, data.size, startX + (panelSize + gap) * 2, y, panelSize);

    titles.forEach((t, i) => {
      c.fillText(t, startX + i * (panelSize + gap) + panelSize * 0.5, y - 9);
    });
    c.textAlign = "left";
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
