// A field for URDF with line numbers and marked lines, and next to it the robot that it describes.

import { View, colors, mix } from "./view.js";
import { RobotPainter, across, direction, drawFrame, drawTurn, poseList, up } from "./robot.js";
import { add, scale } from "./math.js";
import { groups } from "./fields.js";
import { controls, digits, h } from "./ui.js";

const KINDS = ["fixed", "revolute", "continuous", "prismatic"];
const [FIXED, CONTINUOUS, PRISMATIC] = [0, 2, 3];
/** Height of a line of the field in rem. The style sheet has the same number. */
const LINE = 1.25;

let fields = 0;

/** The field alone. `mark` colors lines, and `show` scrolls to one. */
function textField(root, label, onInput) {
  const id = `xml${++fields}`;
  const numbers = h("div", { class: "xml-numbers", "aria-hidden": "true" });
  const marks = h("div", { class: "xml-marks", "aria-hidden": "true" });
  const area = h("textarea", { id, spellcheck: "false", autocapitalize: "off", autocomplete: "off", wrap: "off" });
  const back = h("div", { class: "xml-back", "aria-hidden": "true" }, numbers, marks);
  root.append(h("label", { for: id, class: "xml-label" }, label), h("div", { class: "xml-field" }, back, area));
  const follow = () => (back.style.transform = `translateY(${-area.scrollTop}px)`);
  const count = () => {
    const lines = area.value.split("\n").length;
    if (numbers.childElementCount !== lines) numbers.replaceChildren(...Array.from({ length: lines }, (_, i) => h("i", {}, String(i + 1))));
  };
  area.addEventListener("scroll", follow);
  area.addEventListener("input", () => {
    count();
    onInput();
  });
  return {
    area,
    get value() {
      return area.value;
    },
    set value(text) {
      area.value = text;
      count();
      follow();
    },
    /** Takes pairs of a line and a class: `wrong`, `odd` or `new`. */
    mark(lines) {
      marks.replaceChildren(...lines.map(([line, kind]) => h("i", { class: kind, style: `top: ${LINE * (line - 1)}rem` })));
    },
    /** Scrolls so that the line is in the upper part. */
    show(line) {
      const one = parseFloat(getComputedStyle(area).lineHeight);
      area.scrollTop = Math.max(0, (line - 1) * one - 0.3 * area.clientHeight);
      area.scrollLeft = 0;
      follow();
    },
    select(line) {
      const lines = area.value.split("\n");
      const from = lines.slice(0, line - 1).reduce((sum, text) => sum + text.length + 1, 0);
      area.focus({ preventScroll: true });
      area.setSelectionRange(from, from + (lines[line - 1] ?? "").length);
      this.show(line);
    },
  };
}

/** What the slider of a joint shows. */
const position = (kind) => (value) => (kind === PRISMATIC ? `${value} mm` : `${value}°`).replace("-", "−");

/**
 * The field, the picture, a slider for each joint, the problems and the tree of parts.
 *
 * `load(text, options)` replaces the text. `onRead` is called after each reading.
 */
