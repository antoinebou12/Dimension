// Inverse kinematics: six methods, step by step, on a flat arm or an arm in space.

import { View, colors, draggable, fade } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, h, legend, millimeters, player, readouts, stage } from "../ui.js";
import { length, sub, vectors } from "../math.js";

const METHODS = [["fabrik", "FABRIK"], ["fabrik-sqp", "FABRIK + SQP"], ["ccd", "CCD"], ["jacobian", "Jacobian"], ["halley", "Halley"], ["hessian", "Hessian"]];
/** Method in the address, such as ik/#ccd. The boxes on the start page link this way. */
const chosen = () => METHODS.find(([id]) => `#${id}` === location.hash)?.[0] ?? "fabrik";
const LINKS = 5;
const MOST = 24;
const LIMIT = 1.1;
const REACH = 0.8 * LINKS;

export function mount(root, { WasmArmature }) {
  const method = choice(root, "Method", METHODS, chosen(), () => pick());
  const layout = h("div", { class: "main-side" });
  root.append(layout);
  const [left, right] = [layout.appendChild(h("div")), layout.appendChild(h("div"))];
  const view = new View(stage(left, "An arm that reaches for a target that you can drag", "tall"), { orbit: true, yaw: 0.5, pitch: 0.25 });
  legend(left, [["s1", "The arm"], ["shape", "Where it started"], ["s2", "Target, drag it"], ["s3", "Points or joint of this step"]]);
  const steps = player(left, { label: "Step", interval: 0.4, onChange: () => (dirty = true) });
  const say = caption(left);
  const bar = controls(left);
  const kind = bar.select("Arm", [["flat", "Flat, with hinges"], ["space", "In space, with ball joints"]], "flat", () => rebuild());
  const limits = bar.toggle("Limit the hinges to ±63°", false, () => rebuild());
  const chart = lineChart(right, { title: "Distance to the target", x: "Iterations", y: "Distance (m)", log: true, height: 300 });
  const numbers = readouts(right, { left: "Distance left", needed: "Iterations to 1 mm", time: "Time for 20 iterations" });
  let arm = null;
  let target = [1.7, 1.9, 0];
  let frames = [];
  let start = [];
  let curves = null;
  let dirty = true;

  // The hinges of WasmArmature turn about Y, so a flat arm moves in the XZ plane. Show it upright.
  const flat = () => kind.value === "flat";
  const show = (p) => (flat() ? [p[0], -p[2], 0] : p);
  const world = (p) => (flat() ? [p[0], 0, -p[1]] : p);
  const tip = LINKS;

  draggable(view, () => [{ at: target, reach: 60, move: (p) => ((target = p), solve()) }]);

  function rebuild() {
    arm?.free();
    if (flat()) {
      arm = new WasmArmature(LINKS + 1, 0.8);
      if (limits.checked) for (let i = 0; i < LINKS; i++) arm.setAngleLimits(i, -LIMIT, LIMIT);
      const pose = arm.pack();
      arm.unpack(pose.map((_, i) => (i < LINKS ? [0.35, 0.25, 0.2, 0.2, 0.15][i] : 0)));
    } else {
      arm = new WasmArmature(1, 0.8);
      for (let i = 1; i <= LINKS; i++) arm.addSphericalJoint(i - 1, i, 0, 0.8, 0);
    }
    limits.disabled = !flat();
    arm.updateKinematics();
    Object.assign(view, flat() ? { flat: true, fit: [4.3, 3.3], target: [0.9, 0.9, 0] } : { flat: false, fit: [3.6, 3.1], target: [0.3, 1.6, 0] });
    view.resize();
    target = flat() ? [target[0], target[1], 0] : [target[0], target[1], 1.2];
    solve();
  }

  function pick() {
    history.replaceState(null, "", `#${method.value}`);
    steps.restart();
    solve();
  }

  /** Marks the description of the method in the text below. */
  function describe() {
    for (const el of document.querySelectorAll("[data-method]"))
      el.dataset.method === method.value ? el.setAttribute("aria-current", "true") : el.removeAttribute("aria-current");
  }

  addEventListener("hashchange", () => {
    method.value = chosen();
    pick();
  });

  /** Lets a copy of the arm run and returns what it ended up with. */
  function attempt(name, iterations) {
    const copy = arm.clone();
    copy.solve(name, tip, ...world(target), iterations);
    const points = vectors(copy.positions()).map(show);
    copy.free();
    return points;
  }

  const distance = (points) => Math.max(1e-7, length(sub(points[tip], target)));

  function solve() {
    describe();
    start = vectors(arm.positions()).map(show);
    frames = [{ arm: start, text: "The starting pose. Press Play, or drag the orange target." }];
    if (method.value === "fabrik") traceFabrik();
    else if (method.value === "ccd") traceCcd();
    else
      for (let k = 1; k <= 12; k++) {
        const points = attempt(method.value, k);
        frames.push({ arm: points, text: `After iteration ${k}, the tip is ${millimeters(distance(points))} from the target.` });
      }
    curves = METHODS.map(([id, name]) => ({
      id,
      name,
      points: Array.from({ length: MOST + 1 }, (_, k) => [k, distance(k ? attempt(id, k) : start)]),
    }));
    const copy = arm.clone();
    const from = performance.now();
    for (let i = 0; i < 20; i++) {
      copy.unpack(arm.pack());
      copy.updateKinematics();
      copy.solve(method.value, tip, ...world(target), 20);
    }
    const time = (performance.now() - from) / 20;
    copy.free();
    const mine = curves.find((c) => c.id === method.value);
    const needed = mine.points.find((p) => p[1] <= 1e-3);
    numbers.set({
      left: millimeters(mine.points.at(-1)[1]),
      needed: needed ? needed[0] : `more than ${MOST}`,
      time: `${digits(time, 2)} ms`,
    });
    // The chosen method goes last in the legend order of emphasis: one color, the rest in gray.
    chart.update({
      series: curves.map((c) => ({ name: c.name, color: "s1", quiet: c.id !== method.value, points: c.points })),
    });
    steps.setMax(frames.length - 1, frames.length - 1);
    dirty = true;
  }

  function traceFabrik() {
    const copy = arm.clone();
    const flatTrace = copy.traceFabrik(tip, ...world(target), 6);
    copy.free();
    const texts = [
      "Inward: the last point jumps onto the target. Each point before it slides along its link until the length is right again. The root has now left its place.",
      "Outward: the root goes back, and the same is done toward the tip.",
      "The joints turn so that the arm follows the points. If a hinge or a limit cannot do that, the next pass starts from the real arm.",
    ];
    let pose = start;
    for (let i = 0; i < flatTrace.length; ) {
      const [pass, count] = [flatTrace[i], flatTrace[i + 1]];
      const points = Array.from({ length: count }, (_, k) => show([...flatTrace.subarray(i + 3 + 4 * k, i + 6 + 4 * k)]));
      if (pass === 2) pose = points;
      frames.push({ arm: pose, points: pass === 2 ? null : points, text: texts[pass] });
      i += 2 + 4 * count;
    }
  }

  function traceCcd() {
    const copy = arm.clone();
    const size = 1 + 3 * (LINKS + 1);
    const flatTrace = copy.traceCcd(tip, ...world(target), 6);
    copy.free();
    for (let i = 0; i < flatTrace.length; i += size) {
      const joint = flatTrace[i];
      const points = vectors(flatTrace, i + 1, LINKS + 1).map(show);
      frames.push({
        arm: points,
        joint,
        text: `Joint ${joint + 1} turned until the tip was as close to the target as it could get. The dashed line runs from this joint to the target.`,
      });
    }
  }

  function draw() {
    const frame = frames[Math.min(steps.step, frames.length - 1)];
    view.clear();
    if (flat()) {
      view.push(-10, (c) => {
        const [x, y, , k] = view.project([0, 0, 0]);
        c.beginPath();
        c.arc(x, y, REACH * k, 0, 7);
        c.strokeStyle = colors.line;
        c.lineWidth = 1.5;
        c.stroke();
      });
      view.text([0, -REACH, 0], "as far as it can reach", { dy: 18, dx: 0, align: "center", color: colors["ink-2"] });
    } else {
      view.floor(4);
    }
    view.path(start, fade(colors.shape, 0.7), 7, { lift: -2 });
    view.path(frame.arm, colors.s1, 11);
    frame.arm.forEach((p, i) => view.dot(p, i === tip ? 8 : 6, colors.ink, { lift: 1 }));
    if (frame.points) {
      view.path(frame.points, colors.s3, 3, { lift: 3 });
      frame.points.forEach((p) => view.dot(p, 6, colors.s3, { lift: 4 }));
    }
    if (frame.joint != null) {
      view.line(frame.arm[frame.joint], target, colors.s3, 2, { dash: [6, 5], lift: 3 });
      view.dot(frame.arm[frame.joint], 9, colors.s3, { lift: 4 });
    }
    view.dot(target, 10, colors.s2, { lift: 6 });
    if (length(sub(target, [0, 0, 0])) > REACH && flat()) view.text(target, "out of reach", { dx: 14 });
    view.flush();
    say(frame.text);
  }

  rebuild();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
