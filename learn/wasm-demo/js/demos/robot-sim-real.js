// The same controller drives a model and a “real” arm with other numbers. Fit the model to the recording.

import { View, colors } from "../view.js";
import { Plot } from "../plot.js";
import { RobotPainter, place, poseList, up } from "../robot.js";
import { caption, controls, h, legend, readouts } from "../ui.js";

const DEG = 180 / Math.PI;
const JOINTS = ["waist", "shoulder", "elbow"];
/** Seconds between two rounds of the fit, so that each one can be seen. */
const PAUSE = 0.7;

export function mount(root, { ArmTwin, UrdfText, urdfExample }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const canvas = (text) => {
    const el = h("canvas", { class: "stage", role: "img", "aria-label": text });
    pair.append(el);
    return el;
  };
  const view = new View(canvas("Two arms in the same place: the real one and the model"), { target: up([0.12, 0, 0.54]), fit: [0.65, 0.62], yaw: -0.15, pitch: 0.22 });
  view.canvas.classList.add("grab");
  const chart = new View(canvas("The angle of one joint over time, for the goal, the real arm and the model"), { flat: true });
  legend(root, [["s2", "“Real” arm, recorded"], ["s1", "Model"], ["muted", "Goal of the controller"]]);
  const say = caption(root);
  const bar = controls(root);
  const slider = (name, options) => bar.slider(name, options, () => {
    fitting = false;
    rounds = [];
    play();
  });
  const load = slider("Load in the hand of the model", { min: 0, max: 2, step: 0.01, value: 0, format: (v) => `${v.toFixed(2)} kg` });
  const friction = slider("Friction of the model", { min: 0, max: 6, step: 0.05, value: 1, format: (v) => `${v.toFixed(2)} × the file` });
  const delay = slider("Delay of the model", { min: 0, max: 40, step: 0.1, value: 0, format: (v) => `${v.toFixed(1)} ms` });
  const buttons = controls(root);
  buttons.button("Fit the model to the recording", () => fit());
  buttons.button("Another real arm", () => {
    seed = (seed % 9) + 1;
    renew();
  });
  const joint = buttons.select("Joint in the chart", JOINTS.map((name, i) => [String(i), name]), "2", () => (dirty = true));
  const reveal = buttons.toggle("Show the numbers of the real arm", false, () => write());
  const numbers = readouts(root, { error: "Typical error of the model", load: "Real load", friction: "Real friction", delay: "Real delay" });
  const table = h("tbody", {});
  root.append(h("div", { class: "wide-scroll" }, h("table", { class: "rows numbers fit-table" },
    h("thead", {}, h("tr", {}, ...["Round of the fit", "Load", "Friction", "Delay", "Error"].map((name) => h("th", { scope: "col" }, name)))), table)));

  const text = new UrdfText(urdfExample("arm"));
  const painter = new RobotPainter(text.forms(false));
  let seed = 1;
  let twin = null;
  let [measured, wanted, model] = [[], [], []];
  let rounds = [];
  let fitting = false;
  let wait = 0;
  let time = 0;
  let dirty = true;

  function renew() {
    twin?.free();
    twin = new ArmTwin(seed);
    [measured, wanted] = [twin.measured(), twin.wanted()];
    [load.value, friction.value, delay.value] = [0, 1, 0];
    fitting = false;
    rounds = [];
    time = 0;
    play();
  }

  const typical = (a, b) => Math.sqrt(a.reduce((sum, x, i) => sum + (x - b[i]) ** 2, 0) / a.length);

  function play() {
    model = twin.play(load.value, friction.value, delay.value / 1000);
    write();
    dirty = true;
  }

  function fit() {
    const [l, f, d, error] = twin.startFit(load.value, friction.value, delay.value / 1000);
    rounds = [[l, f, d, error]];
    fitting = true;
    wait = PAUSE;
    write();
  }

  function improve() {
    const [l, f, d, error, more] = twin.improveFit();
    rounds.push([l, f, d, error]);
    [load.value, friction.value, delay.value] = [l, f, 1000 * d];
    // The sliders round their numbers, so the picture takes the exact ones.
    model = twin.play(l, f, d);
    fitting = more === 1;
    write();
    dirty = true;
  }

  function write() {
    const error = typical(measured, model) * DEG;
    const [l, f, d] = twin.real();
    const hidden = (value) => (reveal.checked ? value : "hidden");
    numbers.set({ error: `${error.toFixed(2)}°`, load: hidden(`${l.toFixed(2)} kg`), friction: hidden(`${f.toFixed(2)} ×`), delay: hidden(`${(1000 * d).toFixed(1)} ms`) });
    table.replaceChildren(...rounds.map(([a, b, c, e], i) => h("tr", {}, ...[i ? String(i) : "start", `${a.toFixed(2)} kg`, `${b.toFixed(2)} ×`, `${(1000 * c).toFixed(1)} ms`, `${(DEG * e).toFixed(2)}°`].map((cell) => h("td", {}, cell)))));
    if (!rounds.length) table.append(h("tr", {}, h("td", { colspan: "5", class: "empty" }, "The fit has not started.")));
    if (fitting) say("Each round changes the three numbers a little, one after the other, and looks how the motion changes. From that it computes the best change of all three together.");
    else if (rounds.length) say("Done. Only the noise of the sensors is left, about 0.12°. The model now moves like the real arm, and you can test new ideas on it.");
    else say("Both arms get the same goals from the same controller. They still move differently, because three numbers of the model are wrong. Try to find them with the sliders, or press “Fit the model to the recording”.");
  }

  function drawChart(now) {
    chart.clear();
    const k = Number(joint.value);
    const count = measured.length / 3;
    const line = (list) => Array.from({ length: Math.ceil(count / 3) }, (_, i) => [3 * i * twin.dt, list[9 * i + k] * DEG]);
    const lines = [line(wanted), line(measured), line(model)];
    const values = lines.flat().map(([, y]) => y);
    const plot = new Plot(chart, { x: [0, count * twin.dt], y: [Math.min(...values) - 5, Math.max(...values) + 5], box: [46, 26, -14, -40] });
    plot.axes({ x: "Time in s", y: `Angle of the ${JOINTS[k]} in degrees` });
    plot.stroke([[plot.px(now), plot.top], [plot.px(now), plot.bottom]], colors.line, 2);
    plot.line(lines[0], colors.muted, 1.5, [5, 5]);
    plot.line(lines[1], colors.s2, 3);
    plot.line(lines[2], colors.s1, 2);
    lines.slice(1).forEach((points, i) => plot.dot(points[Math.min(points.length - 1, Math.round(now / (3 * twin.dt)))], 5, [colors.s2, colors.s1][i]));
  }

  function draw() {
    const count = measured.length / 3;
    const step = Math.min(count - 1, Math.floor(time / twin.dt));
    view.clear();
    view.floor(0.75, 0.25);
    const at = (list) => poseList(text.poses(Float64Array.from(list.slice(3 * step, 3 * step + 3))));
    const [real, own] = [at(measured), at(model)];
    painter.draw(view, own, { alpha: 0.4, tint: () => colors.s1 });
    painter.draw(view, real, { tint: () => colors.s2 });
    const hand = (poses, mass, color) => mass > 0.02 && view.ball(up(place(poses[4], [0, 0, 0.1])), 0.035 + 0.025 * Math.cbrt(mass), color);
    hand(own, load.value, colors.s1);
    if (reveal.checked) hand(real, twin.real()[0], colors.s2);
    view.flush();
    drawChart(step * twin.dt);
  }

  renew();
  return {
    redraw: draw,
    frame(dt) {
      if (fitting) {
        wait -= dt;
        if (wait <= 0) {
          improve();
          wait = PAUSE;
        }
      }
      // A rest of half a second at the end.
      time = (time + dt) % ((measured.length / 3) * twin.dt + 0.5);
      if (dirty || dt > 0) draw();
      dirty = false;
    },
  };
}
