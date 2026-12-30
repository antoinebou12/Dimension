// Point charges that you can drag, with their field lines, their potential and a small test charge.
// In 3D, the potential is the height of the ground.

import { colors, draggable, fade } from "../view.js";
import { Ground, MovingBlock } from "../ground.js";
import { caption, choice, controls, digits, legend, readouts } from "../ui.js";
import { Pixels } from "../pixels.js";
import { blueToRed, groups, headInTheMiddle, lines, strokePath, strokePieces, table } from "../fields.js";

/** Half of the part in centimeters that is visible on every screen. */
const HALF = [15, 9.5];
const RADIUS = 0.8;
const PLACES = {
  dipole: [[-6, 0, 2], [6, 0, -2]],
  equal: [[-6, 0, 2], [6, 0, 2]],
  four: [[-5, 5, 2], [5, 5, -2], [5, -5, 2], [-5, -5, -2]],
  plates: Array.from({ length: 7 }, (_, i) => [-9 + 3 * i, 4, 1]).concat(Array.from({ length: 7 }, (_, i) => [-9 + 3 * i, -4, -1])),
};
const VOLTS = [25, 50, 100, 200, 400, 800];
/** The test charge: 0.1 nanocoulombs on 10 milligrams. */
const TEST = { charge: 0.1, mass: 10 };

