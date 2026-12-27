// The same two stripes under two laws. Archard's law counts load times way, the energy law counts the
// work of friction.

import { sheet } from "../flat.js";
import { mulAdd, normalize } from "../math.js";
import { Plot } from "../plot.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, mix } from "../view.js";

const CELL = 0.5;
const BLOCK = [12, 8];
const STRIPE = [60, 8];
/** Depths are drawn this much larger than widths. */
const DEEPER = 14;
/** Speed of the blocks in the picture, in cells per second. */
const SPEED = 70;
/** The stripes are used up when the deepest one has lost this much, in millimeters. */
const LAST = -0.24;
const FLOOR = -4.4;
const TALL = 2.6;
/** Distance of the middle of a stripe from the middle of the plate, in millimeters. */
const ASIDE = 3;
/** Millimeters on the picture for one newton. */
const NEWTON = 0.35;
const LOAD = 20;

export function mount(root, { WearLaws }) {
  const sides = [["Archard", "load × way"], ["Energy", "work of friction"]].map(([name, counts]) => {
    const canvas = stage(h("div"), `Two worn stripes in 3D, calculated by the law that counts ${counts}`, "small");
    return { name, counts, canvas };
  });
  root.append(h("div", { class: "pair" }, ...sides.map(({ canvas }) => canvas.parentElement)));
  const views = sides.map(({ canvas }) => new View(canvas, { target: [0, -1.3, 0], fit: [18.5, 7.4], yaw: 0.35, pitch: 0.5 }));
  legend(root, [["s1", "Smooth stripe"], ["s2", "Grippy stripe"], ["ink", "Friction on the block"]]);
  const say = caption(root);

  const row = controls(root);
  const smooth = row.slider("Friction of the smooth stripe", { min: 0.05, max: 1, step: 0.05, value: 0.2, format: (v) => v.toFixed(2) }, () => start());
  const grippy = row.slider("Friction of the grippy stripe", { min: 0.05, max: 1, step: 0.05, value: 0.6, format: (v) => v.toFixed(2) }, () => start());
  row.button("New stripes", () => start());
  let running = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  const pause = row.button(running ? "Pause" : "Resume", () => {
    running = !running;
    pause.textContent = running ? "Pause" : "Resume";
  });
  const out = readouts(root, {
    way: "Way",
    smoothWork: "Work, smooth",
    grippyWork: "Work, grippy",
    archard: "Archard, both",
    smoothLost: "Energy law, smooth",
    grippyLost: "Energy law, grippy",
  });
  const chart = sheet(root, "Lost volume over friction, by both laws, with the four stripes as dots", "low");
  chart.canvas.style.marginTop = "0.75rem";

  let laws = null;
  let place = 0;
  let way = 1;
  let dirty = true;

  function start() {
    laws?.free();
    laws = new WearLaws(smooth.value, grippy.value, BLOCK, STRIPE, CELL);
    [place, way] = [0, 1];
    dirty = true;
  }

  const usedUp = () => Math.min(...laws.heights()) < LAST;

  function step(seconds) {
    if (usedUp()) return;
    const last = laws.farthest();
    let left = SPEED * seconds;
    while (left > 0) {
      const target = way > 0 ? last : 0;
      const go = Math.min(left, Math.abs(target - place));
      place += way * go;
      left -= go;
      laws.slideTo(Math.round(place));
      if (place === target) way = -way;
    }
    dirty = true;
  }

  function drawStripe(view, k, stripe) {
    const [nx, nz] = STRIPE;
    const worn = laws.worn(stripe);
    const middle = k ? ASIDE : -ASIDE;
    const [z0, z1] = [middle - (nz * CELL) / 2, middle + (nz * CELL) / 2];
    const color = mix(k ? colors.s2 : colors.s1, colors.stage, 0.35);
    const x = (i) => (i - nx / 2) * CELL;
    const row = (nz / 2) * nx;
    const height = (i) => -DEEPER * worn[row + Math.min(nx - 1, Math.max(0, i))];
    const corner = (i) => (height(i - 1) + height(i)) / 2;
    for (let i = 0; i < nx; i++) {
      const [a, b] = [corner(i), corner(i + 1)];
      const fill = view.shade(color, normalize([a - b, CELL, 0]));
      view.polygon([[x(i), a, z0], [x(i + 1), b, z0], [x(i + 1), b, z1], [x(i), a, z1]], { fill, stroke: fill, width: 1, lift: -50 });
    }
    const edge = Array.from({ length: nx + 1 }, (_, i) => [x(nx - i), corner(nx - i), z1]);
    view.polygon([[x(0), FLOOR, z1], [x(nx), FLOOR, z1], ...edge], { fill: view.shade(color, [0, 0, 1]), cull: true, lift: -40 });
    // The old height, to compare with.
    view.path([[x(0), 0, z1], [x(nx), 0, z1]], colors.ink, 1, { dash: [3, 4], lift: 40 });
    for (const [end, normal] of [[nx, [1, 0, 0]], [0, [-1, 0, 0]]]) {
      const [p, q] = normal[0] > 0 ? [z1, z0] : [z0, z1];
      view.polygon([[x(end), FLOOR, p], [x(end), FLOOR, q], [x(end), corner(end), q], [x(end), corner(end), p]], { fill: view.shade(color, normal), cull: true, lift: -45 });
    }

    // The block, and the friction that holds it back.
    const low = DEEPER * laws.heights()[stripe];
    const half = [(BLOCK[0] * CELL) / 2, TALL / 2, (BLOCK[1] * CELL) / 2];
    const at = [x(laws.place()) + half[0], low + half[1], middle];
    view.box(at, half, [1, 0, 0, 0], mix(colors.shape, colors.stage, 0.1), { alpha: 0.8 });
    const friction = [smooth, grippy][k].value * LOAD * NEWTON;
    view.arrow(mulAdd(at, [-way, 0, 0], half[0]), [-way * friction, 0, 0], colors.ink, 3, 100);
  }

  function drawChart() {
    chart.clear();
    const both = laws.laws(laws.reference);
    const most = Math.max(laws.laws(1)[1], 1e-3);
    const plot = new Plot(chart, { x: [0, 1.05], y: [0, 1.1 * most], box: [48, 26, -14, -38] });
    plot.axes({ x: "Friction", y: "Lost volume in mm³" });
    plot.line([[laws.reference, 0], [laws.reference, 1.1 * most]], colors.muted, 1, [4, 4]);
    plot.label(plot.px(laws.reference) + 6, plot.top + 14, "both laws agree", { light: true, color: colors.muted });
    plot.line([[0, both[0]], [1.05, both[0]]], colors.muted, 2);
    plot.line([[0, 0], [1, most]], colors.s3, 2);
    plot.label(plot.right - 4, plot.py(both[0]) + 17, "Archard", { align: "right", color: colors.muted });
    plot.label(plot.px(0.86), plot.py(0.86 * most) - 10, "Energy law", { align: "right", color: colors.s3 });
    const lost = laws.lost();
    [0, 1, 2, 3].forEach((i) => plot.dot([[smooth, grippy][i % 2].value, lost[i]], 5, i % 2 ? colors.s2 : colors.s1));
  }

  function draw() {
    views.forEach((view, side) => {
      view.clear();
      for (const k of [0, 1]) drawStripe(view, k, 2 * side + k);
      view.flush();
      const c = view.context;
      c.font = "600 13px system-ui, sans-serif";
      c.textAlign = "left";
      c.fillStyle = colors.ink;
      c.fillText(`${sides[side].name}: ${sides[side].counts}`, 12, 20);
    });
    drawChart();
    const [archard, , low, high] = laws.lost();
    const [workLow, workHigh] = laws.work();
    const cubic = (v) => `${digits(v, 3)} mm³`;
    const work = (v) => `${digits(v / 1000, 3)} kJ`;
    out.set({
      way: `${digits(laws.way, 3)} m`,
      smoothWork: work(workLow),
      grippyWork: work(workHigh),
      archard: cubic(archard),
      smoothLost: cubic(low),
      grippyLost: cubic(high),
    });
    const factor = digits(grippy.value / smooth.value, 2);
    say(smooth.value === grippy.value
      ? "Both stripes have the same friction now, so each law takes the same from both."
      : `Same load, same way. Friction does ${factor} times as much work on the grippy stripe, so the energy law takes ${factor} times as much from it. Archard's law takes the same from both.${usedUp() ? " The stripes are used up." : ""}`);
    dirty = false;
  }

  start();
  // The first picture shows stripes that are already worn.
  for (let i = 0; i < 1100; i++) step(1 / 60);

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running) step(dt);
      // Turning one plate turns the other one too.
      const turned = views.find((view) => view.dirty);
      if (turned) for (const view of views) Object.assign(view, { yaw: turned.yaw, pitch: Math.max(0.1, turned.pitch) });
      if (dirty || turned || chart.dirty) {
        chart.dirty = false;
        for (const view of views) view.dirty = false;
        draw();
      }
    },
  };
}
