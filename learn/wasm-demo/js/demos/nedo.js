// The neural optimizer opened up: what it sees, what it computes, and the step it proposes.

import { View, colors, diverging } from "../view.js";
import { barChart, lineChart } from "../chart.js";
import { caption, choice, controls, digits, h, millimeters, player, readouts, stage } from "../ui.js";
import { add, length, scale, vectors } from "../math.js";
import { drawMatrix } from "../matrix.js";
import { POSES, STIFFNESS, enlarge, enlargeSlider, stiffnessSlider } from "../soft.js";

const MOST = 20;
const STAGES = [
  ["inputs", "1. Forces come in", "Each row is one vertex. It has 9 numbers: the force now, the force one iteration ago, and its last movement, in x, y and z. All are divided by their typical size, so units do not matter. The arrows show the forces."],
  ["encoded", "2. Encode", "Two small layers turn the 9 numbers of each vertex into 32 features. No vertex knows about any other yet, so rows look alike only where the inputs were alike."],
  ["mixed", "3. Ask the neighbors", "Each vertex averages the features of its direct neighbors. It also hears from its cluster (the dots joined by lines), and clusters talk to each other twice. News crosses the whole beam in one iteration this way."],
  ["direction", "4. Step out", "The features become a direction for each vertex, between −1 and 1 per axis. One step length per axis is shared by the whole body. The arrows show the resulting movement, enlarged."],
];

export function mount(root, { SoftLab }) {
  const stageSelect = choice(root, "Stage", STAGES.map(([k, name]) => [k, name]), "inputs", () => show());
  const layout = h("div", { class: "main-side" });
  root.append(layout);
  const [left, right] = [layout.appendChild(h("div")), layout.appendChild(h("div"))];
  const view = new View(stage(left, "The beam with the values of the current stage"), { fit: [1.05, 0.75], target: [0.05, 0.1, 0], yaw: 0.45, pitch: 0.25 });
  const heading = h("h3", {}, "");
  right.className = "panel";
  right.append(heading);
  const matrix = stage(right, "Values of all vertices as a color matrix");
  matrix.style.height = "22rem";
  const scaleBar = h("p", { class: "code" }, "");
  right.append(scaleBar);
  const steps = player(root, { label: "Iteration", interval: 0.8, onChange: () => show() });
  const bar = controls(root);
  bar.button("Next stage", () => {
    const i = STAGES.findIndex(([k]) => k === stageSelect.value);
    if (i === STAGES.length - 1) steps.go(steps.step + 1);
    stageSelect.value = STAGES[(i + 1) % STAGES.length][0];
    show();
  });
  const pose = bar.select("Start", POSES, "twist", () => solve());
  const stiffness = stiffnessSlider(bar, () => solve());
  const larger = enlargeSlider(bar, () => show());
  const say = caption(root);
  const charts = h("div", { class: "pair" });
  root.append(charts);
  const [cellA, cellB] = [charts.appendChild(h("div")), charts.appendChild(h("div"))];
  const residual = lineChart(cellA, { title: "Force left", x: "Iteration", y: "Residual (start = 1)", log: true });
  const lengths = barChart(cellB, { title: "Step length chosen by the network", format: (v) => millimeters(v / 1000) });
  const numbers = readouts(cellB, { left: "Force left", moved: "Largest movement", rejected: "Guesses replaced by VBD" });
  let frames = null;
  let surface = null;
  let clusters = null;

  function solve() {
    const lab = new SoftLab("neural", STIFFNESS[stiffness.value], 1 / 60, pose.value);
    surface ??= lab.surface();
    clusters ??= lab.clusters();
    const start = lab.residual();
    frames = [];
    for (let k = 0; k <= MOST; k++) {
      const values = lab.neural();
      frames.push({
        x: vectors(lab.positions()),
        force: vectors(lab.forces()),
        residual: lab.residual() / start,
        inputs: values.inputs,
        encoded: values.encoded,
        mixed: values.mixed,
        direction: values.direction,
        step: values.stepLength,
        rejected: lab.rejected,
      });
      values.free();
      lab.iterate(1);
    }
    lab.free();
    steps.setMax(MOST, steps.step);
  }

  function show() {
    if (!frames) return;
    const frame = frames[steps.step];
    const [key, name, text] = STAGES.find(([k]) => k === stageSelect.value);
    heading.textContent = name;
    say(key === "inputs" && steps.step === 0 ? `${text} Six columns are still zero, because there is no last iteration yet.` : text);
    const columns = { inputs: 9, encoded: 32, mixed: 32, direction: 3 }[key];
    const strongest = drawMatrix(matrix, frame[key], columns);
    scaleBar.textContent = `${frame.x.length} vertices × ${columns} values. Red is negative, gray is zero, blue is positive. The strongest color means ${digits(strongest, 2)}.`;
    const x = enlarge(frames[0].x, frame.x, larger.value);

    view.clear();
    const strength = (i) => {
      let sum = 0;
      for (let k = 0; k < columns; k++) sum += frame[key][i * columns + k] ** 2;
      return Math.sqrt(sum / columns);
    };
    const power = x.map((_, i) => strength(i));
    const top = Math.max(...power, 1e-9);
    view.mesh(x, surface, colors.shape, {
      colorOf: (t) => diverging((0.85 * (power[surface[3 * t]] + power[surface[3 * t + 1]] + power[surface[3 * t + 2]])) / (3 * top)),
    });
    if (key === "inputs") {
      const most = Math.max(...frame.force.map(length), 1e-12);
      x.forEach((p, i) => view.arrow(p, scale(frame.force[i], 0.32 / most), colors.ink, 1.6, 2));
    }
    if (key === "mixed") {
      const groups = Map.groupBy ? Map.groupBy(x.keys(), (i) => clusters[i]) : group(x.length);
      for (const members of groups.values()) {
        const middle = scale(members.reduce((sum, i) => add(sum, x[i]), [0, 0, 0]), 1 / members.length);
        for (const i of members) view.line(middle, x[i], colors.ink, 1.4, { lift: 2 });
        view.dot(middle, 5, colors.ink, { lift: 3 });
      }
    }
    const moves = x.map((_, i) => [0, 1, 2].map((k) => frame.direction[3 * i + k] * frame.step[k]));
    const largest = Math.max(...moves.map(length), 1e-12);
    if (key === "direction") x.forEach((p, i) => view.arrow(p, scale(moves[i], 0.32 / largest), colors.ink, 1.6, 2));
    view.flush();

    residual.update({ marker: steps.step, series: [{ name: "NeDO", color: "s3", points: frames.map((f, i) => [i, f.residual]) }] });
    lengths.update(["x", "y", "z"].map((axis, k) => ({ name: `Along ${axis}`, value: 1000 * frame.step[k], color: "s3" })));
    numbers.set({ left: `${digits(100 * frame.residual, 2)} %`, moved: millimeters(largest), rejected: frame.rejected });
  }

  function group(count) {
    const out = new Map();
    for (let i = 0; i < count; i++) out.set(clusters[i], [...(out.get(clusters[i]) ?? []), i]);
    return out;
  }

  solve();
  return {
    redraw: show,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) show();
      view.dirty = false;
    },
  };
}
