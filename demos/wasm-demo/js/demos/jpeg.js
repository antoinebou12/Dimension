// The same picture before and after JPEG. The browser itself decodes the bytes of our encoder.

import { View } from "../view.js";
import { choice, controls, h, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const [WIDTH, HEIGHT] = [256, 192];
const START = [58, 58];
const kilobytes = (bytes) => `${(bytes / 1000).toFixed(1)} kB`;

export function mount(root, { testPicture, jpegEncode, jpegSimilarity }) {
  const shown = choice(root, "Right picture", [["jpeg", "Show the JPEG"], ["lost", "Show what got lost"]], "jpeg", () => paint());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div"), h("div")];
  pair.append(left, right);
  left.append(h("h3", {}, "Original"));
  const before = new View(stage(left, "A lighthouse at sunset. Drag to move the picture.", "grab"), { flat: true });
  const title = h("h3");
  right.append(title);
  const after = new View(stage(right, "The same picture after JPEG. Drag to move the picture.", "grab"), { flat: true });
  const numbers = readouts(root, {
    raw: "Original", size: "JPEG file", times: "Times smaller", bits: "Bits per pixel", similar: "Similarity (PSNR)",
  });
  const bar = controls(root);
  const quality = bar.slider("Quality", { min: 1, max: 100, value: 20 }, () => encode());
  const zoom = bar.slider("Zoom", { min: 1, max: 12, step: 0.5, value: 4, format: (v) => `${v}×` }, () => move(0, 0));
  const quarter = bar.toggle("Colors with half the width and height", true, () => encode());
  const grid = bar.toggle("Show the blocks", false, () => (before.dirty = after.dirty = true));

  const original = testPicture(WIDTH, HEIGHT);
  const images = [new Pixels(WIDTH, HEIGHT).rgb(original), new Pixels(WIDTH, HEIGHT)];
  let decoded = null;
  let latest = 0;
  let center = [...START];

  async function encode() {
    const mine = ++latest;
    const bytes = jpegEncode(original, WIDTH, quality.value, quarter.checked);
    const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/jpeg" }));
    // A newer slider position may have been faster.
    if (mine !== latest) return;
    const reader = new OffscreenCanvas(WIDTH, HEIGHT).getContext("2d", { willReadFrequently: true });
    reader.drawImage(bitmap, 0, 0);
    const { data } = reader.getImageData(0, 0, WIDTH, HEIGHT);
    decoded = new Uint8Array(3 * WIDTH * HEIGHT);
    for (let i = 0; i < decoded.length; i++) decoded[i] = data[Math.floor(i / 3) * 4 + (i % 3)];
    numbers.set({
      raw: kilobytes(original.length),
      size: kilobytes(bytes.length),
      times: (original.length / bytes.length).toFixed(1),
      bits: ((8 * bytes.length) / (WIDTH * HEIGHT)).toFixed(2),
      similar: `${jpegSimilarity(original, decoded).toFixed(1)} dB`,
    });
    paint();
  }

  function paint() {
    if (!decoded) return;
    const lost = shown.value === "lost";
    title.textContent = lost ? "Difference, 5 times stronger" : "JPEG";
    images[1].rgb(lost ? original.map((v, i) => Math.max(0, Math.min(255, 128 + 5 * (decoded[i] - v)))) : decoded);
    after.dirty = true;
  }

  /** Pixels of the page for each pixel of the picture. */
  const scaleOf = (view) => zoom.value * Math.min(view.width / WIDTH, view.height / HEIGHT);

  function move(dx, dy) {
    const room = [WIDTH, HEIGHT].map((size, i) => {
      const half = (i ? before.height : before.width) / scaleOf(before) / 2;
      return half > size / 2 ? [size / 2, size / 2] : [half, size - half];
    });
    center = center.map((c, i) => Math.max(room[i][0], Math.min(room[i][1], c + (i ? dy : dx))));
    before.dirty = after.dirty = true;
  }

  for (const view of [before, after]) {
    const { canvas } = view;
    let last = null;
    canvas.tabIndex = 0;
    canvas.addEventListener("pointerdown", (e) => {
      last = [e.clientX, e.clientY];
      canvas.setPointerCapture(e.pointerId);
    });
    canvas.addEventListener("pointermove", (e) => {
      if (!last) return;
      const scale = scaleOf(view);
      move((last[0] - e.clientX) / scale, (last[1] - e.clientY) / scale);
      last = [e.clientX, e.clientY];
    });
    const stop = () => (last = null);
    canvas.addEventListener("pointerup", stop);
    canvas.addEventListener("pointercancel", stop);
    canvas.addEventListener("keydown", (e) => {
      const step = { ArrowLeft: [-8, 0], ArrowRight: [8, 0], ArrowUp: [0, -8], ArrowDown: [0, 8] }[e.key];
      if (!step) return;
      e.preventDefault();
      move(...step);
    });
  }

  function draw(view, image) {
    view.clear();
    const scale = scaleOf(view);
    const [x, y] = [view.width / 2 - center[0] * scale, view.height / 2 - center[1] * scale];
    image.draw(view.context, x, y, WIDTH * scale, HEIGHT * scale);
    if (!grid.checked) return;
    const c = view.context;
    c.strokeStyle = "rgba(255, 255, 255, 0.55)";
    c.lineWidth = 1;
    c.beginPath();
    for (let i = 0; i <= WIDTH; i += 8) {
      c.moveTo(x + i * scale, y);
      c.lineTo(x + i * scale, y + HEIGHT * scale);
    }
    for (let i = 0; i <= HEIGHT; i += 8) {
      c.moveTo(x, y + i * scale);
      c.lineTo(x + WIDTH * scale, y + i * scale);
    }
    c.stroke();
  }

  encode();
  move(0, 0);
  return {
    redraw: () => (before.dirty = after.dirty = true),
    frame() {
      [before, after].forEach((view, i) => {
        if (view.dirty) draw(view, images[i]);
        view.dirty = false;
      });
    },
  };
}
