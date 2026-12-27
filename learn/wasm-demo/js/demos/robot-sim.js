// The loop inside of a simulator, one part at a time, with the numbers of all joints.

import { View, colors } from "../view.js";
import { RobotPainter, across, direction, drawTurn, poseList, up } from "../robot.js";
import { groups } from "../fields.js";
import { caption, choice, controls, h, readouts } from "../ui.js";

const JOINTS = ["waist", "shoulder", "elbow"];
/** Largest torque of each motor, as in the file. */
const STRENGTH = [15, 30, 15];
const DEG = 180 / Math.PI;
/** Rows of the table: the part of the loop, the name, and which list of the step it shows. */
const ROWS = [
  [0, "Sensors: angle", 0, "°"], [0, "Sensors: speed", 1, "°/s"],
  [1, "Controller: spring", 2, "N·m"], [1, "Controller: against the weight", 3, "N·m"],
  [2, "Motor: torque", 4, "N·m"],
  [3, "Friction and damping", 5, "N·m"], [3, "Acceleration", 6, "°/s²"],
  [4, "New speed", 7, "°/s"],
  [5, "New angle", 8, "°"],
];
const POSES = [[40, 45, 60], [-40, 70, -20]];

const signed = (text) => String(text).replace("-", "−");
const round = (x, places) => signed((Math.abs(x) < 0.5 * 10 ** -places ? 0 : x).toFixed(places));

