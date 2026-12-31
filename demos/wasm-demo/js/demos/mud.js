// A box of mud to step into, drive through and tilt. A drag on the mud uses the tool, and a drag next to the
// box turns the view.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { icon, iconButton } from "../icons.js";
import { SandSurface } from "../sand-surface.js";
import { sphere } from "../cloth-skin.js";
import { rodShape } from "../shapes.js";
import { bootShape, striped, tray, wheelShape } from "../sand-things.js";
import { kindOf, look } from "../mud.js";
import { add, axisAngle, clamp, length, multiply, normalize } from "../math.js";

const [COLUMNS, ROWS, SPACING, DEPTH] = [160, 120, 0.003, 0.04];
const [WIDTH, LENGTH] = [COLUMNS * SPACING, ROWS * SPACING];
const RIM = 0.05;
/** The radius of a tip, the height of its lower end, the number of tips and their distance. */
const TIPS = { rake: [0.006, 0.026, 5, 0.022], finger: [0.009, 0.015, 1, 0] };
const TOOLS = { boot: "Step in with a boot", ball: "Throw a ball", wheel: "Drive a wheel", rake: "Rake", finger: "Finger", pour: "Pour" };
const HINTS = {
  boot: "Press on the mud to step in, and let go to pull the boot out. The longer you stand, the deeper you sink.",
  rake: "Drag over the mud to rake it. Dry sand slides back, stiff mud keeps the lines, and slurry closes them.",
  finger: "Drag to draw a line, and watch if it stays.",
  pour: "Press and hold to pour. Only sand makes a cone. Mud makes a dome, and slurry a puddle.",
  ball: "Drag on the mud to throw a ball that way. A tap drops it from above.",
  wheel: "Press on the mud, and the wheel drives there. If the mud cannot hold the tire, it spins and digs itself in.",
};
const BALLS = { wood: [600, "Wood"], glass: [2500, "Glass"], steel: [7850, "Steel"] };
const RADIUS = 0.025;
const WHEEL = { radius: 0.036, width: 0.026, mass: 0.3 };
const BOOT = { length: 0.17, width: 0.066, height: 0.15 };
/** Kilograms that stand on the boot, and of the boot alone. */
const [LOAD, EMPTY] = [5, 0.4];
/** Newtons that the hand adds each second. */
const PULL = 45;
const G = 9.81;
/** Seconds in one step, and the most that pass in a frame: a slow computer shows the same, only later. */
const [STEP, MOST] = [1 / 240, 0.05];
/** Where somebody walks through the box at the start: x, z and heading. */
const WALK = [[0.1, 0.25, 0.1], [0.23, 0.13, -0.05], [0.37, 0.235, 0.12]];

