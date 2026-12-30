// Cloth in 3D that never goes through itself: hands wring a towel, or two sheets fall on a ball.

import { View, colors, draggable, fade, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { ClothSkin, sphere } from "../cloth-skin.js";
import { Plot } from "../plot.js";
import { groups } from "../fields.js";
import { iconButton } from "../icons.js";
import { sides } from "../sides.js";

const FRAME = 1 / 60;
/** Seconds that the plot shows. */
const PAST = 12;
const MARKS = 250;
/** Radius in meters. */
const BALL = 0.15;
const LOOKS = {
  towel: { target: [0, 0.4, 0], fit: [0.8, 0.5], columns: 27 },
  ball: { target: [0, 0.16, 0], fit: [0.62, 0.36], columns: 14 },
};

export function mount(root, { OgcSheets }) {
  const [left, right] = sides(root);
  const name = choice(left, "Scene", [["towel", "Wring a towel"], ["ball", "Two sheets on a ball"]], "towel", () => start());
  const canvas = stage(left, "Cloth in 3D. Drag the cloth to pull on it, or the space around it to turn the view.", "tall grab");
  const say = caption(left);
  const method = choice(right, "Method", [["balls", "With safe balls"], ["push", "Only the push"]], "balls", () => start());
  const bar = controls(right);
  const strength = bar.slider("How hard", { min: 1, max: 30, value: 6, format: (v) => `${v} m/s` });
  iconButton(bar, "shake", "Shake the cloth", () => scene.shake(strength.value));
  iconButton(bar, "again", "Start again", () => start());
  const tight = bar.toggle("Color by the size of the ball", false);
  const numbers = readouts(right, { crossings: "Crossings", gap: "Smallest gap", checks: "Measured in a step", time: "Computing time" });
  const chart = stage(right, "Number of crossings over time", "low");
  legend(right, [["bad", "An edge goes through a triangle here"]]);

  const view = new View(canvas, { yaw: 0.45, pitch: 0.3 });
  const plot = new View(chart, { flat: true });
  const solids = new Solids(view);
  const watch = new Stopwatch();
  let scene = null;
  let parts = [];
  let points = new Float32Array();
  let marks = [];
  let past = [];
  let time = 0;
  let hand = null;

  function start() {
    scene?.free();
    parts.forEach(({ mesh }) => solids.free(mesh));
    scene = new OgcSheets(name.value);
    points = scene.points();
    const triangles = scene.triangles();
    const { target, fit, columns } = LOOKS[name.value];
    let sheets = 0;
    parts = groups(scene.parts(), 4).map(([first, count, start, many]) => {
      const own = triangles.slice(3 * start, 3 * (start + many)).map((v) => v - first);
      const places = points.subarray(3 * first, 3 * (first + count));
      if (name.value === "ball" && first === 0) return { mesh: sphere(BALL), place: [0, BALL, 0] };
      const stripes = Float32Array.from({ length: count }, (_, i) => {
        const [column, row] = [i % columns, Math.floor(i / columns)];
        // Stripes along the towel, which turn into spirals. The sheets are checkered.
        return (name.value === "towel" ? [2, 7].includes(row) : (column % 8 < 4) !== (row % 8 < 4)) ? 1 : 0;
      });
      return { first, count, stripes, sheet: sheets++, mesh: new ClothSkin(own, places, { half: 0.003, rim: true }) };
    });
    Object.assign(view, { target, fit });
    view.resize();
    [past, time, hand] = [[], 0, null];
    watch.value = 0;
  }

  draggable(view, () => parts.filter((part) => part.stripes).flatMap(({ first, count }) => Array.from({ length: count }, (_, k) => {
    const i = first + k;
    return {
      at: [points[3 * i], points[3 * i + 1], points[3 * i + 2]],
      reach: 16,
      move: ([x, y, z]) => {
        hand = { i, target: [x, Math.max(0.01, y), z] };
        scene.pull(i, ...hand.target);
      },
    };
  })));
  const letGo = () => {
    hand = null;
    scene.pull(-1, 0, 0, 0);
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function read() {
    points = scene.points();
    marks = groups(scene.crossings(), 3);
    const balls = scene.balls();
    const most = scene.reach / 2;
    for (const { first, count, stripes, mesh } of parts) {
      if (!stripes) continue;
      const shares = tight.checked ? balls.subarray(first, first + count).map((r) => 1 - Math.min(1, r / most)) : stripes;
      mesh.move(points.subarray(3 * first, 3 * (first + count)), shares);
    }
    past.push([time, marks.length]);
    while (past[0][0] < time - PAST) past.shift();
    numbers.set({
      crossings: marks.length,
      gap: marks.length ? "none" : `${digits(1000 * scene.smallestGap, 2)} mm`,
      checks: `${scene.checks} ×`,
      time: `${digits(watch.value, 2)} ms`,
    });
    say(method.value === "push"
      ? marks.length ? "The zones still push, but some points jumped over them within one step. Now the push holds them on the wrong side."
        : "Without the balls, nothing checks how far a point goes in a step. Watch the red marks."
      : tight.checked ? `Orange points are close to something, so their ball is small. Blue ones may go up to ${digits(500 * scene.reach, 1)} mm before the next measuring.`
        : "Another part of the program looks for edges that go through a triangle. It does not know the distances, and it finds none.");
  }

  function draw() {
    view.clear();
    const [x, z] = [1.05, 0.62];
    view.polygon([[-x, 0, -z], [x, 0, -z], [x, 0, z], [-x, 0, z]], { fill: mix(colors.stage, colors.muted, 0.1), stroke: colors.line, lift: -2e4 });
    const cloth = [colors.s1, colors.s3].map((color) => [mix(color, "#000000", 0.12), mix(color, "#ffffff", 0.62)]);
    const items = parts.map(({ mesh, place, stripes, sheet }) => {
      if (!stripes) return { mesh, place, color: mix(colors.shape, colors.stage, 0.1) };
      const [color, core] = tight.checked ? [mix(colors.s1, colors.stage, 0.5), colors.s2] : cloth[sheet];
      return { mesh, color, core };
    });
    solids.draw(items, { shadows: true });
    for (const place of marks.slice(0, MARKS)) view.dot(place, 3, colors.bad, { ring: false, lift: 50 });
    if (hand) {
      const at = [0, 1, 2].map((k) => points[3 * hand.i + k]);
      view.line(at, hand.target, colors.s2, 2, { dash: [5, 5], lift: 60 });
      view.dot(at, 6, colors.s2, { lift: 61 });
    }
    view.flush();
  }

  function drawChart() {
    plot.clear();
    const high = Math.max(10, ...past.map((p) => p[1])) * 1.1;
    const axes = new Plot(plot, { x: [Math.max(0, time - PAST), Math.max(PAST, time)], y: [0, high], box: [40, 26, -12, -38] });
    axes.axes({ x: "Time in seconds", y: "Crossings" });
    axes.clip(() => axes.line(past, marks.length ? colors.bad : colors.s3, 3));
    if (past.length) axes.dot(past.at(-1), 5, fade(marks.length ? colors.bad : colors.s3, 1));
  }

  start();
  read();
  return {
    redraw() {
      draw();
      drawChart();
    },
    frame() {
      watch.run(() => scene.step(FRAME, method.value === "balls"));
      time += FRAME;
      read();
      draw();
      drawChart();
    },
  };
}