export function mount(root, { ArmLoop, UrdfText, urdfExample }) {
  const speed = choice(root, "Speed", [["part", "One part for each click"], ["slow", "Slow motion"], ["real", "Real time"]], "real", () => (part = 5));
  const [left, right] = [h("div", {}), h("div", {})];
  root.append(h("div", { class: "pair loop-pair" }, left, right));
  const canvas = h("canvas", { class: "stage grab", role: "img", "aria-label": "The arm. The faint arm shows where the controller wants it, and the round arrows show the torques of the motors." });
  left.append(canvas);
  const view = new View(canvas, { target: up([0.12, 0, 0.48]), fit: [0.62, 0.56], yaw: -0.15, pitch: 0.28 });
  const cells = ROWS.map(() => JOINTS.map(() => h("td", {})));
  const rows = ROWS.map(([, name, , unit], i) => h("tr", {}, h("th", { scope: "row" }, name, h("span", {}, ` ${unit}`)), ...cells[i]));
  right.append(h("table", { class: "rows numbers loop-table" },
    h("thead", {}, h("tr", {}, h("th", {}, "Part of the loop"), ...JOINTS.map((name) => h("th", { scope: "col" }, name)))), h("tbody", {}, ...rows)));
  const say = caption(root);
  const bar = controls(root);
  bar.button("Next part", () => next(1));
  bar.button("Next step", () => next(6));
  bar.button("Start again", () => restart());
  const goals = controls(root);
  const wanted = JOINTS.map((name, i) => goals.slider(`Goal of the ${name}`, { min: [-165, -100, -135][i], max: [165, 100, 135][i], value: POSES[0][i], format: (v) => signed(`${v}°`) }, () => {
    shuttle.checked = false;
    aim();
  }));
  const shuttle = goals.toggle("New goal every 2 seconds", true);
  const more = controls(root);
  const dt = more.select("Length of a step", [["0.0005", "0.5 ms"], ["0.002", "2 ms"], ["0.01", "10 ms"], ["0.02", "20 ms"], ["0.03", "30 ms"]], "0.002", () => tune());
  /** Seconds of one step. */
  const seconds = () => Number(dt.value);
  const stiffness = more.slider("Stiffness", { min: 0, max: 200, step: 5, value: 80, format: (v) => `${v} N·m/rad` }, () => tune());
  const damping = more.slider("Damping", { min: 0, max: 20, step: 0.5, value: 8, format: (v) => `${v} N·m·s/rad` }, () => tune());
  const helped = more.toggle("Motors hold the weight of the arm", true, () => tune());
  const ledger = readouts(root, { given: "Work of the motors", change: "Now in motion and height", heat: "Turned into heat", missing: "From nowhere" });

  root.append(h("p", { class: "note" }, "Where the energy went since the start. When a motor brakes, its work counts as negative. The last number should stay close to 0."));

  const text = new UrdfText(urdfExample("arm"));
  const painter = new RobotPainter(text.forms(false));
  const axes = groups(text.axes(), 3);
  let arm = null;
  let step = [];
  let part = 5;
  let count = 0;
  let elapsed = 0;
  let clock = 0;
  let goal = 0;
  let table = 0;

  function restart() {
    arm?.free();
    arm = new ArmLoop();
    count = elapsed = clock = goal = 0;
    if (shuttle.checked) wanted.forEach((slider, i) => (slider.value = POSES[0][i]));
    tune();
    aim();
    // The first picture shows the arm on its way.
    for (let i = 0; i < 0.12 / seconds(); i++) advance();
    part = 5;
    view.dirty = true;
  }

  function tune() {
    arm.setLoop(stiffness.value, damping.value, seconds(), helped.checked);
  }

  const aim = () => arm.setWanted(Float64Array.from(wanted, ({ value }) => value / DEG));

  function advance() {
    step = groups(arm.step(), 3);
    count++;
    elapsed += seconds();
    const now = Math.floor(elapsed / 2);
    if (shuttle.checked && now !== goal) {
      goal = now;
      wanted.forEach((slider, i) => (slider.value = POSES[goal % 2][i]));
      aim();
    }
  }

  function next(parts) {
    speed.value = "part";
    for (let i = 0; i < parts; i++) {
      part = (part + 1) % 6;
      if (part === 0) advance();
    }
    view.dirty = true;
  }

  /** What the current part does, with the numbers of the shoulder. */
  function sentence() {
    if (speed.value !== "part") return "The table shows the numbers of the last step. Stop at any time with “Next part” and go through the loop.";
    const [q, v, spring, help, torque, against, a, newV, newQ] = step.map((list) => list[1]);
    return [
      `Step ${count}. The sensors read the angle and the speed of each joint. The shoulder is at ${round(q * DEG, 1)}°.`,
      `The controller works like a spring. The shoulder should be at ${signed(wanted[1].value)}°, so the spring pulls with stiffness · error − damping · speed = ${round(spring, 1)} N·m.${helped.checked ? ` To hold the weight of the arm, it adds ${round(help, 1)} N·m.` : ""}`,
      Math.abs(spring + help - torque) < 1e-9 ? `The motor of the shoulder can give up to ${STRENGTH[1]} N·m, so it gives what the controller asks for: ${round(torque, 1)} N·m.` : `The controller asks the shoulder for ${round(spring + help, 1)} N·m, but the motor can only give ${round(torque, 1)} N·m now.`,
      `This is the hard part, forward dynamics: which acceleration follows from all torques, the weight and the motion so far? For the shoulder, it is ${round(a * DEG, 0)}°/s². Friction and damping take ${round(Math.abs(against), 1)} N·m.`,
      `New speed = speed + acceleration · time = ${round(v * DEG, 1)} + ${round(a * DEG, 0)} · ${seconds()} = ${round(newV * DEG, 1)}°/s.`,
      `New angle = angle + new speed · time = ${round(q * DEG, 2)} + ${round(newV * DEG, 1)} · ${seconds()} = ${round(newQ * DEG, 2)}°. Now the loop starts again.`,
    ][part];
  }

  function write() {
    const single = speed.value === "part";
    ROWS.forEach(([own, , list, unit], i) => {
      if (single && own === part) rows[i].setAttribute("aria-current", "true");
      else rows[i].removeAttribute("aria-current");
      cells[i].forEach((cell, joint) => {
        const value = step[list][joint] * (unit.startsWith("°") ? DEG : 1);
        cell.textContent = single && own > part ? "·" : round(value, unit === "°/s²" ? 0 : unit === "°" ? 2 : 1);
      });
    });
    const [given, change, heat, missing] = arm.ledger();
    const joules = (x) => `${round(x, 2)} J`;
    ledger.set({ given: joules(given), change: joules(change), heat: joules(heat), missing: joules(missing) });
    say(sentence());
  }

  function draw() {
    view.clear();
    view.floor(0.75, 0.25);
    // The new angles belong to the last part of the loop.
    const angles = speed.value === "part" && part < 5 ? step[0] : step[8];
    const poses = poseList(text.poses(Float64Array.from(angles)));
    painter.draw(view, poseList(text.poses(Float64Array.from(wanted, ({ value }) => value / DEG))), { alpha: 0.16, tint: () => colors.s1 });
    painter.draw(view, poses);
    JOINTS.forEach((_, i) => {
      const pose = poses[i + 1];
      const axis = direction(pose, axes[i]);
      const share = step[4][i] / STRENGTH[i];
      // A very small torque would only be a dot.
      if (Math.abs(share) > 0.02) drawTurn(view, pose.slice(0, 3), axis, [0.17, 0.15, 0.13][i], across(axis), Math.sign(share) * (0.5 + 4.3 * Math.abs(share)), colors.s2, { width: 4, lift: 1e3 });
    });
    view.flush();
  }

  restart();
  return {
    redraw: draw,
    frame(time) {
      if (speed.value !== "part") {
        clock += speed.value === "real" ? time : time / 25;
        // A very long pause of the page is not made up for.
        clock = Math.min(clock, 0.1);
        while (clock >= seconds()) {
          clock -= seconds();
          advance();
        }
        view.dirty = true;
        table -= time;
      }
      if (!view.dirty) return;
      draw();
      // Numbers that change 60 times per second cannot be read.
      if (speed.value === "part" || table <= 0) {
        write();
        table = 0.15;
      }
      view.dirty = false;
    },
  };
}
