// A cut through coils and wires, with the strength of their magnetic field and compass needles.

import { View, colors, draggable, fade, mix } from "../view.js";
import { caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { Pixels } from "../pixels.js";
import { groups, headInTheMiddle, strength, strokePath } from "../fields.js";

/** Half of the picture in centimeters. */
const HALF = [24, 12.8];
const PIXELS = [150, 80];
/** Coils with a radius in centimeters, and real turns that all lie at the same place. */
const RADIUS = 10;
const LAYERS = 100;
const COIL = { radius: 5, length: 20 };
/** Distance of the two long wires from the middle. */
const WIRE = 6;
const NOTES = {
  pair: "Two coils with the same current. If their distance is equal to their radius of 10 cm, the field between them is very even. Look at the flat top of the curve.",
  against: "The currents run in opposite directions, so the coils work against each other. In the middle, there is no field if both are equally strong.",
  loop: "One flat coil with 100 turns. The field goes through it, spreads out, and comes back on the outside.",
  coil: "Turns side by side. Inside, the field is strong and even. Outside, it is weak. More turns make both stronger.",
  wires: "Two long wires at right angles to the page, 12 cm apart. The field goes around each of them. With opposite currents, both fields add up in the middle.",
};

/** Milliteslas or microteslas. */
const tesla = (mt) => (Math.abs(mt) < 1e-6 ? "0 mT" : Math.abs(mt) < 0.1 ? `${digits(1000 * mt)} µT` : `${digits(mt)} mT`);

export function mount(root, { Wires, loopAxisField, coilCenterField, longWireField }) {
  const scene = choice(root, "Wires", [["pair", "Helmholtz pair"], ["loop", "One loop"], ["coil", "Coil"], ["wires", "Two wires"]], "pair", () => arrange());
  const canvas = stage(root, "A cut through wires. The color shows the strength of the magnetic field, and the needles show its direction", "wide");
  legend(root, [["seq-0", "Weak field"], ["seq-1", "Strong field"], ["s1", "Current towards you"], ["s2", "Current away from you"], ["s3", "Place to measure"]]);
  const numbers = readouts(root, { here: "Field at the green dot", middle: "In the middle, from the pieces", formula: "In the middle, from the formula" });
  const say = caption(root);
  const bar = controls(root);
  const amperes = (i) => `${i} A`.replace("-", "−");
  const first = bar.slider("Current", { min: -5, max: 5, step: 0.5, value: 3, format: amperes }, () => compute());
  const second = bar.slider("Second current", { min: -5, max: 5, step: 0.5, value: 3, format: amperes }, () => compute());
  const apart = bar.slider("Distance of the coils", { min: 4, max: 30, value: 10, format: (d) => `${d} cm` }, () => compute());
  const turns = bar.slider("Turns", { min: 5, max: 40, value: 20 }, () => compute());
  const needles = bar.toggle("Needles", true, () => (dirty = true));
  const lines = bar.toggle("Field lines", false, () => compute());
  const chart = lineChart(root, { title: "Strength along the dashed line", x: "Centimeters from the middle", y: "Millitesla", height: 210, format: (v) => digits(v) });

  const view = new View(canvas, { flat: true, fit: HALF });
  const pixels = new Pixels(...PIXELS);
  const bytes = new Uint8Array(4 * PIXELS[0] * PIXELS[1]);
  let wires = new Wires(...HALF, ...PIXELS);
  let probe = [6, 4];
  let picture = { needles: [], lines: [], cuts: [], strongest: 1 };
  /** The next row to compute, and field lines that are still missing. */
  let row = 0;
  let starts = [];
  let dirty = true;

  function arrange() {
    for (const [control, scenes] of [[second, ["pair", "wires"]], [apart, ["pair"]], [turns, ["coil"]]])
      control.input.parentElement.hidden = !scenes.includes(scene.value);
    first.value = 3;
    second.value = scene.value === "wires" ? -3 : 3;
    compute();
  }

  /** Height of the dashed line. It must not go through a wire, because the strength has no limit there. */
  const level = () => (scene.value === "wires" ? 2.5 : 0);

  function compute() {
    wires.free();
    wires = new Wires(...HALF, ...PIXELS);
    const cuts = [];
    const ring = (x, radius, current) => cuts.push([x, radius, -current], [x, -radius, current]);
    let formula = 0;
    let strongest = 0;
    let inner = [];
    if (scene.value === "pair") {
      [[-1, first.value], [1, second.value]].forEach(([side, current]) => {
        const x = (side * apart.value) / 2;
        wires.addCoil(x, RADIUS, 0, 1, LAYERS, current);
        ring(x, RADIUS, current);
        formula += loopAxisField(RADIUS, LAYERS * current, x);
      });
      strongest = 7.5;
      inner = [-8, -5, -2, 2, 5, 8].map((y) => [0, y]);
    } else if (scene.value === "loop") {
      wires.addCoil(0, RADIUS, 0, 1, LAYERS, first.value);
      ring(0, RADIUS, first.value);
      formula = loopAxisField(RADIUS, LAYERS * first.value, 0);
      strongest = 5;
      inner = [-8.5, -6, -3, 3, 6, 8.5].map((y) => [0, y]);
    } else if (scene.value === "coil") {
      const n = turns.value;
      wires.addCoil(0, COIL.radius, COIL.length, n, 1, first.value);
      const step = COIL.length / n;
      for (let i = 0; i < n; i++) {
        // The wire winds forward, so it crosses the page at another place below than above.
        const x = -COIL.length / 2 + (i + 0.5) * step;
        cuts.push([x + step / 2, COIL.radius, -first.value], [x, -COIL.radius, first.value]);
      }
      formula = coilCenterField(COIL.radius, COIL.length, n, first.value);
      strongest = 1;
      inner = [-4, -2.4, -0.8, 0.8, 2.4, 4].map((y) => [0, y]);
    } else {
      [[-WIRE, 10 * first.value], [WIRE, 10 * second.value]].forEach(([x, current]) => {
        wires.addLongWire(x, 0, current);
        cuts.push([x, 0, current]);
        formula += Math.sign(-x) * longWireField(WIRE, current);
      });
      formula = Math.abs(formula);
      strongest = 0.5;
      inner = [-15, -10.5, -8, -4, -1.8, 1.8, 4, 8, 10.5, 15].map((x) => [x, 0]);
    }
    say(scene.value === "pair" && first.value * second.value < 0 ? NOTES.against : NOTES[scene.value]);
    const [mx, my] = wires.field(0, 0);
    const size = scene.value === "wires" ? Math.hypot(mx, my) : mx;
    numbers.set({ middle: tesla(size).replace("-", "−"), formula: tesla(formula).replace("-", "−") });

    const arrows = [];
    for (let x = -23; x <= 23; x += 2) for (let y = -12; y <= 12; y += 2) arrows.push([x, y, ...wires.field(x, y)]);
    picture = { needles: arrows, lines: [], cuts, strongest };
    row = 0;
    starts = lines.checked ? inner : [];
    const points = Array.from({ length: 121 }, (_, i) => {
      const x = -24 + 0.4 * i;
      return [Number(x.toFixed(1)), Math.hypot(...wires.field(x, level()))];
    });
    chart.update({ series: [{ name: "Strength", color: "s1", points }] });
    measure();
  }

  function measure() {
    numbers.set({ here: tesla(Math.hypot(...wires.field(...probe))) });
    dirty = true;
  }

  /** Computes rows of the picture and field lines until the time of this frame is used up. */
  function work() {
    const end = performance.now() + 8;
    const table = strength();
    while (row < PIXELS[1] && performance.now() < end) {
      bytes.set(wires.pictureRows(row, row + 2, picture.strongest, table), 4 * PIXELS[0] * row);
      row += 2;
    }
    if (row >= PIXELS[1]) {
      pixels.rgba(bytes);
      while (starts.length && performance.now() < end) picture.lines.push(groups(wires.line(...starts.shift(), 60), 2));
    }
    dirty = true;
  }

  draggable(view, () => [{
    at: [...probe, 0], reach: 60, move: ([x, y]) => {
      probe = [Math.max(-23, Math.min(23, x)), Math.max(-12, Math.min(12, y))];
      measure();
    },
  }]);

  function draw() {
    view.clear();
    pixels.draw(view.context, 0, 0, view.width, view.height, { smooth: true });
    for (const line of picture.lines) {
      strokePath(view, line, fade(colors.ink, 0.8), 1.5, { lift: -4 });
      headInTheMiddle(view, line, colors.ink, 9, { lift: -3 });
    }
    if (needles.checked) {
      for (const [x, y, bx, by] of picture.needles) {
        const size = Math.hypot(bx, by);
        if (size < 1e-9) continue;
        const [dx, dy] = [(0.72 * bx) / size, (0.72 * by) / size];
        const [nx, ny] = [-0.22 * dy, 0.22 * dx];
        // One half of a needle is colored, like on a compass. It points with the field.
        view.polygon([[x + dx, y + dy, 0], [x + nx, y + ny, 0], [x - nx, y - ny, 0]], { fill: colors.low, lift: -2 });
        view.polygon([[x - dx, y - dy, 0], [x + nx, y + ny, 0], [x - nx, y - ny, 0]], { fill: mix(colors.shape, colors.stage, 0.35), lift: -2 });
      }
    }
    const r = scene.value === "coil" ? Math.min(0.55, 5.2 / turns.value) : 0.8;
    for (const [x, y, current] of picture.cuts) {
      const color = current > 0 ? colors.s1 : current < 0 ? colors.s2 : colors.shape;
      view.dot([x, y, 0], r * view.scale, color, { lift: 1, ring: r > 0.5 });
      // A dot is the tip of an arrow that flies to you, and a cross is its tail.
      if (r * view.scale < 5 || !current) continue;
      if (current > 0) view.dot([x, y, 0], 0.28 * r * view.scale, "#ffffff", { lift: 2, ring: false });
      else for (const s of [1, -1]) view.line([x - 0.45 * r, y - 0.45 * r * s, 0], [x + 0.45 * r, y + 0.45 * r * s, 0], "#ffffff", 2, { lift: 2 });
    }
    view.line([-HALF[0], level(), 0], [HALF[0], level(), 0], colors.ink, 1.5, { dash: [5, 5], lift: 0 });
    view.dot([...probe, 0], 7, colors.s3, { lift: 6 });
    view.flush();
  }

  arrange();
  return {
    redraw() {
      row = 0;
      dirty = true;
    },
    frame() {
      if (row < PIXELS[1] || starts.length) work();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
