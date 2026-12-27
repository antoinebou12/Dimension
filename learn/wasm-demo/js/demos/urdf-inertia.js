// The moments of inertia of simple forms, and what they mean: three copies with the same torque.

import { View, colors, fade } from "../view.js";
import { RobotPainter, across, drawTurn, up } from "../robot.js";
import { scale } from "../math.js";
import { choice, controls, h } from "../ui.js";

const FORMS = [["box", "Box"], ["cylinder", "Cylinder"], ["ball", "Ball"]];
const AXES = [["x", "low"], ["y", "s3"], ["z", "s1"]];
const FORMULAS = {
  box: ["m · (y² + z²) / 12", "m · (x² + z²) / 12", "m · (x² + y²) / 12"],
  cylinder: ["m · (3r² + l²) / 12", "m · (3r² + l²) / 12", "m · r² / 2"],
  ball: ["2 · m · r² / 5", "2 · m · r² / 5", "2 · m · r² / 5"],
};
/** Seconds until all copies start again. */
const PERIOD = 4;

/** A number for the file: three digits, never with an exponent. */
export const plain = (x) => {
  const places = Math.max(0, 2 - Math.floor(Math.log10(x)));
  return String(Number(x.toFixed(Math.min(12, places))));
};

export function mount(root, { urdfInertia }) {
  const form = choice(root, "Form", FORMS, "box", () => change());
  const row = h("div", { class: "triple" });
  root.append(row);
  const copies = AXES.map(([name, color], i) => {
    const canvas = h("canvas", { class: "stage small", role: "img", "aria-label": `The form turning around its ${name} axis` });
    const text = h("p", { class: "caption" });
    row.append(h("div", {}, h("h3", {}, `Around ${name}`), canvas, text));
    return { name, color, axis: [0, 1, 2].map((k) => Number(k === i)), text, view: new View(canvas, { fit: [0.34, 0.37], yaw: -0.6, pitch: 0.35 }) };
  });
  const bar = controls(root);
  const centimeters = (v) => `${v} cm`;
  const add = (label, min, max, value) => bar.slider(label, { min, max, value, format: centimeters }, () => change());
  const mass = bar.slider("Mass", { min: 0.1, max: 5, step: 0.1, value: 1, format: (v) => `${v} kg` }, () => change());
  const sizes = {
    box: [add("Side along x", 2, 40, 30), add("Side along y", 2, 40, 12), add("Side along z", 2, 40, 6)],
    cylinder: [add("Radius", 1, 20, 4), add("Length", 2, 40, 34)],
    ball: [add("Radius of the ball", 1, 20, 12)],
  };
  const xml = h("p", { class: "written joint-xml" });
  root.append(xml);

  let moments = [1, 1, 1];
  let painter = null;
  let time = 0;

  function change() {
    for (const [name, sliders] of Object.entries(sizes)) for (const { input } of sliders) input.parentElement.hidden = name !== form.value;
    const own = sizes[form.value].map((s) => s.value / 100);
    moments = urdfInertia(form.value, Float64Array.from(own), mass.value);
    const kind = FORMS.findIndex(([id]) => id === form.value);
    painter = new RobotPainter(Float64Array.from([0, kind, ...own, ...[0, 0, 0].slice(own.length), -1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]));
    copies.forEach(({ text }, i) => (text.textContent = `${FORMULAS[form.value][i]} = ${plain(moments[i])} kg·m²`));
    const [xx, yy, zz] = Array.from(moments, plain);
    xml.textContent = `<inertial>\n  <mass value="${mass.value}"/>\n  <inertia ixx="${xx}" iyy="${yy}" izz="${zz}" ixy="0" ixz="0" iyz="0"/>\n</inertial>`;
    time = 0;
  }

  function draw() {
    // The easiest axis makes one and a half turns before all start again.
    const torque = (2 * 3 * Math.PI * Math.min(...moments)) / PERIOD ** 2;
    copies.forEach(({ view, axis, name, color }, i) => {
      const angle = (0.5 * torque * time ** 2) / moments[i];
      const [s, c] = [Math.sin(angle), Math.cos(angle)];
      const [j, k] = [(i + 1) % 3, (i + 2) % 3];
      const turn = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
      [turn[j][j], turn[j][k], turn[k][j], turn[k][k]] = [c, s, -s, c];
      view.clear();
      view.line(up(scale(axis, -0.29)), up(scale(axis, 0.29)), colors[color], 2.5, { lift: -1 });
      view.arrow(up(scale(axis, 0.2)), up(scale(axis, 0.09)), colors[color], 2.5);
      view.text(up(scale(axis, 0.29)), name, { color: colors[color] });
      painter.draw(view, [[0, 0, 0, ...turn.flat()]], { outline: fade(colors.ink, 0.35) });
      // A mark shows how a ball turns.
      if (form.value === "ball") {
        const p = [0, 0, 0];
        p[j] = 1;
        const at = turn.map((_, r) => sizes.ball[0].value / 100 * (p[0] * turn[0][r] + p[1] * turn[1][r] + p[2] * turn[2][r]));
        view.dot(up(at), 5, colors.ink);
      }
      drawTurn(view, scale(axis, 0.24), axis, 0.05, across(axis), 4.6, colors.s2, { width: 2.5, lift: 1 });
      view.flush();
    });
  }

  change();
  return {
    redraw: draw,
    frame(dt) {
      time = (time + dt) % PERIOD;
      draw();
    },
  };
}
