// The reader paints a small picture, and the method makes a large one like it.

import { View, colors } from "../view.js";
import { Pixels } from "../pixels.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

const SIDE = 12;
const [WIDTH, HEIGHT] = [48, 36];
const COLORS = [["Paper", "#f5f0dc"], ["Dark", "#5a505a"], ["Red", "#dc3c3c"], ["Yellow", "#f5c42c"], ["Green", "#3ca046"], ["Blue", "#2864c8"]];
const LETTERS = ".krygb";
const EXAMPLES = {
  Flowers: "............ ............ ....r....... ...ryr...b.. ....r...byb. ....g....b.. ....g....g.. ..g.g....g.. ...gg.g..g.. ....g.g.gg.. ....gg...g.. kkkkkkkkkkkk",
  Maze: "............ .bbbb.bbbbb. .b..b.b...b. .b..bbb.b.b. .b......b.b. .bbbbb..b.b. .....b..b... .bbb.bbbbbb. .b.b......b. .b.b.bbbb.b. .bbb.b..bbb. ............",
  City: "............ ..kkk....... ..kyk..kkk.. ..kkk..kyk.. ..kyk..kkk.. ..kkk..kyk.. ..kyk..kkk.. ..kkk..kyk.. ..kyk..kkk.. ..kkk..kyk.. gggggggggggg gggggggggggg",
  Rooms: "kkkkkkkkkkkk k....k.....k k....k.....k k..........k k....k.....k kkk.kkkk.kkk k......k...k k......k...k k..........k k......k...k k......k...k kkkkkkkkkkkk",
};
const PALETTE = new Uint8Array(COLORS.flatMap(([, hex]) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16))));
/** After so many dead ends, the page says that this drawing is hard. */
const PATIENCE = 20000;
const BUDGET = 6;