export function mount(root, { PointCharges, TestCharge }) {
  const scene = choice(root, "Charges", [["dipole", "Plus and minus"], ["equal", "Two alike"], ["four", "Four"], ["plates", "Two plates"]], "dipole", () => reset());
  const view = new Ground(root, "Charges in a plane, with field lines from plus to minus. The potential is a color, and in 3D also the height", { className: "tall", fit: HALF, tall: 0.85, yaw: 0.35, pitch: 0.75 });
  legend(root, [["low", "Positive, high potential"], ["high", "Negative, low potential"], ["s3", "Test charge"]]);
  const numbers = readouts(root, { volts: "Potential at the test charge", field: "Field there", push: "Force on it", speed: "Its speed", energy: "Its energy" });
  const say = caption(root);
  const bar = controls(root);
  const release = bar.button("Let the test charge go", () => (flight ? stop("You stopped the test charge. Drag it somewhere else.") : go()));
  const amount = bar.slider("Selected charge", { min: -5, max: 5, step: 0.5, value: 2, format: (q) => `${q > 0 ? "+" : q < 0 ? "−" : ""}${Math.abs(q)} nC` }, (q) => {
    charges[selected][2] = q;
    compute();
  });
  bar.button("Next charge", () => select((selected + 1) % charges.length));
  bar.button("Add a charge", () => {
    if (charges.length >= 16) return;
    // New charges go to free places, always in the same order.
    const spots = [[0, 7], [0, -7], [12, 6], [-12, -6], [-12, 6], [12, -6], [0, 0]];
    const free = spots.find(([x, y]) => charges.every((c) => Math.hypot(c[0] - x, c[1] - y) > 2));
    charges.push([...(free ?? [13, 0]), 2]);
    select(charges.length - 1);
    compute();
  });
  bar.button("Remove", () => {
    if (charges.length < 2) return;
    charges.splice(selected, 1);
    select(0);
    compute();
  });
  const show = {
    lines: bar.toggle("Field lines", true, () => (dirty = true)),
    colors: bar.toggle("Potential", true, () => (dirty = true)),
    equal: bar.toggle("Lines of equal potential", true, () => (dirty = true)),
    arrows: bar.toggle("Arrows", false, () => (dirty = true)),
  };

  const pixels = new Pixels(180, 90);
  /** The ground in 3D, with its corners. */
  const GRID = [161, 101];
  let block = null;
  let charges = [];
  let selected = 0;
  let test = [-1.5, 5];
  let trail = [];
  let flight = null;
  let field = null;
  let picture = {};
  /** Half of the picture, which fills the canvas at any size. */
  let half = HALF;
  let dirty = true;
  let size = "";

  function reset() {
    charges = PLACES[scene.value].map((c) => [...c]);
    test = scene.value === "plates" ? [-1.5, 2.6] : [-1.5, 5];
    stop("Drag the charges and the green test charge. Then let the test charge go.");
    select(0);
    compute();
  }

  function select(i) {
    selected = i;
    amount.value = charges[i][2];
    dirty = true;
  }

  function compute() {
    size = [view.width, view.height].join();
    half = [view.width / (2 * view.scale), view.height / (2 * view.scale)];
    field?.free();
    field = new PointCharges(new Float64Array(charges.flat()));
    const strongest = Math.max(...charges.map((c) => Math.abs(c[2])));
    picture = {
      lines: lines(field.fieldLines(charges.length > 8 ? 12 : Math.round(8 + 4 * strongest), RADIUS, 45)),
      equal: groups(field.equalPotential(...half, 120, 60, new Float64Array([0, ...VOLTS, ...VOLTS.map((v) => -v)])), 4),
      arrows: [],
    };
    for (let x = -31; x <= 31; x += 2) for (let y = -8; y <= 8; y += 2) if (Math.abs(x) < half[0]) picture.arrows.push([x, y, ...field.field(x, y)]);
    paint();
  }

  function paint() {
    if (!field) return;
    if (!block || [...view.land].join() !== block.area) {
      block = new MovingBlock(view.land, ...GRID);
      block.area = [...view.land].join();
      view.setShape(block.area, () => block);
    }
    // Volts with half of the full color. Charges with the same sign have a high potential everywhere.
    const middle = 100 + 100 * Math.abs(charges.reduce((sum, c) => sum + c[2], 0)) + 15 * charges.length;
    pixels.rgba(field.picture(...half, pixels.width, pixels.height, middle, blueToRed()));
    block.set(field.heights(block.right, block.top, ...GRID, middle));
    dirty = true;
  }

  function go() {
    flight = new TestCharge(...test, TEST.charge, TEST.mass);
    trail = [test];
    release.textContent = "Stop";
    say("The field pushes the test charge along the field lines at first. Then it is too fast to follow every bend. What it loses in potential energy, it gains in speed.");
  }

  function stop(why) {
    flight?.free();
    flight = null;
    release.textContent = "Let the test charge go";
    say(why);
    dirty = true;
  }

  function fly(dt) {
    flight.fly(field, Math.min(dt, 0.05), 40);
    const [x, y] = flight.state();
    test = [x, y];
    trail.push(test);
    if (trail.length > 900) trail.shift();
    dirty = true;
    const speed = Math.hypot(...flight.state().slice(2));
    showNumbers(speed);
    if (charges.some((c) => c[2] !== 0 && Math.hypot(c[0] - x, c[1] - y) < RADIUS)) stop("The test charge hit another charge. Drag it away and let it go again.");
    else if (Math.abs(x) > 1.2 * half[0] || Math.abs(y) > 1.2 * half[1]) {
      test = trail[0];
      stop("The test charge left the picture, so it is back at its last start.");
    }
  }

  /** Numbers for the test charge, which has a speed in centimeters per second. */
  function showNumbers(speed) {
    const volts = field.potential(...test);
    const strong = Math.hypot(...field.field(...test));
    const nano = TEST.charge * volts + 0.5 * TEST.mass * 1e-6 * (speed / 100) ** 2 * 1e9;
    numbers.set({
      volts: `${digits(volts)} V`.replace("-", "−"), field: `${digits(strong)} V/m`, push: `${digits(TEST.charge * strong)} nN`,
      speed: `${digits(speed, 2)} cm/s`, energy: `${digits(nano)} nJ`.replace("-", "−"),
    });
  }

  const inside = (p) => [0, 1].map((k) => {
    const end = (view.solid ? [block.right, block.top] : half)[k] - 1;
    return Math.max(-end, Math.min(end, p[k]));
  });
  draggable(view, () => [
    { at: [...test, 0], reach: 24, move: (p) => {
      if (flight) stop("Drag the test charge, and let it go again.");
      test = inside(p);
      trail = [];
      dirty = true;
    } },
    ...charges.map((c, i) => ({ at: [c[0], c[1], 0], reach: 26, move: (p) => {
      if (selected !== i) select(i);
      [c[0], c[1]] = inside(p);
      compute();
    } })),
  ]);

  /** A plus or a minus that stays upright in 3D. */
  function sign(place, size, plus) {
    const [x, y, depth] = view.project(place);
    view.dim(place, () => view.push(depth + 4, (c) => {
      c.beginPath();
      c.moveTo(x - size, y);
      c.lineTo(x + size, y);
      if (plus) {
        c.moveTo(x, y - size);
        c.lineTo(x, y + size);
      }
      c.strokeStyle = "#ffffff";
      c.lineWidth = 2.5;
      c.lineCap = "round";
      c.stroke();
    }));
  }

  function draw() {
    if (size !== [view.width, view.height].join()) compute();
    view.clear();
    if (view.solid) view.drawShape(show.colors.checked ? blueToRed() : table(colors.mid, colors.mid));
    else if (show.colors.checked) pixels.draw(view.context, 0, 0, view.width, view.height, { smooth: true });
    if (show.equal.checked) strokePieces(view, picture.equal, fade(colors.ink, 0.28), 1, { lift: -5 });
    if (show.lines.checked) {
      for (const line of picture.lines) {
        strokePath(view, line, fade(colors.ink, 0.75), 1.4, { lift: -4, cut: true });
        // Lines that start at a negative charge run against the field.
        const start = charges.find((c) => Math.hypot(c[0] - line[0][0], c[1] - line[0][1]) < 1.02 * RADIUS);
        const part = line.filter(([x, y]) => (view.solid ? block.covers(x, y) && !view.hides([x, y]) : Math.abs(x) < half[0] && Math.abs(y) < half[1]));
        headInTheMiddle(view, part, colors.ink, 9, { lift: -3, back: start?.[2] < 0 });
      }
    }
    if (show.arrows.checked) {
      for (const [x, y, ex, ey] of picture.arrows) {
        if (view.solid && !block.covers(x, y)) continue;
        const size = Math.hypot(ex, ey);
        // The length grows slowly with the strength, or the arrows near a charge would be huge.
        const long = 1.7 * (size / (size + 1500)) + 0.25;
        view.arrow([x - (0.5 * long * ex) / size, y - (0.5 * long * ey) / size, 0], [(long * ex) / size, (long * ey) / size, 0], colors.ink, 1.6, -2);
      }
    }
    charges.forEach(([x, y, q], i) => {
      const r = RADIUS * view.scale;
      const color = q > 0 ? colors.low : q < 0 ? colors.high : colors.shape;
      if (i === selected) view.dot([x, y, 0], r + 4, colors.ink, { lift: 2 });
      view.dot([x, y, 0], r, color, { lift: 3, ring: i !== selected });
      if (q) sign([x, y, 0], 0.4 * r, q > 0);
    });
    if (trail.length > 1) strokePath(view, trail, colors.s3, 2.5, { lift: 5 });
    view.dot([...test, 0], 7, colors.s3, { lift: 6 });
    view.flush();
    if (!flight) showNumbers(0);
  }

  reset();
  if (!matchMedia("(prefers-reduced-motion: reduce)").matches) go();
  return {
    redraw: paint,
    frame(dt) {
      if (flight) fly(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
