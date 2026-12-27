// Draws a ladder diagram with live power flow.

import { colors, fade } from "./view.js";
import { label } from "./plot.js";

const ROW = 50; // height of one line of contacts
const OUT = 104; // width of the output at the right
const RAIL = 12;

/** Reads the program of a `PlcMachine`, with lines like `Start | Motor & /Stop = Coil Motor`. */
export function readProgram(lines) {
  return lines.map((line) => {
    const [left, right] = line.split(" = ");
    const contact = (text) => ({ name: text.replace("/", ""), closed: text.startsWith("/") });
    const [kind, name, wanted, reset] = right.split(" ");
    return {
      blocks: left.split(" & ").map((block) => block.split(" | ").map(contact)),
      output: { kind, name, wanted: Number(wanted), reset },
    };
  });
}

const height = (rung) => ROW * Math.max(...rung.blocks.map((b) => b.length)) + (rung.output.reset ? 20 : 6);

/** The height of the whole diagram in pixels. */
export const ladderHeight = (program) => program.reduce((sum, rung) => sum + height(rung), 14);

/**
 * Draws all rungs. `on(name)` is the state of a bit, `powers` has the power at each output, and
 * `values` the milliseconds or the count of each rung.
 */
export function drawLadder(view, program, { on, powers, values }) {
  const c = view.context;
  const [left, right] = [RAIL, view.width - RAIL];
  const tone = (live) => (live ? colors.s3 : colors.muted);
  const line = (points, live, width = live ? 3.5 : 1.5) => {
    c.beginPath();
    points.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
    c.strokeStyle = tone(live);
    c.lineWidth = width;
    c.lineCap = "butt";
    c.stroke();
  };
  view.clear();
  line([[left, 4], [left, view.height - 4]], true, 5);
  line([[right, 4], [right, view.height - 4]], false, 5);

  let top = 10;
  program.forEach((rung, r) => {
    const y = top + 32;
    const wide = Math.min(130, (right - left - OUT) / rung.blocks.length);
    let x = left;
    let power = true;
    for (const block of rung.blocks) {
      const middle = x + wide / 2;
      const passes = block.map(({ name, closed }) => on(name) !== closed);
      const through = power && passes.some(Boolean);
      block.forEach(({ name, closed }, k) => {
        const row = y + ROW * k;
        // Parallel contacts leave the rung at the left and come back at the right.
        const [a, b] = block.length > 1 ? [x + 8, x + wide - 8] : [x, x + wide];
        line([[a, row], [middle - 7, row]], power);
        line([[middle + 7, row], [b, row]], (power && passes[k]));
        if (k > 0) {
          line([[a, row], [a, row - ROW]], power);
          line([[b, row], [b, row - ROW]], through && passes.slice(k).some(Boolean));
        }
        if (passes[k]) {
          c.fillStyle = fade(colors.s3, 0.3);
          c.fillRect(middle - 7, row - 10, 14, 20);
        }
        line([[middle - 7, row - 10], [middle - 7, row + 10]], passes[k], 2.5);
        line([[middle + 7, row - 10], [middle + 7, row + 10]], passes[k], 2.5);
        if (closed) line([[middle - 10, row + 10], [middle + 10, row - 10]], passes[k], 2);
        label(c, middle, row - 15, name, { align: "center", size: 12 });
      });
      if (block.length > 1) {
        line([[x, y], [x + 8, y]], power);
        line([[x + wide - 8, y], [x + wide, y]], through);
      }
      power = through;
      x += wide;
    }
    drawOutput(rung.output, right - OUT / 2, y, powers[r], values[r]);
    top += height(rung);

    function drawOutput({ kind, name, wanted, reset }, middle, row, live, value) {
      const box = kind === "Delay" || kind === "Count";
      const half = box ? 40 : 13;
      line([[x, row], [middle - half, row]], live);
      line([[middle + half, row], [right, row]], live);
      label(c, middle, row - (box ? 19 : 17), name, { align: "center", size: 12 });
      c.strokeStyle = tone(on(name));
      c.lineWidth = 2.5;
      c.beginPath();
      if (box) {
        c.fillStyle = fade(colors.s3, 0.3);
        c.fillRect(middle - half, row - 13, 2 * half * Math.min(1, value / wanted), 26);
        c.rect(middle - half, row - 13, 2 * half, 26);
        c.stroke();
        const text = kind === "Delay" ? `${(value / 1000).toFixed(1)} / ${wanted / 1000} s` : `${value} / ${wanted}`;
        label(c, middle, row + 4, text, { align: "center", size: 12 });
        if (reset) label(c, middle, row + 27, `reset: ${reset}`, { align: "center", light: true, color: on(reset) ? colors.s3 : colors.muted });
      } else {
        c.arc(middle, row, half, 0, 7);
        if (on(name)) {
          c.fillStyle = fade(colors.s3, 0.35);
          c.fill();
        }
        c.stroke();
        const letter = { Set: "S", Reset: "R", Rise: "P" }[kind];
        if (letter) label(c, middle, row + 5, letter, { align: "center" });
      }
    }
  });
}

/**
 * Makes a button behave like a real one: its wire changes while somebody holds it, but at least
 * until the next scan. While the controller waits, one click holds it and another one lets it go.
 */
export function holdable(button, { wire, rest = false, waits }) {
  let down = false;
  let seen = true;
  let release = false;
  const set = (on) => {
    down = on;
    seen = !on;
    release = false;
    button.setAttribute("aria-pressed", on);
    button.classList.toggle("held", on);
    wire(on ? !rest : rest);
  };
  const start = () => set(waits() ? !down : true);
  const stop = () => {
    if (waits() || !down) return;
    if (seen) set(false);
    else release = true;
  };
  button.addEventListener("pointerdown", start);
  for (const name of ["pointerup", "pointerleave", "pointercancel", "blur"]) button.addEventListener(name, stop);
  button.addEventListener("keydown", (e) => (e.key === " " || e.key === "Enter") && !e.repeat && start());
  button.addEventListener("keyup", (e) => (e.key === " " || e.key === "Enter") && stop());
  set(false);
  return {
    /** Call after each scan. */
    scanned() {
      seen = true;
      if (release) set(false);
    },
    press: () => (set(true), (release = true)),
  };
}
