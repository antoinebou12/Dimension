// A box of sand to rake, pile up and roll through. A drag on the sand uses the tool, and a drag next to
// the box turns the view.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { icon, iconButton } from "../icons.js";
import { SandSurface } from "../sand-surface.js";
import { sphere } from "../cloth-skin.js";
import { solid } from "../solids.js";
import { boxShape, diskShape, rodShape } from "../shapes.js";
import { add, axisAngle, length, multiply, normalize } from "../math.js";

const [COLUMNS, ROWS, SPACING, DEPTH] = [160, 120, 0.003, 0.04];
const [WIDTH, LENGTH] = [COLUMNS * SPACING, ROWS * SPACING];
const [WALL, RIM] = [0.008, 0.05];
/** The radius of a tip, the height of its lower end, the number of tips and their distance. */
const TIPS = { rake: [0.006, 0.031, 5, 0.022], finger: [0.009, 0.02, 1, 0] };
const TOOLS = { ball: "Throw a ball", wheel: "Drive a wheel", rake: "Rake", finger: "Finger", pour: "Pour sand" };
const HINTS = {
  rake: "Drag over the sand to rake it. Drag next to the box to look around.",
  finger: "Drag to draw a line. The sand goes to both sides, and the banks slide until they are flat enough.",
  pour: "Press and hold to pour sand. The heap gets higher, but never steeper.",
  ball: "Drag on the sand to throw a ball that way. A tap drops it from above.",
  wheel: "Press on the sand, and the wheel drives there.",
};
const BALLS = { wood: [600, "Wood"], glass: [2500, "Glass"], steel: [7850, "Steel"] };
const RADIUS = 0.025;
const WHEEL = { radius: 0.036, width: 0.026, mass: 0.3 };
/** Bars on the wheel, as in the code of the sand. */
const BARS = 12;

