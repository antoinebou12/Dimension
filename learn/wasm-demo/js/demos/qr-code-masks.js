// The same text with all eight masks. The one with the fewest penalty points wins.

import { View, colors, fade } from "../view.js";
import { caption, controls, digits, h, readouts, stage } from "../ui.js";

const RULES = ["long", "blocks", "marks", "balance"];
const [DARK, LIGHT] = ["#15171c", "#ffffff"];

export function mount(root, { QrLab, qrMask }) {
  const canvas = stage(root, "Eight QR codes with the same text and different masks. Click on one, or pick one with the keys 1 to 8.", "tall");
  canvas.tabIndex = 0;
  canvas.style.cursor = "pointer";
  // Two columns with four rows need more height.
  if (root.clientWidth < 520) canvas.style.height = "40rem";
  const numbers = readouts(root, { long: "Long lines of one color", blocks: "Blocks of one color", marks: "Looks like a corner mark", balance: "Too dark or too light", sum: "All penalty points" });
  const say = caption(root);
  const bar = controls(root);
  const text = bar.select("Text", [["Seven swans swim", "Seven swans swim"], ["1111111111111111", "1111111111111111"], ["!", "!"]], "Seven swans swim", () => write());
  const only = bar.toggle("Show only the masks", false, () => (dirty = true));
  const view = new View(canvas, { flat: true });
  let labs = [];
  let best = 0;
  let chosen = 0;
  let dirty = true;

  function write() {
    labs.forEach((lab) => lab.free());
    labs = Array.from({ length: 8 }, (_, mask) => new QrLab(text.value, false, mask));
    const free = new QrLab(text.value, false, -1);
    best = chosen = free.mask;
    free.free();
    dirty = true;
  }

  function layout() {
    const columns = view.width > 520 ? 4 : 2;
    const rows = Math.ceil(8 / columns);
    const [w, high] = [view.width / columns, view.height / rows];
    const side = Math.max(1, Math.floor(Math.min(w - 20, high - 44) / (labs[0].size + 4)));
    return { columns, w, high, side };
  }

  canvas.addEventListener("click", (e) => {
    const box = canvas.getBoundingClientRect();
    const { columns, w, high } = layout();
    const i = Math.floor((e.clientY - box.top) / high) * columns + Math.floor((e.clientX - box.left) / w);
    if (i >= 0 && i < 8) chosen = i;
    dirty = true;
  });
  canvas.addEventListener("keydown", (e) => {
    const number = Number(e.key);
    if (!(number >= 1 && number <= 8)) return;
    chosen = number - 1;
    dirty = true;
  });

  function draw() {
    const c = view.context;
    const { columns, w, high, side } = layout();
    const { size } = labs[0];
    const penalties = labs[0].penalties();
    view.clear();
    labs.forEach((lab, k) => {
      const full = side * (size + 4);
      const x = Math.round((k % columns) * w + (w - full) / 2);
      const y = Math.round(Math.floor(k / columns) * high + 8);
      const squares = only.checked ? qrMask(k, size) : lab.clean();
      c.fillStyle = LIGHT;
      c.fillRect(x, y, full, full);
      c.fillStyle = DARK;
      squares.forEach((dark, i) => {
        if (dark) c.fillRect(x + side * (2 + (i % size)), y + side * (2 + Math.floor(i / size)), side, side);
      });
      if (k === chosen || k === best) {
        c.strokeStyle = k === best ? colors.good : colors.ink;
        c.lineWidth = k === chosen ? 4 : 2;
        c.strokeRect(x - 2, y - 2, full + 4, full + 4);
      }
      c.font = "600 13px system-ui, sans-serif";
      c.textAlign = "center";
      c.fillStyle = k === best ? colors.good : k === chosen ? colors.ink : fade(colors.ink, 0.7);
      c.fillText(`${k + 1}: ${penalties[k]} points`, x + full / 2, y + full + 19);
    });
    const rules = labs[chosen].rules();
    numbers.set({ ...Object.fromEntries(RULES.map((name, i) => [name, rules[i]])), sum: penalties[chosen] });
    const second = Math.min(...Array.from(penalties).filter((_, i) => i !== best));
    say(chosen === best
      ? `Mask ${best + 1} has the fewest points, so the program takes this one. The next best one has ${second}.`
      : `Mask ${chosen + 1} has ${digits(penalties[chosen] / penalties[best], 2)} times as many points as the best one, number ${best + 1}. A reader could still read it.`);
  }

  write();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