export function mount(root, { TileDrawing }) {
  const split = h("div", { class: "main-side draw-and-grow" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "Your drawing of 12 by 12 pixels. Drag to paint, or use the arrow keys and the space bar", "square paint");
  canvas.tabIndex = 0;
  const swatches = h("div", { class: "swatches", role: "group", "aria-label": "Color" });
  left.append(swatches);
  const examples = h("p", { class: "examples" }, "Examples:");
  for (const name of Object.keys(EXAMPLES)) examples.append(h("button", { type: "button", onclick: () => load(name) }, name));
  examples.append(h("button", { type: "button", onclick: () => load(null) }, "Empty"));
  left.append(examples);
  const large = stage(right, "A large picture that only has squares from your drawing", "grown");
  const say = caption(right);
  const bar = controls(right);
  const square = bar.select("Squares to learn", [["2", "2 × 2 pixels"], ["3", "3 × 3 pixels"]], "3", () => grow());
  const turned = bar.toggle("Also turned and mirrored", false, () => grow());
  bar.button("Another one", () => {
    seed += 1;
    grow();
  });
  const numbers = readouts(right, { squares: "Different squares", choices: "Choices", ends: "Dead ends" });

  const view = new View(canvas, { flat: true });
  const field = new View(large, { flat: true });
  const [small, picture] = [new Pixels(SIDE, SIDE), new Pixels(WIDTH, HEIGHT)];
  const pixels = new Uint8Array(SIDE * SIDE);
  let color = 1;
  let seed = 1;
  let drawing = null;
  let running = false;
  const cursor = { x: 5, y: 5, shown: false };
  let pressed = false;

  const buttons = COLORS.map(([name, hex], i) => h("button", { type: "button", style: `background: ${hex}`, title: name, "aria-label": name, onclick: () => pick(i) }));
  swatches.append(...buttons);
  function pick(i) {
    color = i;
    buttons.forEach((button, k) => button.setAttribute("aria-pressed", k === i));
  }

  function load(name) {
    if (name) pixels.set([...EXAMPLES[name].replaceAll(" ", "")].map((letter) => LETTERS.indexOf(letter)));
    else pixels.fill(0);
    grow();
  }

  /** Starts a new large picture. */
  function grow() {
    drawing?.free();
    drawing = new TileDrawing(pixels, SIDE, Number(square.value), turned.checked, WIDTH, HEIGHT, seed);
    running = true;
    view.dirty = field.dirty = true;
  }

  const paint = (x, y) => {
    if (x < 0 || y < 0 || x >= SIDE || y >= SIDE || pixels[y * SIDE + x] === color) return;
    pixels[y * SIDE + x] = color;
    grow();
  };
  const under = (e) => {
    const box = canvas.getBoundingClientRect();
    return [Math.floor(((e.clientX - box.left) / box.width) * SIDE), Math.floor(((e.clientY - box.top) / box.height) * SIDE)];
  };
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    pressed = true;
    cursor.shown = false;
    paint(...under(e));
  });
  canvas.addEventListener("pointermove", (e) => pressed && paint(...under(e)));
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (pressed = false));
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1], " ": [0, 0], Enter: [0, 0] }[e.key];
    if (!step) return;
    e.preventDefault();
    cursor.x = Math.max(0, Math.min(SIDE - 1, cursor.x + step[0]));
    cursor.y = Math.max(0, Math.min(SIDE - 1, cursor.y + step[1]));
    cursor.shown = true;
    if (!step[0] && !step[1]) paint(cursor.x, cursor.y);
    view.dirty = true;
  });
  canvas.addEventListener("blur", () => {
    cursor.shown = false;
    view.dirty = true;
  });

  function drawSmall() {
    view.clear();
    const c = view.context;
    const cell = view.width / SIDE;
    small.paint((i) => PALETTE.subarray(3 * pixels[i], 3 * pixels[i] + 3)).draw(c, 0, 0, view.width, view.height);
    c.strokeStyle = "rgba(0, 0, 0, 0.12)";
    c.lineWidth = 1;
    c.beginPath();
    for (let i = 1; i < SIDE; i++) {
      c.moveTo(i * cell, 0);
      c.lineTo(i * cell, view.height);
      c.moveTo(0, i * cell);
      c.lineTo(view.width, i * cell);
    }
    c.stroke();
    if (cursor.shown) {
      c.strokeStyle = colors.s2;
      c.lineWidth = 3;
      c.strokeRect(cursor.x * cell, cursor.y * cell, cell, cell);
    }
  }

  function drawLarge() {
    field.clear();
    picture.rgba(drawing.picture(PALETTE)).fit(field);
    const [choices, ends] = drawing.counts();
    numbers.set({ squares: drawing.squares, choices: choices.toLocaleString("en"), ends: ends.toLocaleString("en") });
    if (running) say("Where several colors are still possible, you see their mean.");
    else if (ends >= PATIENCE) say(`Still not finished after ${ends.toLocaleString("en")} dead ends, so the page gives up. Drawings with a few clear shapes work best.`);
    else if (drawing.squares === 1) say("There is only one color, so there is only one square. Paint something.");
    else say(`Done. Each square of ${square.value} × ${square.value} pixels in this picture is also in your drawing${turned.checked ? ", perhaps turned or mirrored" : ""}.`);
  }

  pick(1);
  load("Flowers");
  return {
    redraw: () => (view.dirty = field.dirty = true),
    frame() {
      if (running) {
        const end = performance.now() + BUDGET;
        let full = false;
        // A few choices per frame, so that one can watch, and all the time for dead ends.
        for (let i = 0; i < 12 && !full && performance.now() < end; i++) full = drawing.run(1);
        while (!full && drawing.counts()[1] > 30 && performance.now() < end) full = drawing.run(20);
        running = !full && drawing.counts()[1] < PATIENCE;
        field.dirty = true;
      }
      if (view.dirty) drawSmall();
      if (field.dirty) drawLarge();
      view.dirty = field.dirty = false;
    },
  };
}