export function mount(root, { SandLab }) {
  const face = (id) => h("span", { title: TOOLS[id], role: "img", "aria-label": TOOLS[id] }, icon(id));
  const tool = choice(root, "Tool", Object.keys(TOOLS).map((id) => [id, face(id)]), "ball", (id) => pick(id));
  const canvas = stage(root, "A box of sand in 3D. Drag on the sand to use the tool", "tall paint");
  const view = new View(canvas, { target: [WIDTH / 2, 0, LENGTH / 2], fit: [0.33, 0.235], yaw: 0.45, pitch: 0.72 });
  const surface = new SandSurface(view, { columns: COLUMNS, rows: ROWS, spacing: SPACING, rim: RIM - 0.002 });
  const bar = controls(root);
  const kind = bar.select("Ball of", Object.entries(BALLS).map(([id, [, name]]) => [id, name]), "steel");
  const angle = bar.slider("Angle of rest", { min: 20, max: 45, value: 32, format: (v) => `${v}°` }, (v) => lab.setAngle(v));
  const steep = bar.toggle("Color steep places", false);
  iconButton(bar, "flat", "Make the sand flat", () => {
    lab.smooth();
    pick(tool.value);
  });
  iconButton(bar, "again", "Start again", () => start());
  const numbers = readouts(root, { volume: "Sand in the box", steepest: "Steepest slope", sliding: "Slides now", deep: "Below the first level", speed: "Speed" });
  const say = caption(root);

  const ball = striped(sphere(RADIUS, 16, 36));
  const wheel = wheelShape();
  const walls = [-1, 1].flatMap((side) => [
    { mesh: boxShape([WIDTH / 2 + WALL, RIM / 2, WALL / 2]), place: [WIDTH / 2, RIM / 2 - 0.002, LENGTH / 2 + (side * (LENGTH + WALL)) / 2] },
    { mesh: boxShape([WALL / 2, RIM / 2, LENGTH / 2]), place: [WIDTH / 2 + (side * (WIDTH + WALL)) / 2, RIM / 2 - 0.002, LENGTH / 2] },
  ]);
  const [tip, handle] = [rodShape(0.02, 0.0045), rodShape(0.05, 0.004)];
  let lab, heights, turn, hold, clock, auto, volume;

  function start() {
    lab?.free();
    lab = new SandLab(COLUMNS, ROWS, SPACING, DEPTH);
    lab.setAngle(angle.value);
    garden();
    volume = lab.volume();
    [hold, clock, auto] = [null, 0, true];
    heights = lab.heights();
    pick(tool.value);
  }

  /** Raked lines, and rings around a heap, as in a stone garden. */
  function garden() {
    lab.rake(new Float64Array([0.012, LENGTH / 2, WIDTH - 0.012, LENGTH / 2]), 0.006, 0.033, 15, 0.024);
    const middle = [0.34, 0.14];
    lab.pour(...middle, 0.03, 1.1e-4);
    lab.settle();
    const at = (i) => [Math.cos, Math.sin].map((f, k) => middle[k] + 0.082 * f((i * Math.PI) / 24));
    for (let i = 0; i < 48; i++) lab.rake(new Float64Array([...at(i), ...at(i + 1)]), 0.006, 0.033, 2, 0.024);
    lab.settle();
  }

  function pick(id) {
    lab.clear();
    if (id === "wheel") {
      lab.putWheel(new Float64Array([0.07, DEPTH + WHEEL.radius + 0.004, 0.3]), WHEEL.radius, WHEEL.width, WHEEL.mass);
      auto = true;
    }
    turn = [1, 0, 0, 0];
    kind.disabled = id !== "ball";
  }

  const heightAt = ([x, z]) => {
    const [i, j] = [Math.floor(x / SPACING), Math.floor(z / SPACING)];
    return heights[Math.max(0, Math.min(ROWS - 1, j)) * COLUMNS + Math.max(0, Math.min(COLUMNS - 1, i))];
  };

  /** A tap drops the ball, and a longer way throws it. */
  function throwBall([x, z], [toX, toZ]) {
    const way = [6 * (toX - x), 6 * (toZ - z)];
    const fast = Math.hypot(...way);
    const tap = fast < 0.15;
    const speed = way.map((v) => (tap ? 0 : v * Math.min(1, 2.5 / fast)));
    const place = [x, heightAt([x, z]) + RADIUS + (tap ? 0.12 : 0.003), z];
    lab.throw(new Float64Array(place), RADIUS, BALLS[kind.value][0], new Float64Array(speed));
    turn = [1, 0, 0, 0];
  }

  canvas.addEventListener("pointerdown", (e) => {
    const at = surface.under(e, heights);
    if (!at) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    hold = { from: at, at, heading: 0 };
    auto = false;
  });
  canvas.addEventListener("pointermove", (e) => {
    const at = surface.under(e, heights);
    if (!view.busy) canvas.style.cursor = at ? "crosshair" : "grab";
    if (!hold || !at) return;
    if (TIPS[tool.value]) {
      if (Math.hypot(at[0] - hold.at[0], at[1] - hold.at[1]) < SPACING) return;
      lab.rake(new Float64Array([...hold.at, ...at]), ...TIPS[tool.value]);
      hold.heading = Math.atan2(at[1] - hold.at[1], at[0] - hold.at[0]);
    }
    hold.at = at;
  });
  const release = () => {
    hold = null;
    view.busy = false;
  };
  canvas.addEventListener("pointerup", () => {
    if (hold && tool.value === "ball") throwBall(hold.from, hold.at);
    release();
  });
  canvas.addEventListener("pointercancel", release);

  /** Where the wheel drives to, and how fast. */
  function goal() {
    if (tool.value !== "wheel") return [0, 0, 0];
    const [x, , z] = lab.roller();
    if (auto) {
      const next = Math.atan2((z - LENGTH / 2) / 0.11, (x - WIDTH / 2) / 0.17) - 0.7;
      return [WIDTH / 2 + 0.17 * Math.cos(next), LENGTH / 2 + 0.11 * Math.sin(next), 0.22];
    }
    if (!hold) return [0, 0, 0];
    return [...hold.at, Math.min(0.35, 4 * Math.max(0, Math.hypot(hold.at[0] - x, hold.at[1] - z) - 0.02))];
  }

  /** The ball or the wheel as an item to draw and as what casts a shadow. */
  function roller() {
    const now = lab.roller();
    if (!now.length) return {};
    const place = [...now.subarray(0, 3)];
    if (tool.value !== "wheel") {
      return { item: { mesh: ball, place, turn, color: colors.s1, core: mix(colors.s1, "#ffffff", 0.75) }, thing: { place, radius: RADIUS } };
    }
    const [heading, rolled] = now.subarray(9);
    return {
      item: { mesh: wheel, place, turn: multiply(axisAngle([0, 1, 0], -heading), axisAngle([0, 0, 1], -rolled)), color: "#3d434d", core: colors.s2 },
      thing: { place, radius: WHEEL.radius, axis: [-Math.sin(heading), 0, Math.cos(heading)], width: WHEEL.width },
    };
  }

  function tips() {
    const [radius, height, count, gap] = TIPS[tool.value];
    const across = [-Math.sin(hold.heading), 0, Math.cos(hold.heading)];
    const [x, z] = hold.at;
    const up = axisAngle([0, 0, 1], Math.PI / 2);
    const items = Array.from({ length: count }, (_, i) => {
      const off = (i - (count - 1) / 2) * gap;
      return { mesh: tip, place: [x + off * across[0], height + 0.02 + radius, z + off * across[2]], turn: up, color: colors.muted };
    });
    if (count > 1) items.push({ mesh: handle, place: [x, height + 0.045, z], turn: axisAngle([0, 1, 0], -hold.heading - Math.PI / 2), color: colors.s3 });
    return items;
  }

  function draw() {
    // From below, one would only see the box.
    view.pitch = Math.max(0.25, view.pitch);
    view.clear();
    const { item, thing } = roller();
    const items = walls.map((wall) => ({ ...wall, color: mix("#8b6842", colors.stage, 0.12) }));
    if (item) items.push(item);
    if (hold && TIPS[tool.value]) items.push(...tips());
    surface.draw(heights, items, { thing, limit: steep.checked ? angle.value + 2 : 0 });
    if (hold && tool.value === "ball") {
      const [from, to] = [hold.from, hold.at].map((p) => [p[0], heightAt(p) + RADIUS, p[1]]);
      view.ball(from, RADIUS, colors.s1, { alpha: 0.5 });
      view.arrow(from, to.map((v, k) => (k === 1 ? 0 : v - from[k])), colors.ink, 3, 1);
    }
    view.flush();
  }

  function report(sliding) {
    const now = lab.roller();
    const radius = tool.value === "wheel" ? WHEEL.radius : RADIUS;
    const speed = now.length ? length([...now.subarray(3, 6)]) : 0;
    const poured = lab.volume() - volume;
    numbers.set({
      volume: `${(1000 * lab.volume()).toFixed(2)} liters`,
      steepest: `${lab.steepest().toFixed(0)}°`,
      sliding: `${digits(sliding < 5e-8 ? 0 : 1e6 * sliding, 2)} cm³/s`,
      deep: now.length ? `${(1000 * Math.max(0, DEPTH + radius - now[1])).toFixed(1)} mm` : "–",
      speed: now.length ? `${speed < 0.005 ? 0 : speed.toFixed(2)} m/s` : "–",
    });
    if (tool.value === "pour" && poured > 1e-6) say(`You have added ${digits(1e6 * poured, 3)} cm³ of sand. A heap at rest is never steeper than ${angle.value + 2}°.`);
    else say(HINTS[tool.value]);
  }

  start();
  return {
    redraw: draw,
    frame(dt) {
      clock += dt;
      if (auto && tool.value === "ball" && clock > 0.6) {
        auto = false;
        throwBall([0.05, 0.06], [0.2, 0.2]);
      }
      if (hold && tool.value === "pour") lab.pour(...hold.at, 0.014, 6e-5 * dt);
      const sliding = lab.advance(dt, ...goal());
      const now = lab.roller();
      if (now.length && tool.value === "ball") {
        const spin = [...now.subarray(6, 9)];
        if (length(spin) > 1e-6) turn = multiply(axisAngle(normalize(spin), length(spin) * dt), turn);
      }
      heights = lab.heights();
      draw();
      report(sliding);
    },
  };
}

