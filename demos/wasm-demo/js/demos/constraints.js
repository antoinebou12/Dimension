// Bodies with joints and contacts that move: a chain, a tower and a rope bridge.

import { View, colors, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot, ticks } from "../plot.js";

const FRAME = 1 / 60;
/** Seconds that the curve shows. */
const PAST = 6;
const RATIOS = [1, 2, 5, 10, 20, 50, 100];
const STEPS = [1, 2, 4, 8];
const SCENES = {
  chain: { name: "Chain with a weight", target: [0, 1.4, 0], fit: [1.5, 1.45], heavy: "Mass of the weight", light: ["rod", "rods"], start: [2, "push"] },
  tower: { name: "Tower of boxes", target: [0, 1.1, 0], fit: [1.5, 1.25], heavy: "Mass of the top box", light: ["box", "boxes"], start: [0, "push"] },
  bridge: { name: "Rope bridge", target: [0, 1.2, 0], fit: [1.75, 1.35], heavy: "Mass of each box", light: ["plank", "planks"], start: [1, "spring"] },
};

export function mount(root, { ConstraintWorld }) {
  const mass = (v) => `${RATIOS[v]} ${SCENES[scene.value].light[v > 0 ? 1 : 0]}`;
  const scene = choice(root, "Scene", Object.entries(SCENES).map(([k, s]) => [k, s.name]), "chain", () => {
    [heavy.value, repair.value] = SCENES[scene.value].start;
    restart();
  });
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "Solid bodies in a vertical plane. Pull them with the pointer.", "tall");
  legend(left, [["shape", "Body"], ["s2", "Force in a joint or contact, wider is stronger"], ["bad", "Gap"]]);
  const say = caption(left);
  const bar = controls(right);
  const heavy = bar.slider("Mass of the heavy body", { min: 0, max: RATIOS.length - 1, value: 2, format: (v) => mass(v) }, () => restart());
  const rounds = bar.slider("Rounds in each step", { min: 1, max: 50, value: 10 }, () => settings());
  const small = bar.slider("Steps for each picture", { min: 0, max: STEPS.length - 1, value: 0, format: (v) => STEPS[v] }, () => settings());
  const warm = bar.toggle("Start with the pushes of the last step", true, () => settings());
  const method = bar.select("Joints", [["rounds", "One after the other"], ["once", "All at once"]], "rounds", () => settings());
  const repair = bar.select("Repair of gaps", [["push", "A tenth in each step"], ["spring", "Spring with a damper"], ["never", "None"]], "push", () => settings());
  const buttons = controls(right);
  buttons.button("Push to the side", () => shove());
  buttons.button("Start again", () => restart());
  const numbers = readouts(right, { error: "Widest gap or overlap", time: "Computing time for a picture" });
  right.append(h("h3", {}, "Gap or overlap"));
  const chart = new View(stage(right, "The widest gap or overlap in the last seconds", "low"), { flat: true });
  const view = new View(canvas, { flat: true, ...SCENES.chain });
  const watch = new Stopwatch();
  let world = null;
  let history = [];
  let clock = 0;
  let spare = 0;
  let nudge = 0;

  function restart() {
    world?.free();
    const { target, fit } = SCENES[scene.value];
    world = new ConstraintWorld(scene.value, RATIOS[heavy.value]);
    Object.assign(view, { target, fit });
    view.resize();
    heavy.input.closest(".control").querySelector("output").textContent = mass(heavy.value);
    [history, clock, nudge, watch.value] = [[], 0, 0, 0];
    settings();
  }

  function settings() {
    const once = method.value === "once";
    rounds.input.disabled = once;
    world.setRounds(once ? 0 : rounds.value);
    world.setWarmStart(warm.checked);
    world.setRepair(repair.value, 30);
    world.setSteps(STEPS[small.value]);
    say(tell());
    view.dirty = true;
  }

  function tell() {
    if (repair.value === "never") return "The solver makes the speeds right, but nobody looks at the places. Push the bodies to the side a few times. Each step leaves a tiny gap, and the gaps only get wider.";
    const [chain, tower] = [scene.value === "chain", scene.value === "tower"];
    const ratio = RATIOS[heavy.value];
    if (method.value === "once") {
      if (chain && ratio >= 50 && small.value < 2) return "Now one system of equations gives all forces, and the chain hangs still. But push it to the side: it begins to jump. Each force keeps its direction for a whole step, which is too long for such a pull. Take four steps for each picture.";
      return "Now one system of equations gives the forces of all joints, so the gaps stay tiny. Contacts are not equations, so they still need rounds.";
    }
    if (!warm.checked) return "Each step starts from zero, and a few rounds are not enough to find the forces. So the bodies sink into each other or the joints open. Turn the start with the last pushes on again.";
    if (repair.value === "spring") return "Each constraint is a stiff spring with a damper now. A spring gives way under a load, so the gaps do not close. But it is calm where the other repair already jumps.";
    if (chain && ratio >= 2 * rounds.value) return "The rounds are too few for this weight. Each step starts with pushes that are not right yet, and the repair of the gaps adds to them. So the pushes swing up, and the chain jumps. Take more rounds, or the spring.";
    if (tower && ratio >= 0.5 * rounds.value) return "The box on top is too heavy for so few rounds. The boxes sink into each other, lean over, and the tower falls. Take 50 rounds and start again.";
    if (scene.value === "bridge" && rounds.value < 30) return "The bridge trembles. Its planks are pulled tight like a rope, and this needs many rounds. Take 30 rounds, or the spring.";
    return "Pull a body with the pointer. Then make the heavy body heavier, or turn off the start with the last pushes, and look at the gaps.";
  }

  /** Pulls the last body to the side for a moment, for everybody without a pointer. */
  function shove() {
    nudge = 0.35;
    const flat = world.bodies();
    const last = flat.length - 6;
    world.grab(flat[last], flat[last + 1]);
    world.pull(flat[last] + 1.2, flat[last + 1]);
  }

  const place = (e) => view.unproject(e, [0, 0, 0]);
  let held = false;
  canvas.addEventListener("pointerdown", (e) => {
    const [x, y] = place(e);
    held = world.grab(x, y);
    if (held) canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (held) world.pull(...place(e).slice(0, 2));
    else canvas.style.cursor = "grab";
  });
  const letGo = () => {
    if (held) world.release();
    held = false;
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function draw() {
    view.clear();
    const flat = world.bodies();
    const joints = world.joints();
    const edge = mix(colors.shape, colors.ink, 0.35);
    const light = Math.min(...Array.from({ length: flat.length / 6 - 1 }, (_, i) => flat[6 * i + 11]));
    for (let i = 0; i < flat.length; i += 6) {
      const [x, y, angle, w, t, mass] = flat.subarray(i, i + 6);
      const [s, c] = [Math.sin(angle), Math.cos(angle)];
      const corners = [[-w, -t], [w, -t], [w, t], [-w, t]].map(([a, b]) => [x + c * a - s * b, y + s * a + c * b, 0]);
      const fill = i === 0 ? mix(colors.shape, colors.stage, 0.5) : mass > 1.5 * light ? mix(colors.shape, colors.ink, 0.3) : colors.shape;
      view.polygon(corners, { fill, stroke: edge, width: i ? 1.5 : 1, lift: i ? 0 : -5 });
    }
    // What holds the ends of a chain or a bridge.
    const ends = { chain: [0], tower: [], bridge: [0, joints.length - 6] }[scene.value];
    for (const i of ends) view.dot([joints[i], joints[i + 1], 0], 9, colors.muted, { ring: false, lift: 1 });
    // The widest line stands for the whole weight.
    let weight = 0;
    for (let i = 6; i < flat.length; i += 6) weight += 9.81 * flat[i + 5];
    const wide = (force) => Math.min(12, (10 * force) / weight);
    for (let i = 0; i < joints.length; i += 6) {
      const [px, py, qx, qy, fx, fy] = joints.subarray(i, i + 6);
      const force = Math.hypot(fx, fy);
      const size = 0.08 / (force || 1);
      view.line([px - fx * size, py - fy * size, 0], [px + fx * size, py + fy * size, 0], colors.s2, wide(force), { lift: 2 });
      if (Math.hypot(qx - px, qy - py) > 0.004) view.line([px, py, 0], [qx, qy, 0], colors.bad, 3, { lift: 5 });
      view.dot([(px + qx) / 2, (py + qy) / 2, 0], 3.5, colors.ink, { ring: false, lift: 6 });
    }
    const contacts = world.contacts();
    for (let i = 0; i < contacts.length; i += 4) {
      const [x, y, fx, fy] = contacts.subarray(i, i + 4);
      const force = Math.hypot(fx, fy);
      if (force < 0.002 * weight) continue;
      const size = 0.08 / force;
      view.line([x - fx * size, y - fy * size, 0], [x + fx * size, y + fy * size, 0], colors.s2, wide(force), { lift: 2 });
    }
    view.flush();
  }

  function drawCurve() {
    chart.clear();
    const highest = Math.max(1, ...history.map((p) => p[1]));
    const top = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 5000].find((v) => v >= highest) ?? highest;
    const plot = new Plot(chart, { x: [-PAST, 0], y: [0, top], box: [54, 14, -12, -38] });
    plot.axes({ x: "Seconds ago", xs: ticks(-PAST, 0, 3), ys: [0, top / 2, top], formatX: (v) => digits(Math.abs(v)), formatY: (v) => `${digits(v)} mm` });
    plot.clip(() => plot.line(history.map(([t, e]) => [t - clock, e]), colors.s1, 2));
  }

  restart();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      spare = Math.min(spare + dt, 3 * FRAME);
      const count = Math.floor(spare / FRAME + 1e-6);
      spare -= count * FRAME;
      for (let k = 0; k < count; k++) {
        if (nudge > 0 && (nudge -= FRAME) <= 0) world.release();
        watch.run(() => world.step());
        clock += FRAME;
        history.push([clock, 1000 * world.error]);
      }
      while (history.length > 2 && history[1][0] < clock - PAST) history.shift();
      if (count) numbers.set({ error: `${digits(history.at(-1)[1], 2)} mm`, time: `${digits(watch.value, 2)} ms` });
      if (count || view.dirty || chart.dirty) {
        draw();
        drawCurve();
      }
      view.dirty = chart.dirty = false;
    },
  };
}
