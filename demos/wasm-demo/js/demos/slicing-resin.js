// Interactive SLA/MSLA resin slicer: LCD exposure mask, floating islands, suction cups and peel profile.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const PARTS = [
  ["cup", "Hollow cup (inverted)"],
  ["arch", "Arch + keystone"],
  ["bracket", "Cantilever bracket"],
  ["hollow-sphere", "Hollow sphere"],
];

export function mount(root, { sliceResinPreview }) {
  const partPick = choice(root, "Part", PARTS, "cup", () => update());

  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const maskCanvas = stage(left, "LCD resin exposure mask showing cured pixels, previous layer ghost, floating islands and suction cups.", "square");
  const profileCanvas = stage(left, "Cured cross-section area across all resin layers (peel force proxy), with island and suction markers.", "short");

  const say = caption(right);
  const stats = readouts(right, {
    layer: "Layer",
    area: "Cured area",
    peak: "Peak area",
    islands: "Islands (total)",
    suction: "Suction (total)",
  });
  const bar = controls(right);
  const layerSlider = bar.slider("Layer", { min: 0, max: 100, value: 42, format: (v) => `${v}%` }, () => update());
  const tiltX = bar.slider("Tilt X", { min: -45, max: 45, value: 0, format: (v) => `${v} deg` }, () => update());
  const tiltY = bar.slider("Tilt Y", { min: -45, max: 45, value: 0, format: (v) => `${v} deg` }, () => update());
  const aaToggle = bar.toggle("Anti-aliasing (2x2)", true, () => update());
  const showPrev = bar.toggle("Show previous layer ghost", true, () => drawMask());
  bar.button("Tilt 38 deg (fix print)", () => {
    tiltX.value = "38";
    tiltY.value = "12";
    update();
  });
  bar.button("Set upright (0 deg)", () => {
    tiltX.value = "0";
    tiltY.value = "0";
    update();
  });

  const maskView = new View(maskCanvas, { flat: true });
  const profileView = new View(profileCanvas, { flat: true });
  let meta = null;
  let exposure = null;
  let prevExposure = null;
  let islandMask = null;
  let suctionMask = null;

  function update() {
    try {
      const res = sliceResinPreview(
        partPick.value,
        Number(tiltX.value),
        Number(tiltY.value),
        Number(layerSlider.value) / 100,
        88,
        aaToggle.checked,
      );
      meta = JSON.parse(res.metaJson);
      exposure = res.exposure;
      prevExposure = res.prevExposure;
      islandMask = res.islandMask;
      suctionMask = res.suctionMask;
      res.free();

      stats.set({
        layer: `${meta.layer_index + 1} / ${meta.total_layers} (${meta.z.toFixed(1)} mm)`,
        area: `${Math.round(meta.area)} mm^2`,
        peak: `${Math.round(meta.peak_area)} mm^2`,
        islands: `${meta.islands} (${meta.total_islands})`,
        suction: `${meta.suction} (${meta.total_suction})`,
      });

      if (meta.total_suction > 0) {
        say("Purple pocket = sealed suction cup trapping resin against the build plate. Click 'Tilt 38 deg (fix print)' to vent the cavity.");
      } else if (meta.total_islands > 0) {
        say("Red pixels = floating islands cured in mid-air without touching the previous layer. Orange dots mark suggested supports.");
      } else {
        say("No suction cups or floating islands detected across this orientation. Smooth peel-force profile.");
      }
      draw();
    } catch (err) {
      say(String(err));
    }
  }

  function drawMask() {
    if (!meta || !exposure) return;
    const c = maskView.context;
    const w = maskView.width, ht = maskView.height;
    const n = meta.grid;
    const img = c.createImageData(n, n);
    const d = img.data;
    const ghost = showPrev.checked;

    for (let y = 0; y < n; y++) {
      for (let x = 0; x < n; x++) {
        // Flip Y so +Y is up.
        const si = (n - 1 - y) * n + x;
        const di = (y * n + x) * 4;
        const ex = exposure[si];
        const pv = ghost ? prevExposure[si] : 0;
        const isIsl = islandMask[si] > 0;
        const isSuc = suctionMask[si] > 0;

        if (isIsl) {
          d[di] = 239; d[di + 1] = 68; d[di + 2] = 68; d[di + 3] = 255;
        } else if (isSuc) {
          d[di] = 168; d[di + 1] = 85; d[di + 2] = 247; d[di + 3] = 220;
        } else if (ex > 0) {
          const f = ex / 255;
          d[di] = Math.round(18 + 215 * f);
          d[di + 1] = Math.round(24 + 225 * f);
          d[di + 2] = Math.round(38 + 217 * f);
          d[di + 3] = 255;
        } else if (pv > 40) {
          d[di] = 30; d[di + 1] = 58; d[di + 2] = 95; d[di + 3] = 255;
        } else {
          d[di] = 15; d[di + 1] = 23; d[di + 2] = 42; d[di + 3] = 255;
        }
      }
    }

    const off = document.createElement("canvas");
    off.width = n; off.height = n;
    off.getContext("2d").putImageData(img, 0, 0);

    maskView.clear();
    c.imageSmoothingEnabled = false;
    c.drawImage(off, 0, 0, w, ht);

    // Draw recommended support markers on island centroids.
    const bw = meta.bounds_max[0] - meta.bounds_min[0];
    const bh = meta.bounds_max[1] - meta.bounds_min[1];
    for (const sp of meta.supports) {
      const px = ((sp[0] - meta.bounds_min[0]) / bw) * w;
      const py = (1 - (sp[1] - meta.bounds_min[1]) / bh) * ht;
      c.beginPath();
      c.arc(px, py, 6, 0, Math.PI * 2);
      c.strokeStyle = "#fb923c";
      c.lineWidth = 2;
      c.stroke();
      c.beginPath();
      c.arc(px, py, 2.5, 0, Math.PI * 2);
      c.fillStyle = "#ffffff";
      c.fill();
    }

    // Legend pill at bottom-left.
    c.fillStyle = "rgba(15, 23, 42, 0.78)";
    c.fillRect(8, 8, 224, 22);
    c.fillStyle = "#f8fafc";
    c.font = "600 10.5px system-ui, sans-serif";
    c.fillText("White: UV cure  Red: island  Purple: suction", 14, 22);
  }

  function drawProfile() {
    if (!meta || !meta.profile.length) return;
    const c = profileView.context;
    const w = profileView.width, ht = profileView.height;
    const pal = colors;
    profileView.clear();

    const pad = { l: 38, r: 12, t: 18, b: 22 };
    const pw = Math.max(10, w - pad.l - pad.r);
    const ph = Math.max(10, ht - pad.t - pad.b);
    const prof = meta.profile;
    const maxA = Math.max(meta.peak_area, 100);

    // Axes.
    c.strokeStyle = pal.line;
    c.lineWidth = 1;
    c.beginPath();
    c.moveTo(pad.l, pad.t); c.lineTo(pad.l, pad.t + ph); c.lineTo(pad.l + pw, pad.t + ph);
    c.stroke();

    // Area curve.
    c.beginPath();
    for (let i = 0; i < prof.length; i++) {
      const x = pad.l + (i / Math.max(1, prof.length - 1)) * pw;
      const y = pad.t + ph - (prof[i].area / maxA) * ph;
      if (i === 0) c.moveTo(x, y); else c.lineTo(x, y);
    }
    c.strokeStyle = "#2563eb";
    c.lineWidth = 2;
    c.stroke();
    c.lineTo(pad.l + pw, pad.t + ph);
    c.lineTo(pad.l, pad.t + ph);
    c.closePath();
    c.fillStyle = "rgba(37, 99, 235, 0.14)";
    c.fill();

    // Flag layers with suction (purple) or islands (red).
    for (let i = 0; i < prof.length; i++) {
      const x = pad.l + (i / Math.max(1, prof.length - 1)) * pw;
      if (prof[i].suction > 0) {
        c.fillStyle = "rgba(168, 85, 247, 0.65)";
        c.fillRect(x - 1.5, pad.t + ph - 6, 3, 6);
      }
      if (prof[i].islands > 0) {
        c.fillStyle = "#ef4444";
        c.beginPath();
        c.arc(x, pad.t + 5, 3, 0, Math.PI * 2);
        c.fill();
      }
    }

    // Current layer marker.
    const curX = pad.l + (meta.layer_index / Math.max(1, prof.length - 1)) * pw;
    c.strokeStyle = "#f97316";
    c.lineWidth = 2;
    c.beginPath();
    c.moveTo(curX, pad.t); c.lineTo(curX, pad.t + ph);
    c.stroke();

    c.fillStyle = pal.ink;
    c.font = "600 10.5px system-ui, sans-serif";
    c.fillText("Peel force (cured mm^2) across height", pad.l + 4, 12);
    c.font = "10px system-ui, sans-serif";
    c.fillText(`${Math.round(maxA)}`, 4, pad.t + 8);
    c.fillText("0", 24, pad.t + ph);
    c.fillText("0 mm", pad.l, ht - 6);
    c.fillText(`${Math.round(prof[prof.length - 1].z)} mm`, pad.l + pw - 34, ht - 6);
  }

  function draw() {
    maskView.dirty = false;
    profileView.dirty = false;
    drawMask();
    drawProfile();
  }

  update();
  return {
    redraw: draw,
    frame() {
      if (maskView.dirty || profileView.dirty) draw();
    },
  };
}
