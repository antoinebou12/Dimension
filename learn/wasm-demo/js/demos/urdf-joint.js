// How the numbers of one joint place its child: the shift, the three turns, and the motion.

import { View, colors, mix } from "../view.js";
import { across, direction, drawFrame, drawTurn, place, up } from "../robot.js";
import { add, clamp, scale } from "../math.js";
import { caption, choice, controls, h, player, stage } from "../ui.js";

const RAD = Math.PI / 180;
const NAMES = ["roll", "pitch", "yaw"];
const ORDERS = [
  ["fixed", "Axes of the parent: roll, pitch, yaw"],
  ["own", "Own axes: yaw, pitch, roll"],
  ["wrong", "Mistake: own axes, but roll first"],
];
const AXES = { x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1], slanted: [0, 1, 1] };
/** The child link: a plate with a nose, so that every turn is visible. It starts at its frame. */
const PLATE = { half: [0.17, 0.07, 0.02], middle: [0.17, 0, 0] };
const BOX = [[0, 1, 2], [1, 2, 0], [2, 0, 1]].flatMap(([n, u, v]) => [1, -1].map((side) => [n, u, v, side]));

const number = (x, places = 2) => String(Number(x.toFixed(places)));

export function mount(root, { urdfJointFrame }) {
  const order = choice(root, "Order of the turns", ORDERS, "fixed", () => (view.dirty = true));
  const view = new View(stage(root, "The frame of the parent, and the frame of the child on its way to its place", "tall"), { target: [0.22, 0.24, 0], fit: [0.62, 0.44], yaw: -0.62, pitch: 0.42 });
  view.canvas.classList.add("grab");
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 1.8, onChange: () => (view.dirty = true) });
  const xml = h("p", { class: "written joint-xml" });
  root.append(xml);
  const bar = controls(root);
  const slider = (label, min, max, step, value, format) => bar.slider(label, { min, max, step, value, format }, () => (view.dirty = true));
  const meters = (v) => `${v} m`.replace("-", "−");
  const degrees = (v) => `${v}°`.replace("-", "−");
  const shift = [["x", 0.35], ["y", 0.1], ["z", 0.25]].map(([name, value]) => slider(name, -0.4, 0.5, 0.05, value, meters));
  const turns = [["Roll", 60], ["Pitch", 30], ["Yaw", 50]].map(([name, value]) => slider(name, -180, 180, 5, value, degrees));
  const kind = bar.select("Type of the joint", [["revolute", "revolute"], ["prismatic", "prismatic"]], "revolute", () => (view.dirty = true));
  const axis = bar.select("Axis of the joint", [["x", "1 0 0"], ["y", "0 1 0"], ["z", "0 0 1"], ["slanted", "0 1 1"]], "z", () => (view.dirty = true));
  const motion = slider("Position of the joint", -100, 100, 1, 60, (v) => `${v}%`.replace("-", "−"));

  /** The steps so far. It follows the player slowly, so that the motion is visible. */
  let progress = 0;

  const frame = (at, how = order.value) => urdfJointFrame(
    Float64Array.from(shift, (s) => s.value), Float64Array.from(turns, (s) => s.value * RAD), Float64Array.from(AXES[axis.value]),
    kind.value === "prismatic", kind.value === "prismatic" ? 0.0025 * motion.value : 1.5 * RAD * motion.value, at, how);

  function plate(pose, color, alpha) {
    for (const [n, u, v, side] of BOX) {
      const corner = (a, b) => {
        const p = [...PLATE.middle];
        p[n] += side * PLATE.half[n];
        p[u] += side * a * PLATE.half[u];
        p[v] += b * PLATE.half[v];
        return up(place(pose, p));
      };
      const normal = [0, 0, 0];
      normal[n] = side;
      const fill = view.shade(color, up(direction(pose, normal)));
      view.polygon([corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)], {
        fill: mix(colors.stage, fill, alpha), stroke: mix(colors.stage, fill, 0.5 * alpha), cull: true,
      });
    }
    // The nose shows which side is up.
    view.ball(up(place(pose, [0.29, 0, 0.04])), 0.022, mix(colors.stage, color, alpha));
  }

  /** What each step does, in words. */
  function sentence(step) {
    if (step === 0) return "The child starts in the frame of its parent. Its three axes are x in red, y in green and z in blue.";
    if (step === 1) return `xyz moves the child by ${shift.map((s) => meters(s.value)).join(", ")} along the axes of the parent.`;
    if (step === 5) {
      if (kind.value === "prismatic") return `Now the joint moves. It slides the child along the dashed axis by ${number(2.5 * motion.value, 0)} mm. The motor changes only this number. Everything before is fixed in the file.`.replace("-", "−");
      return `Now the joint moves. It turns the child around the dashed axis by ${degrees(number(1.5 * motion.value, 0))}. The motor changes only this number. Everything before is fixed in the file.`;
    }
    const which = order.value === "own" ? 4 - step : step - 2;
    const [name, letter] = [NAMES[which], "xyz"[which]];
    const by = degrees(turns[which].value);
    if (order.value === "fixed") return `${name} turns the child by ${by} around the ${letter} axis of the parent. This axis stands still.`;
    const end = order.value === "wrong" && step === 4 ? " The gray plate is where the file wants it. The same numbers in another order lead to another place." : "";
    return `${name} turns the child by ${by} around its own ${letter} axis, which has turned along with it.${end}`;
  }

  /** The lines of the file, with the number of this step marked. */
  function write(step) {
    const which = step < 2 || step > 4 ? -1 : order.value === "own" ? 4 - step : step - 2;
    const mark = (on, text) => (on ? h("mark", {}, text) : text);
    const rpy = turns.flatMap((s, i) => [i ? " " : "", mark(i === which, number(s.value * RAD, 3))]);
    xml.replaceChildren(
      `<joint name="demo" type="${kind.value}">\n  <parent link="base"/>\n  <child link="plate"/>\n  <origin xyz="`,
      mark(step === 1, shift.map((s) => number(s.value)).join(" ")), '" rpy="', ...rpy, '"/>\n  ',
      mark(step === 5, `<axis xyz="${AXES[axis.value].join(" ")}"/>`),
      `\n  <limit lower="${kind.value === "prismatic" ? "-0.25" : "-2.618"}" upper="${kind.value === "prismatic" ? "0.25" : "2.618"}" effort="5" velocity="1"/>\n</joint>`);
  }

  function draw() {
    const step = Math.ceil(progress - 1e-9);
    const flat = Array.from(frame(progress));
    const [pose, turn] = [flat.slice(0, 12), flat.slice(12)];
    const parent = [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1];
    view.clear();
    view.floor(0.6, 0.1);
    drawFrame(view, parent, 0.2, { names: true, alpha: 0.75, width: 2, lift: -5 });
    view.text(up([0, 0, 0]), "parent", { dx: -10, dy: 18, align: "right", color: colors.muted });
    // The way of the shift.
    const at = pose.slice(0, 3);
    if (progress > 0) {
      const [x, y] = at;
      view.path([[0, 0, 0], [x, 0, 0], [x, y, 0], at].map(up), colors.muted, 1.5, { dash: [4, 5], lift: -10 });
    }
    if (order.value === "wrong" && progress > 3.5) plate(Array.from(frame(Math.max(4, progress), "fixed")).slice(0, 12), colors.shape, 0.45);
    plate(pose, colors.s2, 1);
    drawFrame(view, pose, 0.2, { names: true, lift: 30 });
    if (step >= 2 && Math.hypot(...turn) > 0.5) {
      const reach = scale(turn, 0.33);
      // An axis of the parent goes through the origin of the child.
      view.line(up(add(at, scale(reach, -1))), up(add(at, reach)), colors.ink, 1.5, { dash: [6, 5], lift: 25 });
      const value = step === 5 ? (kind.value === "prismatic" ? 0 : 1.5 * motion.value) : turns[order.value === "own" ? 4 - step : step - 2].value;
      const done = value * RAD * clamp(progress - step + 1, 0, 1);
      if (Math.abs(done) > 0.05) drawTurn(view, add(at, scale(turn, 0.24)), turn, 0.07, across(turn), done, colors.ink, { width: 2.5, lift: 40 });
    }
    view.flush();
    say(sentence(step));
    write(step);
  }

  steps.setMax(5);
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (progress !== steps.step) {
        const change = steps.step - progress;
        // Back is quick, and forward takes a second.
        progress = change < 0 ? steps.step : Math.min(steps.step, progress + dt * Math.max(1, change));
        view.dirty = true;
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