/** The same ball with light stripes, so that one sees it roll. */
function striped({ points, triangles }) {
  const light = (corners) => {
    const [x, , z] = corners.reduce(add);
    return Math.floor((Math.atan2(z, x) / Math.PI + 1) * 3) % 2 === 1;
  };
  return solid(points, triangles, light);
}

/** A wheel around the z axis, with bars on its tire and an orange rim. */
function wheelShape() {
  const steps = 8;
  const outline = Array.from({ length: BARS * steps }, (_, i) => {
    const turn = (2 * Math.PI * (i + 0.5)) / (BARS * steps);
    const radius = (i % steps < steps / 2 ? 1 : 0.94) * WHEEL.radius;
    return [radius * Math.sin(turn), -radius * Math.cos(turn)];
  });
  const round = (radius) => Array.from({ length: 40 }, (_, i) => [radius * Math.cos((i * Math.PI) / 20), radius * Math.sin((i * Math.PI) / 20)]);
  const parts = [
    diskShape(outline, WHEEL.width / 2),
    diskShape(round(0.62 * WHEEL.radius), WHEEL.width / 2 + 0.0012),
    diskShape(round(0.17 * WHEEL.radius), WHEEL.width / 2 + 0.004),
  ];
  const [points, triangles] = [[], []];
  for (const part of parts) {
    triangles.push(...part.triangles.map((v) => v + points.length));
    points.push(...part.points);
  }
  const rim = new Set(parts[1].points);
  return solid(points, triangles, (corners) => rim.has(corners[0]));
}
