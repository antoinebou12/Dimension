// From the angles of the joints to the pose of the hand, in two ways that lead to the same place.

import { drawArm, partsOf, rowsOf } from "../arm-parts.js";
import { poseList, direction, drawFrame, up } from "../robot.js";
import { caption, choice, controls, digits, h, legend, player, readouts, stage } from "../ui.js";
import { View, colors, fade, mix } from "../view.js";
import { mulAdd } from "../math.js";

const DEG = 180 / Math.PI;

const ARMS = {
  scara: { name: "SCARA, puts parts on a table", start: [0.7, -1.1, 0.12, 0.9], target: [0.25, 0.25, 0], fit: [0.62, 0.47], size: 0.04 },
  puma: { name: "Puma 560, a classic", start: [0.5, 0.9, -2.6, 0.7, 0.8, 0.4], target: [0.12, 0.2, 0], fit: [0.85, 0.62], size: 0.05 },
  ur5: { name: "UR5", start: [0.4, -1.2, 1.3, -1.2, -1.4, 0.5], target: [-0.15, 0.3, 0], fit: [0.85, 0.62], size: 0.045 },
  flat: { name: "Flat, two hinges", start: [0.6, 0.9], target: [0.3, 0.02, -0.25], fit: [0.75, 0.5], size: 0.045 },
};

const degrees = (v) => `${digits(v * DEG, 3)}°`;
const meters = (v) => `${digits(v, 3)} m`;

