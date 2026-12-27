// How the bits of a hash change if one bit of the input changes.

import { colors, mix } from "../view.js";
import { caption, controls, h, readouts } from "../ui.js";
import { Pixels, divergingTable } from "../pixels.js";
import { letters, pointer, sheet } from "../flat.js";

const HASHES = [["multiply", "Only multiply"], ["fnv", "FNV-1a"], ["mix", "SplitMix64"]];
const NUMBER = 1000;
const TOP = 22;

export function mount(root, { hashAvalanche, hashBits }) {
  const grid = h("div", { class: "triple" });
  root.append(grid);
  const lanes = HASHES.map(([id, name]) => {
    const cell = h("div", {}, h("h3", {}, name));
    grid.append(cell);
    const view = sheet(cell, `How often each output bit changes with each input bit: ${name}`, "low");
    return { id, view, chances: hashAvalanche(id, 400), pixels: new Pixels(64, 64), numbers: readouts(cell, { [id]: "Bits that change here" }) };
  });
  const say = caption(root);
  const flip = controls(root).slider("Change bit", { min: 0, max: 31, value: 20 }, () => update());
  let dirty = true;

  function update() {
    const other = (NUMBER ^ (1 << flip.value)) >>> 0;
    for (const lane of lanes) {
      const [a, b] = [hashBits(lane.id, NUMBER), hashBits(lane.id, other)];
      lane.changed = [...a].map((bit, i) => bit !== b[i]);
      lane.numbers.set({ [lane.id]: `${lane.changed.filter(Boolean).length} of 64` });
    }
    say(`The number ${NUMBER} becomes ${other} if bit ${flip.value} changes. The last row of each picture shows which bits of its hash change with it.`);
    dirty = true;
  }

  function draw({ view, chances, pixels, changed }, color) {
    const c = view.context;
    const side = Math.min(view.width - 12, view.height - TOP - 24);
    const left = (view.width - side) / 2;
    const one = side / 64;
    view.clear();
    pixels.paint((i) => color(2 * chances[i] - 1)).draw(c, left, TOP, side, side);
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.5;
    c.strokeRect(left - 1, TOP + flip.value * one - 1, side + 2, one + 2);
    letters(c, "output bit 0 … 63 →", view.width / 2, 11, { size: 11, weight: 400, color: colors.muted });
    changed.forEach((on, i) => {
      c.fillStyle = on ? colors.ink : mix(colors.stage, colors.shape, 0.35);
      c.fillRect(left + i * one, TOP + side + 7, Math.max(1, one - 0.6), 11);
    });
  }

  for (const { view } of lanes) {
    const pick = (event) => {
      if (event.type === "pointermove" && !event.buttons) return;
      const side = Math.min(view.width - 12, view.height - TOP - 24);
      flip.value = Math.max(0, Math.min(31, Math.floor(((pointer(view, event)[1] - TOP) / side) * 64)));
      update();
    };
    view.canvas.addEventListener("pointerdown", pick);
    view.canvas.addEventListener("pointermove", pick);
  }

  update();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (!dirty && !lanes.some(({ view }) => view.dirty)) return;
      const color = divergingTable();
      for (const lane of lanes) {
        draw(lane, color);
        lane.view.dirty = false;
      }
      dirty = false;
    },
  };
}