export function robotEditor(root, { UrdfText }, { label, picture, onRead } = {}) {
  const [left, right] = [h("div", {}), h("div", {})];
  root.append(h("div", { class: "pair xml-pair" }, left, right));
  const field = textField(left, label, () => read());
  const problems = h("ul", { class: "xml-problems", "aria-live": "polite" });
  left.append(problems);
  const canvas = h("canvas", { class: "stage xml-stage grab", role: "img", "aria-label": picture });
  right.append(canvas);
  const view = new View(canvas, { yaw: -0.6, pitch: 0.3 });
  const sliders = controls(right);
  sliders.row.classList.add("joint-sliders");
  const tree = h("div", { class: "robot-tree" });
  const show = { collision: false, frames: false, masses: false };

  let robot = null;
  let fine = false;
  let marked = [];
  /** Positions of some joints after a new text, by name. All others start at 0. */
  let start = {};
  /** The joint under the pointer or with the keyboard focus. */
  let active = -1;

  /** Reads the text again. The robot of the last good text stays in the picture. */
  function read(reset = false) {
    const text = new UrdfText(field.value);
    const [lines, texts] = [[...text.problemLines()], text.problemTexts()];
    fine = text.fine;
    problems.replaceChildren(...lines.map((line, i) =>
      h("li", { class: fine ? "odd" : "wrong" },
        h("button", { type: "button", onclick: () => field.select(line) }, `Line ${line}`), ` ${texts[i]}`)));
    if (!lines.length) problems.append(h("li", {}, "No mistakes found."));
    field.mark([...marked.map((line) => [line, "new"]), ...lines.map((line) => [line, fine ? "odd" : "wrong"])]);
    if (fine) take(text, reset);
    else text.free();
    view.dirty = true;
    onRead?.({ fine, lines, texts });
    return lines;
  }

  function take(text, reset) {
    const before = new Map(reset || !robot ? Object.entries(start) : robot.joints.map(({ name, value }) => [name, value]));
    robot?.text.free();
    const [names, numbers] = [text.jointNames(), groups(text.jointNumbers(), 6)];
    const axes = groups(text.axes(), 3);
    const joints = names.map((name, i) => {
      const [kind, parent, child, lower, upper, line] = numbers[i];
      const clamped = Math.min(upper, Math.max(lower, before.get(name) ?? 0));
      return { name, kind, parent, child, lower, upper, line, axis: axes[i], value: kind === FIXED ? 0 : clamped };
    });
    const [links, linkLines] = [text.linkNames(), text.linkLines()];
    robot = {
      text, joints, links, linkLines, root: text.root(),
      seen: new RobotPainter(text.forms(false)), solid: new RobotPainter(text.forms(true)),
      masses: groups(text.masses(), 4),
    };
    buildSliders();
    buildTree();
    if (reset) lookAt();
  }

  function buildSliders() {
    const moving = robot.joints.filter(({ kind }) => kind !== FIXED);
    // While somebody types, the same sliders stay.
    const key = JSON.stringify(moving.map(({ name, kind, lower, upper }) => [name, kind, lower, upper]));
    if (sliders.key === key) {
      moving.forEach((joint, i) => {
        sliders.all[i].joint = joint;
        sliders.all[i].show();
      });
      return;
    }
    sliders.key = key;
    sliders.row.replaceChildren();
    sliders.all = moving.map((joint) => {
      const { name, kind, lower, upper } = joint;
      const factor = kind === PRISMATIC ? 1000 : 180 / Math.PI;
      const entry = { joint };
      const [min, max] = kind === CONTINUOUS ? [-180, 180] : [Math.round(factor * lower), Math.round(factor * upper)];
      const slider = sliders.slider(name || "no name", { min, max, step: 1, value: Math.round(factor * joint.value), format: position(kind) }, (value) => {
        entry.joint.value = Math.min(entry.joint.upper, Math.max(entry.joint.lower, value / factor));
        view.dirty = true;
      });
      entry.show = () => (slider.value = Math.round(factor * entry.joint.value));
      const { input } = slider;
      const light = (on) => () => {
        active = on ? robot.joints.indexOf(entry.joint) : -1;
        view.dirty = true;
      };
      const box = input.parentElement;
      box.addEventListener("pointerenter", light(true));
      box.addEventListener("pointerleave", light(false));
      input.addEventListener("focus", light(true));
      input.addEventListener("blur", light(false));
      return entry;
    });
    if (!moving.length) sliders.row.append(h("p", { class: "note" }, "This robot has no joint that moves."));
  }

  function buildTree() {
    const rows = [];
    const visit = (link, depth) => {
      const mass = robot.masses[link][0];
      const row = (text, line, note) => h("button", { type: "button", class: "tree-line", onclick: () => field.select(line) }, `${"   ".repeat(depth)}${text}`, h("span", {}, note));
      rows.push(row(robot.links[link], robot.linkLines[link], mass ? `  ${digits(mass)} kg` : "  no mass"));
      for (const joint of robot.joints.filter(({ parent }) => parent === link)) {
        rows.push(h("button", { type: "button", class: "tree-line joint", onclick: () => field.select(joint.line) }, `${"   ".repeat(depth)}└ ${joint.name}`, h("span", {}, `  ${KINDS[joint.kind]}`)));
        visit(joint.child, depth + 1);
      }
    };
    visit(robot.root, 0);
    tree.replaceChildren(...rows);
  }

  const poses = () => poseList(robot.text.poses(Float64Array.from(robot.joints.filter(({ kind }) => kind !== FIXED), ({ value }) => value)));

  /** Moves the eye so that the whole robot fits, with some room for its motion. */
  function lookAt() {
    const all = poses().map((pose) => pose.slice(0, 3));
    for (const { link, faces, middle, radius } of robot.seen.forms) {
      const pose = poses()[link];
      const corners = radius ? [middle.map((v) => v + radius), middle.map((v) => v - radius)] : faces.flat();
      all.push(...corners.map((p) => add(pose.slice(0, 3), direction(pose, p))));
    }
    const [low, high] = [Math.min, Math.max].map((pick) => [0, 1, 2].map((k) => pick(...all.map((p) => p[k]))));
    const wide = Math.max(0.05, high[0] - low[0], high[1] - low[1]);
    const tall = Math.max(0.05, high[2] - low[2]);
    Object.assign(view, { target: up([(low[0] + high[0]) / 2, (low[1] + high[1]) / 2, (low[2] + high[2]) / 2]), fit: [Math.max(0.75 * wide, 0.5 * tall), Math.max(0.5 * wide, 0.68 * tall)] });
    view.ground = { height: Math.min(0, low[2]), size: Math.max(wide, tall) };
    view.resize();
  }

  function draw() {
    view.clear();
    if (robot) {
      const { size, height } = view.ground;
      const step = [0.02, 0.05, 0.1, 0.2, 0.5, 1].find((s) => s >= size / 6) ?? 2;
      view.floor(Math.ceil(size / step) * step, step, height);
      const all = poses();
      const near = robot.joints[active];
      const painter = show.collision ? robot.solid : robot.seen;
      // The robot of an older text looks pale.
      const tint = (color, link) => {
        if (!fine) return mix(color, colors.stage, 0.65);
        return near && link !== near.child ? mix(color, colors.stage, 0.45) : color;
      };
      const see = show.frames || show.masses ? 0.35 : 1;
      if (show.collision) robot.seen.draw(view, all, { alpha: 0.12 });
      painter.draw(view, all, { tint, alpha: show.collision ? 1 : see });
      if (show.frames) all.forEach((pose) => drawFrame(view, pose, 0.13 * size, { width: 2 }));
      if (show.masses) robot.masses.forEach(([mass, ...at], i) => {
        if (mass) view.dot(up(add(all[i].slice(0, 3), direction(all[i], at))), 4 + 5 * Math.cbrt(mass), colors.s2, { lift: 10 });
      });
      if (near && fine) {
        const pose = all[near.child];
        const [at, axis] = [pose.slice(0, 3), direction(pose, near.axis)];
        const reach = 0.16 * size;
        view.line(up(add(at, scale(axis, -reach))), up(add(at, scale(axis, reach))), colors.s2, 2, { dash: [6, 5], lift: 8 });
        if (near.kind === PRISMATIC) view.arrow(up(at), up(scale(axis, reach)), colors.s2, 3.5, 12);
        else drawTurn(view, at, axis, 0.6 * reach, across(axis), 4.4, colors.s2);
        view.text(up(at), near.name, { dx: 12, dy: -12 });
      }
    }
    view.flush();
  }

  return {
    field, view, tree, show, draw,
    /**
     * Replaces the text. `added` are the lines to mark as new. The joints begin at `positions`, or stay
     * where they are with `keep`.
     */
    load(text, { added = [], keep = false, positions = {} } = {}) {
      marked = added;
      start = positions;
      field.value = text;
      const lines = read(!keep);
      field.show(lines[0] ?? added[0] ?? 1);
    },
  };
}