export function mount(root, { MudLab, mudOfWater, soleWidth }) {
  const face = (id) => h("span", { title: TOOLS[id], role: "img", "aria-label": TOOLS[id] }, icon(id));
  const tool = choice(root, "Tool", Object.keys(TOOLS).map((id) => [id, face(id)]), "boot", (id) => pick(id));
  const canvas = stage(root, "A box of mud in 3D. Drag on the mud to use the tool", "tall paint");
  const view = new View(canvas, { target: [WIDTH / 2, 0.02, LENGTH / 2], fit: [0.33, 0.235], yaw: 0.45, pitch: 0.68 });
  const surface = new SandSurface(view, { columns: COLUMNS, rows: ROWS, spacing: SPACING, rim: RIM - 0.002 });
  const bar = controls(root);
  const water = bar.slider("Water", { min: 0, max: 80, value: 57, format: (v) => `${v} % · ${kindOf(v / 100)}` }, () => soak());
  const tilt = bar.slider("Tilt the box", { min: 0, max: 35, value: 0, format: (v) => `${v}°` }, (v) => lab.setTilt(v));
  const kind = bar.select("Ball of", Object.entries(BALLS).map(([id, [, name]]) => [id, name]), "steel");
  iconButton(bar, "flat", "Make it flat", () => {
    lab.smooth();
    pick(tool.value);
  });
  iconButton(bar, "again", "Start again", () => start());
  const numbers = readouts(root, { strength: "Bears without flowing", viscosity: "Viscosity", flowing: "Flows now", deep: "Below the first level", thing: "Pull to get out" });
  const say = caption(root);

  const ball = striped(sphere(RADIUS, 16, 36));
  const wheel = wheelShape(WHEEL);
  const boot = bootShape(soleWidth, BOOT.length, BOOT.width, BOOT.height);
  const walls = tray(WIDTH, LENGTH, RIM);
  const [tip, handle] = [rodShape(0.02, 0.0045), rodShape(0.05, 0.004)];
  let lab, heights, turn, hold, step, walk, clock, mud, peak, note;
  let [spare, flowing] = [0, 0];

  function start() {
    lab?.free();
    lab = new MudLab(COLUMNS, ROWS, SPACING, DEPTH, RIM);
    soak();
    lab.setTilt(tilt.value);
    // Mud is never quite flat.
    for (const [x, z, r, v] of [[0.42, 0.07, 0.03, 5e-5], [0.05, 0.08, 0.035, 4e-5], [0.3, 0.33, 0.03, 4e-5]]) lab.pour(x, z, r, v);
    [hold, step, clock, peak, note] = [null, null, 0, 0, ""];
    walk = tool.value === "boot" ? [...WALK] : [];
    heights = lab.heights();
    pick(tool.value, true);
  }

  function soak() {
    mud = mudOfWater(water.value / 100);
    lab.setMud(mud);
    // The last pull was in something else.
    [peak, note] = [0, ""];
  }

  function pick(id, fresh = false) {
    lab.clear();
    if (!fresh) walk = [];
    step = null;
    if (id === "wheel") {
      lab.putWheel(new Float64Array([0.07, DEPTH + WHEEL.radius + 0.004, 0.3]), WHEEL.radius, WHEEL.width, WHEEL.mass);
      walk = [true];
    }
    turn = [1, 0, 0, 0];
    kind.disabled = id !== "ball";
  }

  /** Calls the mud by its name, which is sand or slurry with less or more water. */
  const here = (text) => text.replace(/\b([Tt]he) mud\b/g, `$1 ${kindOf(water.value / 100).split(" ").at(-1)}`);

  const heightAt = ([x, z]) => {
    const [i, j] = [Math.floor(x / SPACING), Math.floor(z / SPACING)];
    return heights[clamp(j, 0, ROWS - 1) * COLUMNS + clamp(i, 0, COLUMNS - 1)];
  };

  /** A tap drops the ball, and a longer way throws it. */
  function throwBall([x, z], [toX, toZ]) {
    const way = [6 * (toX - x), 6 * (toZ - z)];
    const fast = Math.hypot(...way);
    const tap = fast < 0.15;
    const speed = way.map((v) => (tap ? 0 : v * Math.min(1, 2.5 / fast)));
    lab.throw(new Float64Array([x, heightAt([x, z]) + RADIUS + (tap ? 0.12 : 0.003), z]), RADIUS, BALLS[kind.value][0], new Float64Array(speed));
    turn = [1, 0, 0, 0];
  }

  /** Puts the boot above a place. It stands there until `step.lift` is a number. */
  function stepIn([x, z], heading) {
    const inside = [clamp(x, 0.09, WIDTH - 0.09), clamp(z, 0.045, LENGTH - 0.045)];
    lab.putBoot(new Float64Array([inside[0], heightAt(inside) + 0.05, inside[1]]), heading, BOOT.length, BOOT.width);
    step = { time: 0, lift: null, most: 0, landed: false };
  }

  canvas.addEventListener("pointerdown", (e) => {
    const at = surface.under(e, heights);
    if (!at) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    hold = { from: at, at, heading: 0 };
    walk = [];
    if (tool.value === "boot") stepIn(at, 0.1);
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
    if (walk.length) {
      const next = Math.atan2((z - LENGTH / 2) / 0.11, (x - WIDTH / 2) / 0.17) - 0.7;
      return [WIDTH / 2 + 0.17 * Math.cos(next), LENGTH / 2 + 0.11 * Math.sin(next), 0.18];
    }
    if (!hold) return [0, 0, 0];
    return [...hold.at, Math.min(0.3, 4 * Math.max(0, Math.hypot(hold.at[0] - x, hold.at[1] - z) - 0.02))];
  }

  /** One moment of the boot: it falls, stands, and is pulled out with more and more force. */
  function tread(dt) {
    if (!step) {
      if (walk.length && clock > 0.4) stepIn(walk[0].slice(0, 2), walk.shift()[2]);
      return lab.advance(dt, 0, 0, 0);
    }
    const [x, y, z, , , touches] = lab.boot();
    if (touches) {
      step.landed = true;
      step.time += dt;
    }
    if (step.lift === null && step.landed && !hold && step.time > 1.1) step.lift = EMPTY * G;
    if (step.lift === null) return lab.tread(dt, LOAD, 0);
    if (touches) {
      step.lift += PULL * dt;
      step.most = Math.max(step.most, step.lift - EMPTY * G);
      return lab.tread(dt, EMPTY, step.lift);
    }
    if (peak !== step.most) {
      peak = step.most;
      const share = peak / (LOAD * G);
      note = share < 0.08 ? "The boot comes out as if nothing held it. Air gets between the grains at once." : here(`The mud let go at ${digits(peak, 2)} N. That is ${digits(100 * share, 2)} % of the weight that pushed the boot in.`);
    }
    if (y > heightAt([x, z]) + 0.12) {
      lab.clear();
      step = null;
      clock = 0;
      return 0;
    }
    return lab.tread(dt, EMPTY, EMPTY * G + 3);
  }

  /** The ball, the wheel or the boot as an item to draw and as what casts a shadow. */
  function thing() {
    const foot = lab.boot();
    if (foot.length) {
      const [x, y, z, heading] = foot;
      const place = [x, y, z];
      const shin = [x - 0.27 * BOOT.length * Math.cos(heading), y + 0.4 * BOOT.height, z - 0.27 * BOOT.length * Math.sin(heading)];
      return {
        item: { mesh: boot, place, turn: axisAngle([0, 1, 0], -heading), color: "#e2a91d", core: "#39332b" },
        thing: { place: shin, radius: 0.45 * BOOT.width, axis: [0, 1, 0], width: BOOT.height },
      };
    }
    const now = lab.roller();
    if (!now.length) return {};
    const place = [...now.subarray(0, 3)];
    if (tool.value !== "wheel") return { item: { mesh: ball, place, turn, color: colors.s1, core: mix(colors.s1, "#ffffff", 0.75) }, thing: { place, radius: RADIUS } };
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
    view.pitch = Math.max(0.25, view.pitch);
    view.tilt = (tilt.value * Math.PI) / 180;
    view.clear();
    const { item, thing: shade } = thing();
    const items = walls.map((wall) => ({ ...wall, color: mix("#8b6842", colors.stage, 0.12) }));
    if (item) items.push(item);
    if (hold && TIPS[tool.value]) items.push(...tips());
    surface.draw(heights, items, { thing: shade, mud: look(water.value / 100) });
    if (hold && tool.value === "ball") {
      const [from, to] = [hold.from, hold.at].map((p) => [p[0], heightAt(p) + RADIUS, p[1]]);
      view.ball(from, RADIUS, colors.s1, { alpha: 0.5 });
      view.arrow(from, to.map((v, k) => (k === 1 ? 0 : v - from[k])), colors.ink, 3, 1);
    }
    if (step?.lift && step.landed) {
      const [x, y, z, , , touches] = lab.boot();
      const from = [x - 0.27 * BOOT.length, y + BOOT.height + 0.004, z];
      const long = 0.02 + 0.0012 * (step.lift - EMPTY * G);
      if (touches) {
        view.arrow(from, [0, Math.min(0.11, long), 0], colors.s2, 5, 1);
        view.text(add(from, [0, Math.min(0.11, long), 0]), `${digits(step.lift - EMPTY * G, 2)} N`, { dx: 12, dy: 8 });
      }
    }
    view.flush();
  }

  const WORDS = { ball: "Speed", wheel: "The tire spins" };
  function report(flowing) {
    const [, friction, cohesion, viscosity] = mud;
    const [now, foot] = [lab.roller(), lab.boot()];
    const low = tool.value === "wheel" ? WHEEL.radius : RADIUS;
    const deep = foot.length ? DEPTH - foot[1] : now.length ? DEPTH + low - now[1] : null;
    const spilled = lab.spilled();
    const values = {
      ball: now.length ? `${digits(length([...now.subarray(3, 6)]), 2)} m/s` : "–",
      wheel: `${Math.round(100 * lab.slip)} %`,
    };
    numbers.rename("thing", WORDS[tool.value] ?? "Pull to get out");
    numbers.set({
      strength: friction > 1 ? (cohesion > 1 ? `${digits(cohesion, 2)} Pa + friction` : "only friction") : `${digits(cohesion, 2)} Pa`,
      viscosity: viscosity < 1e-3 ? "none" : `${digits(viscosity, 2)} Pa·s`,
      flowing: `${digits(flowing < 5e-8 ? 0 : 1e6 * flowing, 2)} cm³/s`,
      deep: deep === null ? "–" : `${(1000 * Math.max(0, deep)).toFixed(0)} mm`,
      thing: values[tool.value] ?? (peak ? `${digits(peak, 2)} N` : "–"),
    });
    if (spilled > 1e-5) say(`${digits(1000 * spilled, 2)} liters have flowed over the edge.`);
    else if (tool.value === "wheel" && lab.slip > 0.5 && goal()[2] > 0.05) say(here("The wheel is stuck. The mud below the tire gives way before it can push the wheel forward."));
    else if (tool.value === "boot" && note && !hold) say(note);
    else say(here(HINTS[tool.value]));
  }

  function move(dt) {
    clock += dt;
    if (hold && tool.value === "pour") lab.pour(...hold.at, 0.014, 8e-5 * dt);
    flowing = tool.value === "boot" ? tread(dt) : lab.advance(dt, ...goal());
    if (tool.value !== "ball") return;
    const spin = [...lab.roller().subarray(6, 9)];
    if (length(spin) > 1e-6) turn = multiply(axisAngle(normalize(spin), length(spin) * dt), turn);
  }

  start();
  return {
    redraw: draw,
    frame(dt) {
      spare = Math.min(spare + dt, MOST);
      for (; spare >= STEP; spare -= STEP) move(STEP);
      heights = lab.heights();
      draw();
      report(flowing);
    },
  };
}
