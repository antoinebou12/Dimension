// Five bytes with two repair bytes. Two checks find one wrong byte and put it right.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, readouts, stage } from "../ui.js";

const WORD = [72, 101, 108, 108, 111];
const BITS = 8;

export function mount(root, { qrProtect, qrRepair }) {
  const canvas = stage(root, "Seven bytes with eight bits each. Click on a bit to turn it around, or use the arrow keys and space.");
  canvas.tabIndex = 0;
  canvas.style.cursor = "pointer";
  const numbers = readouts(root, { first: "First check", second: "Second check", powers: "As powers of 2", place: "The wrong byte", fix: "Repaired" });
  const say = caption(root);
  const bar = controls(root);
  bar.button("Make it right again", () => reset());
  bar.button("Two wrong bytes", () => {
    reset();
    flip(1, 2);
    flip(4, 5);
  });
  const view = new View(canvas, { flat: true });
  const right = qrProtect(Uint8Array.from(WORD));
  let bytes = [];
  let cursor = null;
  let dirty = true;

  const reset = () => {
    bytes = Array.from(right);
    dirty = true;
  };
  const flip = (i, bit) => {
    bytes[i] ^= 128 >> bit;
    dirty = true;
  };

  function layout() {
    const w = Math.min(view.width / (bytes.length + 0.4), 92);
    const side = Math.min(w * 0.42, (view.height - 92) / BITS);
    return { w, side, x: (view.width - w * bytes.length) / 2, y: 38 };
  }

  canvas.addEventListener("click", (e) => {
    const box = canvas.getBoundingClientRect();
    const { w, side, x, y } = layout();
    const at = [Math.floor((e.clientX - box.left - x) / w), Math.floor((e.clientY - box.top - y) / side)];
    if (at[0] >= 0 && at[0] < bytes.length && at[1] >= 0 && at[1] < BITS) flip(...at);
  });
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!by && e.key !== " ") return;
    e.preventDefault();
    cursor ??= [2, 3];
    if (by) cursor = [(cursor[0] + by[0] + bytes.length) % bytes.length, (cursor[1] + by[1] + BITS) % BITS];
    else flip(...cursor);
    dirty = true;
  });

  const shown = (byte) => (byte > 32 && byte < 127 ? `${byte} “${String.fromCharCode(byte)}”` : String(byte));

  function draw() {
    const [first, second, a, b, place, bits] = qrRepair(Uint8Array.from(bytes));
    const wrong = bytes.flatMap((byte, i) => (byte === right[i] ? [] : [i]));
    const { w, side, x, y } = layout();
    const c = view.context;
    view.clear();
    c.textAlign = "center";
    bytes.forEach((byte, i) => {
      const middle = x + (i + 0.5) * w;
      const color = i < WORD.length ? colors.s1 : colors.s2;
      if (i === place) {
        c.fillStyle = fade(colors.good, 0.16);
        c.fillRect(x + i * w + 2, 4, w - 4, view.height - 8);
      }
      c.font = "600 13px system-ui, sans-serif";
      c.fillStyle = colors.ink;
      c.fillText(i < WORD.length ? `Byte ${i + 1}` : `Repair ${i - WORD.length + 1}`, middle, 24, w - 4);
      for (let bit = 0; bit < BITS; bit++) {
        const on = byte & (128 >> bit);
        const changed = (byte ^ right[i]) & (128 >> bit);
        const [left, top] = [middle - side / 2, y + bit * side];
        c.fillStyle = on ? color : mix(colors.stage, color, 0.14);
        c.fillRect(left + 1, top + 1, side - 2, side - 2);
        if (i === place && bits & (128 >> bit)) {
          c.strokeStyle = colors.good;
          c.lineWidth = 3;
          c.strokeRect(left + 2, top + 2, side - 4, side - 4);
        }
        if (changed) {
          c.fillStyle = colors.bad;
          c.beginPath();
          c.arc(middle, top + side / 2, side * 0.16, 0, 7);
          c.fill();
        }
        if (cursor?.[0] === i && cursor[1] === bit && document.activeElement === canvas) {
          c.strokeStyle = colors.ink;
          c.lineWidth = 2;
          c.strokeRect(left, top, side, side);
        }
      }
      c.fillStyle = byte === right[i] ? colors.ink : colors.bad;
      c.fillText(String(byte), middle, y + BITS * side + 20);
      if (i === place) {
        c.fillStyle = colors.good;
        c.fillText(String(byte ^ bits), middle, y + BITS * side + 38);
      }
    });
    const found = place >= 0;
    numbers.set({
      first, second,
      powers: first && second ? `2^${a} and 2^${b}` : "–",
      place: found ? place + 1 : first || second ? "not found" : "none",
      fix: found ? `${bytes[place]} → ${shown(bytes[place] ^ bits)}` : "–",
    });
    if (!wrong.length) say("Both checks give 0, so everything is right. Click on a square and see what the checks say.");
    else if (wrong.length === 1) say(`The powers differ by ${(b - a + 255) % 255}. So the wrong byte has ${(b - a + 255) % 255} bytes behind it: it is number ${place + 1}. The first check, ${first}, says which bits to turn around.`);
    else if (found) say(`${wrong.length} bytes are wrong, and two checks are not enough for that. The program believes that only byte ${place + 1} is wrong, and makes it worse.`);
    else say(`${wrong.length} bytes are wrong, and two checks are not enough for that. At least the program notices that something does not fit.`);
  }

  reset();
  flip(2, 4);
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
