// The Internet checksum as an addition on paper, one 16-bit word after the other.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, legend, player, readouts, stage } from "../ui.js";
import { box, groups, hexWord, segment, write } from "../networks.js";

const EXAMPLE = [0x00, 0x01, 0xf2, 0x03, 0xf4, 0xf5, 0xf6, 0xf7];

export function mount(root, { packetBuild, checksumSteps, internetChecksum }) {
  const data = choice(root, "Data", [["header", "An IPv4 header"], ["example", "Example of RFC 1071"]], "header", () => build());
  const canvas = stage(root, "The words on the left, and the current addition bit by bit on the right");
  canvas.style.height = "20.5rem";
  legend(root, [["s1", "Sum so far"], ["s2", "Next word"], ["s3", "New sum"], ["bad", "Carry that comes around"]]);
  const steps = player(root, { label: "Step", interval: 1.1, onChange: () => show() });
  const numbers = readouts(root, { sum: "Sum so far", result: "All bits turned around", word: "Words" });
  const say = caption(root);
  const bar = controls(root);
  const received = bar.toggle("Test it like the receiver", false, () => build());
  const swapped = bar.toggle("Swap two words", false, () => build());

  const view = new View(canvas, { flat: true });
  let bytes = [];
  let place = 0;
  let rows = [];
  let dirty = true;

  function build() {
    if (data.value === "header") {
      const frame = packetBuild("udp", "192.0.2.10", "198.51.100.7", 49152, 7, 64, "Hello, network!");
      bytes = Array.from(frame.slice(14, 34));
      place = 5; // the checksum is the sixth word
    } else {
      bytes = [...EXAMPLE];
      const sum = internetChecksum(Uint8Array.from(bytes));
      bytes.push(sum >> 8, sum & 255);
      place = 4;
    }
    if (!received.checked) bytes[2 * place] = bytes[2 * place + 1] = 0;
    if (swapped.checked) {
      const [a, b] = [bytes.slice(2, 4), bytes.slice(6, 8)];
      bytes.splice(2, 2, ...b);
      bytes.splice(6, 2, ...a);
    }
    rows = groups(checksumSteps(Uint8Array.from(bytes)), 3);
    steps.setMax(rows.length + 1, Math.min(steps.step, rows.length + 1));
    show();
  }

  const before = (step) => (step < 2 ? 0 : rows[step - 2][2]);

  function show() {
    dirty = true;
    if (!rows.length) return;
    const { step } = steps;
    const last = rows.at(-1)[2];
    const result = internetChecksum(Uint8Array.from(bytes));
    numbers.set({
      sum: hexWord(step === 0 ? 0 : (rows[step - 1]?.[2] ?? last)),
      result: step > rows.length ? hexWord(result) : "–",
      word: rows.length,
    });
    if (step === 0) say(received.checked ? "The receiver adds all words, with the checksum that came along." : "The sender starts with zero in the place of the checksum.");
    else if (step <= rows.length) {
      const [word, plain, sum] = rows[step - 1];
      const carry = plain > 0xffff;
      say(`${hexWord(before(step))} + ${hexWord(word)} = ${plain.toString(16).padStart(4, "0")}. ${carry ? `This needs 17 bits. The first one comes around and is added at the end: ${hexWord(sum)}.` : "It fits into 16 bits, so nothing comes around."}`);
    } else if (received.checked) say(result === 0 ? "The sum is ffff, and with all bits turned around it is zero. So the header is fine." : `The result is ${hexWord(result)} and not zero, so something changed.`);
    else say(`Turn all bits around: ${hexWord(last)} becomes ${hexWord(result)}. This is the checksum. It is exactly what is missing to ffff.`);
  }

  /** 16 bits from the right edge. A 17th one stands alone in front. */
  function line(c, value, y, color, { x, cell, name, carry = false, faded = false }) {
    for (let i = 0; i < 16; i++) {
      const on = (value >> (15 - i)) & 1;
      const left = x + (i + 1) * cell + Math.floor(i / 4) * 4;
      box(c, left, y, cell - 2, cell * 1.15, { fill: on ? fade(color, faded ? 0.45 : 1) : fade(color, 0.16), radius: 3 });
      write(c, String(on), left + cell / 2 - 1, y + cell * 0.6, { mono: true, size: Math.min(14, cell * 0.62), color: on ? "#ffffff" : colors.muted });
    }
    if (carry) {
      box(c, x - 2, y, cell - 2, cell * 1.15, { fill: colors.bad, radius: 3 });
      write(c, "1", x + cell / 2 - 3, y + cell * 0.6, { mono: true, size: Math.min(14, cell * 0.62), color: "#ffffff" });
    }
    write(c, name, x + cell, y - 9, { size: 12, align: "left", color: colors["ink-2"], weight: 400 });
    write(c, hexWord(value & 0xffff), x + 17 * cell + 12, y - 9, { size: 13, align: "right", mono: true });
  }

  function draw() {
    const c = view.context;
    const { step } = steps;
    view.clear();
    // The words, from the top to the bottom.
    const listWidth = view.width < 520 ? 58 : 110;
    const height = Math.min(30, (view.height - 24) / rows.length);
    rows.forEach(([word], i) => {
      const y = 12 + i * height;
      const now = i === step - 1;
      const done = i < step - 1;
      box(c, 10, y, listWidth - 16, height - 4, { fill: now ? colors.s2 : fade(done ? colors.s1 : colors.shape, 0.22), stroke: i === place ? colors.ink : undefined });
      write(c, hexWord(word), 10 + (listWidth - 16) / 2, y + height / 2 - 1.5, { mono: true, size: 13, color: now ? "#ffffff" : colors.ink });
    });

    const x = listWidth + 4;
    const cell = Math.min(34, (view.width - x - 24) / 17);
    const at = { x: x + Math.max(0, (view.width - x - 24 - 17 * cell) / 2), cell };
    const top = 34;
    const gap = Math.min(76, (view.height - top - 1.2 * cell - 16) / 3);
    if (step === 0) {
      line(c, 0, top, colors.s1, { ...at, name: "Sum so far" });
      write(c, "The word with a frame is the checksum.", at.x + cell, top + gap, { align: "left", size: 13, weight: 400, color: colors["ink-2"] });
      return;
    }
    if (step > rows.length) {
      const sum = rows.at(-1)[2];
      line(c, sum, top, colors.s1, { ...at, name: "Sum of all words" });
      line(c, ~sum & 0xffff, top + gap, colors.s3, { ...at, name: received.checked ? "Turned around: zero means correct" : "Turned around: the checksum" });
      return;
    }
    const [word, plain, sum] = rows[step - 1];
    const carry = plain > 0xffff;
    line(c, before(step), top, colors.s1, { ...at, name: "Sum so far" });
    line(c, word, top + gap, colors.s2, { ...at, name: "+ next word" });
    line(c, plain & 0xffff, top + 2 * gap, colors.s3, { ...at, name: carry ? "= plain sum with 17 bits" : "= new sum", carry, faded: carry });
    if (!carry) return;
    line(c, sum, top + 3 * gap, colors.s3, { ...at, name: "+ the carry = new sum" });
    const [y0, y1] = [top + 2 * gap + 1.15 * cell, top + 3 * gap + 1.15 * cell + 7];
    const right = at.x + 17 * cell + 18;
    c.beginPath();
    c.moveTo(at.x + cell / 2 - 3, y0 + 2);
    c.lineTo(at.x + cell / 2 - 3, y1);
    c.lineTo(right, y1);
    c.lineTo(right, y1 - 0.6 * cell - 7);
    c.lineTo(right - 6, y1 - 0.6 * cell - 7);
    c.strokeStyle = colors.bad;
    c.lineWidth = 2;
    c.lineJoin = "round";
    c.stroke();
    segment(c, right - 6, y1 - 0.6 * cell - 7, right - 1, y1 - 0.6 * cell - 11, colors.bad, 2);
    segment(c, right - 6, y1 - 0.6 * cell - 7, right - 1, y1 - 0.6 * cell - 3, colors.bad, 2);
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
