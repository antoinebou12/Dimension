// Places and roads for the page about graphs: how they look on a map, and as strings that hang in the air.

import { colors, fade, mix } from "../../demos/js/view.js";

export const LETTERS = "ABCDEFGHIJKLMNOP";

/** Text on a small sign, in the middle of a road. */
export function sign(view, [x, y], text, { color = colors["ink-2"], frame = null, lift = 30, size = 12 } = {}) {
  view.push(lift, (c) => {
    c.font = `600 ${size}px system-ui, sans-serif`;
    const [wide, high] = [c.measureText(text).width / 2 + 5, size / 2 + 4];
    c.beginPath();
    c.roundRect(x - wide, y - high, 2 * wide, 2 * high, high);
    c.fillStyle = colors.stage;
    c.fill();
    if (frame) {
      c.strokeStyle = frame;
      c.lineWidth = 2;
      c.stroke();
    }
    c.fillStyle = color;
    c.textAlign = "center";
    c.fillText(text, x, y + 0.36 * size);
  });
}

/** A place with its letter. */
export function disc(view, [x, y], letter, color, { radius = 13, ring = null, hollow = false, lift = 60 } = {}) {
  view.push(lift, (c) => {
    c.beginPath();
    c.arc(x, y, radius + (ring ? 5 : 2), 0, 7);
    c.fillStyle = colors.stage;
    c.fill();
    if (ring) {
      c.strokeStyle = ring;
      c.lineWidth = 3;
      c.stroke();
    }
    c.beginPath();
    c.arc(x, y, radius, 0, 7);
    c.fillStyle = hollow ? mix(colors.stage, color, 0.16) : color;
    c.fill();
    if (hollow) {
      c.strokeStyle = color;
      c.lineWidth = 2;
      c.stroke();
    }
    c.font = `700 ${radius + 1}px system-ui, sans-serif`;
    c.textAlign = "center";
    c.fillStyle = hollow ? colors.ink : "#ffffff";
    c.fillText(letter, x, y + 0.36 * radius);
  });
}

/** The first place around a disc, below, above or beside it, that is not on one of the `others`. */
export function beside([x, y], others, far, first = 1) {
  const places = [[0, first * far], [far + 4, 0], [-far - 4, 0], [0, -first * far]].map(([a, b]) => [x + a, y + b]);
  const free = (p) => Math.min(...others.map(([a, b]) => Math.max(Math.abs(a - p[0]) / 24, Math.abs(b - p[1]) / 18)));
  return places.find((p) => free(p) > 1) ?? places.toSorted((p, q) => free(q) - free(p))[0];
}

/** A line through pixels. */
export function stroke(view, pixels, color, width, { lift = 0, dash = [] } = {}) {
  view.push(lift, (c) => {
    c.beginPath();
    for (const [x, y] of pixels) c.lineTo(x, y);
    c.setLineDash(dash);
    c.strokeStyle = color;
    c.lineWidth = width;
    c.lineJoin = c.lineCap = "round";
    c.stroke();
    c.setLineDash([]);
  });
}

/** An arrow head at a part of the way along pixels. */
export function head(view, pixels, color, { part = 0.7, size = 9, lift = 1 } = {}) {
  const i = Math.max(1, Math.round(part * (pixels.length - 1)));
  const [[x0, y0], [x1, y1]] = [pixels[i - 1], pixels[i]];
  const turn = Math.atan2(y1 - y0, x1 - x0);
  const at = (along, across) => [x1 + along * Math.cos(turn) - across * Math.sin(turn), y1 + along * Math.sin(turn) + across * Math.cos(turn)];
  view.push(lift, (c) => {
    c.beginPath();
    for (const p of [at(size, 0), at(-0.4 * size, 0.7 * size), at(-0.4 * size, -0.7 * size)]) c.lineTo(...p);
    c.fillStyle = color;
    c.fill();
  });
}

/** The table below the picture in 3D, with thin lines. */
export function table(view, [wide, high], step = 1) {
  if (view.flat) return;
  const shown = Math.min(1, 3 * view.part);
  view.polygon([[-wide, -high, 0], [wide, -high, 0], [wide, high, 0], [-wide, high, 0]], { fill: fade(mix(colors.stage, colors.ink, 0.07), shown), lift: -1e4 });
  for (let x = -wide; x <= wide + 1e-6; x += step) view.line([x, -high, 0], [x, high, 0], fade(colors.line, shown), 1, { lift: -9e3 });
  for (let y = -high; y <= high + 1e-6; y += step) view.line([-wide, y, 0], [wide, y, 0], fade(colors.line, shown), 1, { lift: -9e3 });
}

/**
 * Tells apart a click and a drag. `find(x, y)` names what is at a pixel, `move(what, place)` gets each
 * new place while the picture is flat, and `click(what)` is called if the pointer stayed where it was.
 */
export function pointer(view, { find, move, click }) {
  const { canvas } = view;
  let [held, from, far] = [null, null, false];
  const spot = (e) => {
    const box = canvas.getBoundingClientRect();
    return [e.clientX - box.left, e.clientY - box.top];
  };
  canvas.addEventListener("pointerdown", (e) => {
    from = spot(e);
    far = false;
    held = find(...from);
    if (!held || !view.flat || !held.moves) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    const at = spot(e);
    if (!from) {
      canvas.style.cursor = find(...at) ? "pointer" : "";
      return;
    }
    far ||= Math.hypot(at[0] - from[0], at[1] - from[1]) > 4;
    if (far && view.busy) move(held, view.unproject(e));
  });
  const stop = (e) => {
    if (from && !far && held && e.type === "pointerup") click(held);
    [held, from] = [null, null];
    view.busy = false;
  };
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);
  // A finger on a place moves it, and elsewhere it scrolls the page.
  canvas.addEventListener("touchstart", (e) => view.busy && e.preventDefault(), { passive: false });
}
