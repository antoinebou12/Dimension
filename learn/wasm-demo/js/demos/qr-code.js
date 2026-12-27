// A QR code that gets dirty. A real reader looks at the dirty squares and tries to get the text.

import { View, colors, mix } from "../view.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";

/** Light squares around the code. A reader needs them to find it. */
const MARGIN = 2;
const [DARK, LIGHT] = ["#15171c", "#ffffff"];
/** Places and sizes of the stains, as shares of the width. */
const STAINS = [[0.66, 0.6, 0.11], [0.32, 0.82, 0.1], [0.84, 0.4, 0.12], [0.48, 0.36, 0.12], [0.7, 0.88, 0.14], [0.2, 0.5, 0.14]];

export function mount(root, { QrLab }) {
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const canvas = stage(left, "A QR code. Paint on it with the pointer, or move the frame with the arrow keys and press space.", "tall");
  canvas.tabIndex = 0;
  canvas.style.touchAction = "none";
  canvas.style.cursor = "crosshair";
  const strip = stage(left, "One box for each byte. Wrong bytes are red.", "strip");
  const input = h("input", { id: "qr-text", type: "text", value: "I work even with a stain", maxlength: 60, style: "font: inherit; width: 100%; min-height: 2.2rem; padding: 0.3rem 0.6rem; color: var(--text); background: var(--card); border: 1px solid var(--border); border-radius: 6px", oninput: () => write() });
  right.append(h("div", { class: "control" }, h("label", { for: "qr-text" }, "Your text"), input));
  const bar = controls(right);
  const strength = bar.select("Repair bytes", [["low", "Few"], ["medium", "More"]], "medium", () => write());
  const parts = bar.toggle("Color the bytes", true, () => (dirty = true));
  bar.button("Add a stain", () => stain());
  bar.button("Clean it", () => {
    lab.wipe();
    stains = 0;
    dirty = true;
  });
  const numbers = readouts(right, { read: "The reader gets", wrong: "Wrong bytes", size: "Squares", bytes: "Bytes for text and repair" });
  const say = caption(right);
  legend(left, [["s1", "Text"], ["s2", "Repair"], ["ink", "Marks and settings"], ["bad", "Wrong"]]);
  const view = new View(canvas, { flat: true });
  const band = new View(strip, { flat: true });
  let lab = null;
  let owners = [];
  let stains = 0;
  let brush = null;
  /** Column and row under the pointer or the arrow keys. */
  let cursor = null;
  let problem = "";
  let dirty = true;

  function write() {
    dirty = true;
    try {
      const next = new QrLab(input.value, strength.value === "medium", -1);
      lab?.free();
      lab = next;
      problem = "";
    } catch (error) {
      problem = String(error);
      return;
    }
    owners = lab.owners();
    cursor = null;
    const again = stains;
    stains = 0;
    for (let i = 0; i < again; i++) stain();
  }

  /** Makes a round spot dark. Squares that were dark anyway stay right. */
  function stain() {
    const { size } = lab;
    const [x, y, r] = STAINS[stains % STAINS.length];
    const clean = lab.clean();
    for (let i = 0; i < size * size; i++) {
      const [column, row] = [i % size, Math.floor(i / size)];
      if (Math.hypot(column + 0.5 - x * size, row + 0.5 - y * size) < r * size) lab.paint(column, row, !clean[i]);
    }
    stains++;
    dirty = true;
  }

  function place() {
    const full = lab.size + 2 * MARGIN;
    const side = Math.floor(Math.min(view.width, view.height) / full);
    return { side, x: Math.round((view.width - side * lab.size) / 2), y: Math.round((view.height - side * lab.size) / 2) };
  }

  function squareAt(e) {
    const box = canvas.getBoundingClientRect();
    const { side, x, y } = place();
    const at = [Math.floor((e.clientX - box.left - x) / side), Math.floor((e.clientY - box.top - y) / side)];
    return at.every((k) => k >= 0 && k < lab.size) ? at : null;
  }

  const isWrong = ([column, row]) => lab.dirty()[row * lab.size + column] !== lab.clean()[row * lab.size + column];
  canvas.addEventListener("pointerdown", (e) => {
    const at = squareAt(e);
    if (!at) return;
    canvas.setPointerCapture(e.pointerId);
    brush = !isWrong(at);
    lab.paint(...at, brush);
    dirty = true;
  });
  canvas.addEventListener("pointermove", (e) => {
    const at = squareAt(e);
    if (String(at) === String(cursor)) return;
    cursor = at;
    if (at && brush !== null) lab.paint(...at, brush);
    dirty = true;
  });
  for (const event of ["pointerup", "pointercancel"]) canvas.addEventListener(event, () => (brush = null));
  canvas.addEventListener("pointerleave", () => {
    cursor = null;
    dirty = true;
  });
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!by && e.key !== " ") return;
    e.preventDefault();
    cursor ??= [Math.floor(lab.size / 2), Math.floor(lab.size / 2)];
    if (by) cursor = cursor.map((k, i) => Math.max(0, Math.min(lab.size - 1, k + by[i])));
    else lab.paint(...cursor, !isWrong(cursor));
    dirty = true;
  });

  function describe(wrong, text) {
    if (problem) return `This does not fit: ${problem}. The code still shows the text from before.`;
    const byte = cursor ? owners[cursor[1] * lab.size + cursor[0]] : null;
    if (brush === null && byte !== null) {
      if (byte === -2) return "These few squares have no meaning. They fill the gap at the end.";
      if (byte === -1) return "This square belongs to a mark that helps to find the code, or to the settings of the code.";
      const kind = byte < lab.textBytes ? "for the text" : "for repairs";
      return `The framed squares are byte ${byte + 1}, one of the bytes ${kind}. A single wrong square makes the whole byte wrong.`;
    }
    if (!wrong.length) return text === null ? "All bytes are right, but the settings next to the corner marks are not. The reader does not know the mask any more." : "Everything is right. Paint on the code, or add a stain.";
    if (text !== null) return `The reader found ${wrong.length === 1 ? "the wrong byte" : `all ${wrong.length} wrong bytes`} and repaired ${wrong.length === 1 ? "it" : "them"}.`;
    return wrong.length > lab.repairable ? `That is too much. The reader can repair ${lab.repairable} wrong bytes, but not ${wrong.length}.` : "The reader does not understand the settings next to the corner marks any more.";
  }

  function draw() {
    const [c, { side, x, y }] = [view.context, place()];
    const { size } = lab;
    const [clean, now] = [lab.clean(), lab.dirty()];
    const wrong = Array.from(lab.wrongBytes());
    const text = lab.text ?? null;
    view.clear();
    c.fillStyle = LIGHT;
    c.fillRect(x - MARGIN * side, y - MARGIN * side, side * (size + 2 * MARGIN), side * (size + 2 * MARGIN));
    const framed = cursor ? owners[cursor[1] * size + cursor[0]] : null;
    for (let i = 0; i < size * size; i++) {
      const [left, top] = [x + side * (i % size), y + side * Math.floor(i / size)];
      const tint = owners[i] < 0 ? null : owners[i] < lab.textBytes ? colors.s1 : colors.s2;
      let color = now[i] ? DARK : LIGHT;
      if (parts.checked && tint) color = now[i] ? mix(tint, DARK, 0.35) : mix(tint, LIGHT, 0.82);
      c.fillStyle = color;
      c.fillRect(left, top, side, side);
      if (now[i] !== clean[i]) {
        c.fillStyle = colors.bad;
        c.fillRect(left + 0.28 * side, top + 0.28 * side, 0.44 * side, 0.44 * side);
      }
    }
    if (cursor) {
      c.strokeStyle = colors.bad;
      c.lineWidth = 2;
      const same = framed >= 0 ? (i) => owners[i] === framed : (i) => i === cursor[1] * size + cursor[0];
      for (let i = 0; i < size * size; i++) {
        if (!same(i)) continue;
        const [column, row] = [i % size, Math.floor(i / size)];
        // Only the outer edges of the eight squares.
        const edges = [[-1, 0, 0, 0, 0, 1], [1, 0, 1, 0, 1, 1], [0, -1, 0, 0, 1, 0], [0, 1, 0, 1, 1, 1]];
        for (const [dx, dy, ax, ay, bx, by] of edges) {
          const inside = column + dx >= 0 && column + dx < size && row + dy >= 0 && row + dy < size;
          if (inside && same(i + dx + dy * size)) continue;
          c.beginPath();
          c.moveTo(x + side * (column + ax), y + side * (row + ay));
          c.lineTo(x + side * (column + bx), y + side * (row + by));
          c.stroke();
        }
      }
    }
    const all = lab.textBytes + lab.repairBytes;
    const width = band.width / all;
    band.clear();
    for (let i = 0; i < all; i++) {
      band.context.fillStyle = wrong.includes(i) ? colors.bad : i < lab.textBytes ? colors.s1 : colors.s2;
      band.context.fillRect(i * width + 1, i === framed ? 0 : 4, width - 2, band.height - (i === framed ? 0 : 8));
    }
    numbers.set({
      read: text === null ? "nothing" : `“${text}”`,
      wrong: `${wrong.length} of at most ${lab.repairable}`,
      size: `${size} × ${size}`,
      bytes: `${lab.textBytes} + ${lab.repairBytes}`,
    });
    say(describe(wrong, text));
  }

  write();
  stain();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty || band.dirty) draw();
      dirty = view.dirty = band.dirty = false;
    },
  };
}