export function mount(root, { SerialArm }) {
  const method = choice(root, "Method", [["dh", "Frame by frame"], ["screws", "Around fixed axes"]], "dh", () => rebuild());
  const side = root.appendChild(h("div", { class: "main-side" }));
  const left = side.appendChild(h("div"));
  const right = side.appendChild(h("div"));
  const view = new View(stage(left, "A robot arm with the frames or the axes of its joints", "tall"), { yaw: 0.55, pitch: 0.32 });
  const steps = player(left, { label: "Joint", interval: 1.6, onChange: () => ((phase = 0), (dirty = true)) });
  const say = caption(left);
  const keys = [0, 1].map(() => left.appendChild(h("div")));
  legend(keys[0], [["low", "x axis"], ["s3", "y axis"], ["s1", "z axis, here the joint turns"]]);
  legend(keys[1], [["s2", "Axis of the joint that moves"], ["muted", "The arm with all joints at 0"]]);

  const top = controls(right);
  const kind = top.select("Arm", Object.entries(ARMS).map(([id, { name }]) => [id, name]), "scara", () => load());
  const sliders = right.appendChild(h("div"));
  const table = right.appendChild(h("div", { class: "wide-scroll" }));
  const result = readouts(right, { hand: "Hand", difference: "Difference between both ways" });

  let arm = null;
  let rows = [];
  let positions = [];
  let shown = [];
  let lines = [];
  let phase = 4;
  let dirty = true;

  function load() {
    arm?.free();
    arm = new SerialArm(kind.value);
    rows = rowsOf(arm);
    positions = ARMS[kind.value].start.map((at, i) => (rows[i].slides ? at : Math.round(at * DEG) / DEG));
    sliders.replaceChildren();
    const bar = controls(sliders);
    bar.row.classList.add("joint-sliders");
    rows.forEach((row, i) => bar.slider(`Joint ${i + 1}`, row.slides
      ? { min: row.low, max: row.high, step: 0.01, value: positions[i], format: meters }
      : { min: Math.round(row.low * DEG), max: Math.round(row.high * DEG), value: Math.round(positions[i] * DEG), format: (v) => `${v}°` },
    (v) => {
      positions[i] = row.slides ? v : v / DEG;
      phase = 4;
      dirty = true;
      write();
    }));
    const { target, fit } = ARMS[kind.value];
    Object.assign(view, { target, fit });
    if (kind.value === "flat") Object.assign(view, { yaw: 0, pitch: 1.2 });
    else Object.assign(view, { yaw: 0.55, pitch: 0.32 });
    view.resize();
    rebuild();
  }

  function rebuild() {
    const dh = method.value === "dh";
    keys[0].hidden = !dh;
    keys[1].hidden = dh;
    const heads = dh ? ["Joint", "θ", "d", "a", "α"] : ["Joint", "Axis", "Speed at the base"];
    lines = rows.map((_, i) => h("tr", {}, h("th", { scope: "row" }, String(i + 1)), ...heads.slice(1).map(() => h("td"))));
    table.replaceChildren(h("table", { class: "rows numbers" }, h("thead", {}, h("tr", {}, ...heads.map((head) => h("th", { scope: "col" }, head)))), h("tbody", {}, ...lines)));
    shown = dh ? [...positions] : positions.map(() => 0);
    phase = 0;
    write();
    steps.restart();
    steps.setMax(rows.length);
    dirty = true;
  }

  function write() {
    const dh = method.value === "dh";
    const screws = arm.screws();
    lines.forEach((line, i) => {
      const { theta, d, a, alpha, slides } = rows[i];
      const cells = dh
        ? [degrees(theta + (slides ? 0 : positions[i])), meters(d + (slides ? positions[i] : 0)), meters(a), degrees(alpha)]
        : [0, 3].map((k) => [...screws.subarray(6 * i + k, 6 * i + k + 3)].map((v) => digits(Math.abs(v) < 1e-9 ? 0 : v, 3)).join(", "));
      cells.forEach((text, k) => (line.children[k + 1].textContent = text));
    });
    const hand = poseList(arm.frames(positions)).at(-1);
    const other = arm.handByScrews(positions);
    const difference = Math.max(...hand.map((v, i) => Math.abs(v - other[i])));
    result.set({
      hand: `${hand.slice(0, 3).map((v) => (Math.abs(v) < 5e-4 ? 0 : v).toFixed(3).replace("-", "−")).join(", ")} m`,
      difference: difference === 0 ? "0" : digits(difference, 1),
    });
  }

  function words() {
    const { step } = steps;
    const n = rows.length;
    if (method.value === "dh") {
      if (step === 0) return "Start with the frame of the base. For each joint, four moves lead to the next frame.";
      const { theta, d, a, alpha, slides } = rows[step - 1];
      const [turn, shift] = slides ? [theta, d + positions[step - 1]] : [theta + positions[step - 1], d];
      const moves = [
        [turn, `turn by ${degrees(turn)} around z`], [shift, `go ${meters(shift)} along z`],
        [a, `go ${meters(a)} along the new x`], [alpha, `turn by ${degrees(alpha)} around x`],
      ].filter(([size]) => Math.abs(size) > 1e-6).map(([, text]) => text);
      const last = moves.length > 1 ? ` and ${moves.pop()}` : "";
      return `Joint ${step}: ${moves.join(", ") || "nothing to do"}${last}.${step === n ? " This frame is the hand." : ""}`;
    }
    if (step === 0) return "All joints are at 0. The table has the axis of each joint in this pose, and it never changes.";
    const joint = n - step;
    const { slides } = rows[joint];
    const move = slides ? `slides by ${meters(positions[joint])}` : `turns by ${degrees(positions[joint])}`;
    return `Joint ${joint + 1} ${move} and takes everything behind it along. ${joint ? "The joints before it have not moved, so their axes are still where the table says." : "Now the arm has its pose."}`;
  }

  function drawDh() {
    const { size, fit } = ARMS[kind.value];
    const { step } = steps;
    const frames = poseList(arm.frames(positions));
    const parts = partsOf(frames, rows, positions);
    drawArm(view, parts, colors.shape, { size, alpha: 0.3 });
    const done = partsOf(frames, rows, positions, phase >= 4 ? step : Math.max(0, step - 1));
    drawArm(view, done, mix(colors.shape, colors.ink, 0.12), { size });
    const arrow = 0.2 * fit[1] + 0.05;
    for (let i = 0; i < (step ? step : 1); i++)
      drawFrame(view, frames[i], arrow, { alpha: i === step - 1 || !step ? 1 : 0.45, width: 2.5, lift: 1 });
    if (step) drawFrame(view, [...arm.partly(positions, step - 1, phase)], 1.25 * arrow, { names: true, width: 4, lift: 2 });
    else view.text(up(frames[0]), "Base", { dy: 22 });
  }

  function drawScrews() {
    const { size, fit } = ARMS[kind.value];
    const home = poseList(arm.frames([]));
    const frames = poseList(arm.frames(shown));
    drawArm(view, partsOf(home, rows, []), colors.muted, { size, alpha: 0.2 });
    const joint = rows.length - steps.step;
    const tint = (i) => (i === 2 * joint || i === 2 * joint + 1 ? colors.s2 : undefined);
    const parts = partsOf(frames, rows, shown);
    parts.joints.forEach((part, i) => {
      if (i === joint && steps.step) part.color = colors.s2;
    });
    drawArm(view, parts, mix(colors.shape, colors.ink, 0.12), { size, tint: steps.step ? tint : undefined });
    home.slice(0, -1).forEach((frame, i) => {
      const axis = direction(frame, [0, 0, 1]);
      const now = i === joint && steps.step > 0;
      const reach = now ? 0.75 * fit[1] : 0.3 * fit[1];
      // Joints that have moved already carry their axes along, and the table does not need them again.
      if (i > joint) return;
      const color = now ? colors.s2 : fade(colors.muted, 0.8);
      view.line(up(mulAdd(frame, axis, -reach)), up(mulAdd(frame, axis, reach)), color, now ? 2.5 : 1.2, { dash: [7, 6], lift: now ? 3 : 0 });
    });
    drawFrame(view, frames.at(-1), 0.2 * fit[1] + 0.05, { width: 3, lift: 2 });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (phase < 4) {
        phase = Math.min(4, phase + 4 * dt);
        dirty = true;
      }
      if (method.value === "screws") {
        const joint = rows.length - steps.step;
        shown.forEach((at, i) => {
          const goal = i >= joint ? positions[i] : 0;
          if (Math.abs(goal - at) < 1e-4) shown[i] = goal;
          else {
            shown[i] = at + (goal - at) * Math.min(1, 7 * dt);
            dirty = true;
          }
        });
      }
      if (!dirty && !view.dirty) return;
      view.clear();
      view.floor(1, 0.25);
      method.value === "dh" ? drawDh() : drawScrews();
      view.flush();
      lines.forEach((line, i) => {
        const current = steps.step > 0 && i === (method.value === "dh" ? steps.step - 1 : rows.length - steps.step);
        current ? line.setAttribute("aria-current", "true") : line.removeAttribute("aria-current");
      });
      say(words());
      dirty = false;
      view.dirty = false;
    },
  };
}
