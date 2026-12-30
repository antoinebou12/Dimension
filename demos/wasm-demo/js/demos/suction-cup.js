// A cut through a suction cup, with all forces on it, and how much it holds under each angle.

import { View, colors, draggable, fade, mix } from "../view.js";
import { digits, legend, stage } from "../ui.js";
import { Plot } from "../plot.js";
import { groups } from "../fields.js";
import { HeldCup } from "../suction.js";
import { sides } from "../sides.js";

/** Lengths of the picture in cm: an arrow for 1 N of the pull, one for the full pressure of the air, and one for 1 kN/m of the rim. */
const [NEWTON, OUTSIDE, RIM] = [0.0068, 1.5, 0.55];
const FULL = 101325;
const LARGER = 5;
const THICK = 0.28;
const DOTS = 90;
const STEPS = 40;

export function mount(root, wasm) {
  const [left, right] = sides(root);
  const canvas = stage(left, "A cut through a suction cup on a plate, with arrows for all forces. Drag the end of the pull.");
  legend(left, [["s2", "Air outside and the pull"], ["s1", "Air below the cup"], ["s3", "The plate holds against the rim"]]);
  const cup = new HeldCup(right, wasm, { force: 220, angle: 25, plate: "0.3" });
  const chart = stage(right, "The strongest pull that the cup can take, for each angle", "low");
  const view = new View(canvas, { flat: true, target: [0.7, 2.45, 0], fit: [7, 3.6] });
  const plot = new View(chart, { flat: true });
  const dots = Array.from({ length: DOTS }, (_, i) => [(0.754878 * i) % 1, (0.56984 * i) % 1, i]);
  let axes = null;
  let limits = [];
  let age = 1;
  let clock = 0;
  let end = [0, 0, 0];

  function draw() {
    view.clear();
    const off = cup.hold === "off";
    const radius = cup.radius.value;
    const dome = 100 * cup.dome;
    const angle = (cup.angle.value * Math.PI) / 180;
    const way = Math.min(4.5, 26 * cup.gone ** 2);
    const [ax, ay] = [way * Math.sin(angle) + 100 * cup.slid, way * Math.cos(angle)];
    const rim = groups(cup.lab.rim(2), 2);
    // `s` goes from -1 at the side that lifts first to 1 at the side of the pull.
    const lifted = (s) => (s < 0 ? s * s * Math.min(1.2, 100 * LARGER * rim[1][1]) : 0);
    const under = (s) => [ax + s * radius, ay + dome * (1 - s * s) + lifted(s), 0];
    const normal = (s) => {
      const slope = (-2 * dome * s) / radius;
      const size = Math.hypot(slope, 1);
      return [-slope / size, 1 / size];
    };
    const row = Array.from({ length: STEPS + 1 }, (_, i) => (2 * i) / STEPS - 1);
    // The rubber gets thin toward the rim.
    const over = (s) => {
      const [x, y] = under(s);
      const [nx, ny] = normal(s);
      const thick = THICK * (1.25 - 0.7 * s * s);
      return [x + thick * nx, y + thick * ny, 0];
    };

    view.polygon([[-9, 0, 0], [9, 0, 0], [9, -2, 0], [-9, -2, 0]], { fill: mix(colors.stage, colors.muted, 0.22), lift: -30 });
    view.line([-9, 0, 0], [9, 0, 0], colors.muted, 2, { lift: -20 });

    // The space below the cup, and the air in it. A leak adds more dots.
    if (!off) {
      view.polygon([...row.map(under), [ax + radius, 0, 0], [ax - radius, 0, 0]], { fill: fade(colors.s1, 0.14), lift: -10 });
      for (const [a, b, i] of dots.slice(0, Math.round(DOTS * Math.min(1, cup.share)))) {
        const s = 1.86 * a - 0.93 + 0.02 * Math.sin(2 * clock + i);
        view.dot([ax + s * radius, 0.06 + (0.08 + 0.8 * b) * dome * (1 - s * s), 0], 2.4, colors.s1, { ring: false, lift: -5 });
      }
    }
    const rubber = mix(colors.s3, colors.shape, 0.35);
    view.polygon([...row.map(under), ...[...row].reverse().map(over)], { fill: rubber, stroke: mix(rubber, colors.ink, 0.4), width: 1.5 });
    const hand = [ax, ay + Math.max(cup.handle.value, dome + 0.7), 0];
    view.line([ax, ay + dome + THICK, 0], hand, mix(rubber, colors.ink, 0.25), 12, { lift: 1 });
    view.dot(hand, 11, mix(rubber, colors.ink, 0.35), { lift: 2 });

    if (!off) {
      // The outer air pushes everywhere with the same pressure, and the inner air against it.
      const inside = (OUTSIDE * cup.inside) / FULL;
      for (let i = 1; i < 12; i++) {
        const s = i / 6 - 1;
        const [nx, ny] = normal(s);
        const [x, y] = over(s);
        if (Math.abs(s) > 0.12) view.arrow([x + (OUTSIDE + 0.06) * nx, y + (OUTSIDE + 0.06) * ny, 0], [-OUTSIDE * nx, -OUTSIDE * ny, 0], colors.s2, 2.2, 3);
        const [u, v] = under(s);
        if (inside > 0.12 && dome * (1 - s * s) > 0.3) view.arrow([u, v - 0.9 * Math.min(inside, v), 0], [0, 0.9 * Math.min(inside, v), 0], colors.s1, 2, 3);
      }
      // The plate pushes back at both ends of the cut.
      [[1, rim[0]], [-1, rim[1]]].forEach(([side, [push, up]]) => {
        const long = Math.min(1.5, (RIM * push) / 1000);
        const x = ax + side * radius;
        if (up > 0) {
          const phase = (1.5 * clock) % 1;
          for (const shift of [0, 0.5]) {
            const p = (phase + shift) % 1;
            view.arrow([x + side * (1.9 - 1.6 * p), 0.16, 0], [-0.7 * side, 0, 0], fade(colors.s1, Math.sin(Math.PI * p)), 3, 5);
          }
          view.text([x + side * 1.2, 0.5, 0], "air comes in", { dx: 0, dy: -10, align: "center" });
        } else if (long > 0.04) {
          view.arrow([x, -long - 0.03, 0], [0, long, 0], colors.s3, 5, 5);
          view.text([x, -long, 0], `${digits(push / 100, 2)} N/cm`, { dx: 0, dy: 16, align: "center" });
        }
      });
      const pull = NEWTON * cup.force.value;
      end = [hand[0] + pull * Math.sin(angle), hand[1] + pull * Math.cos(angle), 0];
      view.arrow(hand, [end[0] - hand[0], end[1] - hand[1], 0], colors.s2, 6, 10);
      view.text(end, `${cup.force.value} N`, { dx: 12, dy: 4 });
    }
    view.flush();
    return hand;
  }

  function drawChart() {
    plot.clear();
    const high = 1.12 * cup.best;
    axes = new Plot(plot, { x: [0, 90], y: [0, high], box: [52, 26, -16, -38] });
    axes.axes({ x: "Angle of the pull in degrees. 0 is straight away from the plate", y: "Pull in N", xs: [0, 15, 30, 45, 60, 75, 90] });
    const step = 90 / (limits.length - 1);
    const weaker = limits.map(([opens, slides], i) => [i * step, 0, Math.min(high, opens, slides)]);
    axes.clip(() => {
      axes.band(weaker, fade(colors.s3, 0.16));
      axes.line([[0, cup.best], [90, cup.best]], colors.muted, 1.5, [4, 4]);
      axes.line(limits.map(([opens], i) => [i * step, opens]), colors.s2, 2.5);
      axes.line(limits.map(([, slides], i) => [i * step, slides]), colors.s1, 2.5);
    });
    axes.label(axes.right - 6, axes.py(cup.best) - 7, `pressure of the air × area, ${digits(cup.best, 3)} N`, { align: "right", color: colors.muted });
    const name = (k, i, dy, text, color) => axes.label(axes.px(i * step), Math.max(axes.top + 14, axes.py(limits[i][k]) + dy), text, { color, align: "center" });
    name(0, Math.round(limits.length * 0.62), -14, "one side opens", colors.s2);
    name(1, limits.length - 5, limits.at(-1)[1] < limits.at(-1)[0] ? 24 : -12, "it slides", colors.s1);
    axes.dot([cup.angle.value, cup.force.value], 7, cup.hold === "holds" ? colors.good : colors.bad);
  }

  let hand = [0, 2, 0];
  draggable(view, () => (cup.hold === "off" ? [] : [{
    at: end,
    reach: 60,
    move([x, y]) {
      const [dx, dy] = [x - hand[0], Math.max(0, y - hand[1])];
      cup.force.value = Math.min(700, Math.hypot(dx, dy) / NEWTON);
      cup.angle.value = (Math.atan2(Math.max(0, dx), dy) * 180) / Math.PI;
      cup.change();
    },
  }]));
  draggable(plot, () => (axes ? [{
    at: [0, 0, 0],
    reach: Infinity,
    move(_, event) {
      const box = chart.getBoundingClientRect();
      const [x, y] = axes.at(event.clientX - box.left, event.clientY - box.top);
      cup.angle.value = Math.min(90, Math.max(0, x));
      cup.force.value = Math.min(700, Math.max(0, y));
      cup.change();
    },
  }] : []));

  limits = cup.limits(31);
  return {
    redraw() {
      hand = draw();
      drawChart();
    },
    frame(dt) {
      clock += dt;
      age += dt;
      cup.frame(dt);
      if (cup.gone > 2.2) cup.press();
      if (cup.hold !== "off" && (cup.changed || age > 0.3)) {
        limits = cup.limits(31);
        [cup.changed, age] = [false, 0];
      }
      hand = draw();
      drawChart();
    },
  };
}
