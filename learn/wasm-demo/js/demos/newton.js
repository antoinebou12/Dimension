// Newton's method on a curve: the parabola at the current place, and the jump to its lowest point.

import { View, colors, draggable } from "../view.js";
import { Plot } from "../plot.js";
import { groups } from "../fields.js";
import { caption, choice, controls, digits, h, legend, player, stage } from "../ui.js";

const CURVES = {
  slide: { name: "A slide", x: [-2.7, 3.5], y: [-1.5, 12], start: 2.6 },
  valleys: { name: "Two valleys", x: [-2.6, 2.6], y: [-2.6, 3.4], start: 0.4 },
  funnel: { name: "A wide funnel", x: [-4, 4], y: [-0.4, 4.4], start: 1.05 },
};
const MOST = 30;
const POINTS = 300;

export function mount(root, { NewtonCurve }) {
  const curve = choice(root, "Curve", Object.entries(CURVES).map(([id, { name }]) => [id, name]), "slide", (id) => {
    start.input.min = CURVES[id].x[0];
    start.input.max = CURVES[id].x[1];
    start.value = CURVES[id].start;
    change();
  });
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "A curve, the parabola that touches it at the current place, and the jump to the lowest point of the parabola"), { flat: true });
  legend(left, [["s1", "The curve"], ["s2", "The parabola that fits here"]]);
  const table = h("tbody");
  right.append(h("div", { class: "scroll-x" }, h("table", { class: "compare" },
    h("thead", {}, h("tr", {}, ...["Jump", "Place", "Correct"].map((name) => h("th", { scope: "col" }, name)))), table)));
  const say = caption(root);
  const steps = player(root, { label: "Jump", interval: 1.1, onChange: () => (view.dirty = true) });
  const row = controls(root);
  const method = row.select("Method", [["newton", "Newton"], ["safe", "Safe Newton"], ["bfgs", "BFGS (learns the curvature)"]], "newton", () => change());
  const start = row.slider("Start", { min: -2.7, max: 3.5, step: 0.05, value: 2.6, format: (v) => v.toFixed(2).replace("-", "−") }, () => change());

  let walk = null;
  let visits = [];

  function change() {
    walk?.free();
    walk = new NewtonCurve(curve.value, method.value, start.value, MOST);
    visits = groups(walk.visits(), 7).map(([x, y, slope, bend, bowl, jump, part]) => ({ x, y, slope, bend, bowl, jump, part }));
    steps.setMax(visits.length - 1, 0);
    view.dirty = true;
  }

  const plot = () => new Plot(view, { x: CURVES[curve.value].x, y: CURVES[curve.value].y, box: [40, 16, -14, -26] });
  const away = (x) => Math.abs(x) > 1000;
  const short = (x) => (away(x) ? digits(x, 2) : digits(x, 4)).replace("-", "−");

  /** Digits after the point that agree with the answer. */
  const right15 = (x) => {
    const error = Math.abs(x - walk.truth);
    return error === 0 ? 15 : Math.max(0, Math.min(15, Math.floor(-Math.log10(2 * error))));
  };

  function digitsOf(x) {
    if (away(x) || away(walk.truth)) return [short(x), "0"];
    const good = right15(x);
    const text = Math.abs(x).toFixed(15);
    const point = text.indexOf(".");
    const cut = good === 0 ? 0 : point + 1 + good;
    return [h("span", {}, x < 0 ? "−" : "", h("b", { style: "color: var(--s3)" }, text.slice(0, cut)), text.slice(cut)), String(good)];
  }

  function sentence(now) {
    const { x, bend, bowl, jump, part } = visits[now];
    if (now === visits.length - 1) {
      if (away(x)) return "Each jump goes farther than the one before. The method has left for good.";
      if (now === MOST) return `After ${MOST} jumps, it still has not arrived.`;
      return bend < 0
        ? "The slope is zero here, so the method stops. But this is the top of a hill, not a valley."
        : `Arrived after ${now} jumps. The slope is zero, and the curve bends up: a lowest point.`;
    }
    const goal = x + part * jump;
    const to = short(goal) === short(x) ? `Jump ${now + 1} only moves by ${digits(Math.abs(goal - x), 2)}.` : `Jump ${now + 1} goes from ${short(x)} to ${short(goal)}.`;
    if (method.value === "newton" && bowl < 0) return `${to} The curve bends down here, so the parabola opens down too, and the jump leads to its top.`;
    if (method.value === "safe" && bend < 0) return `${to} The curve bends down here. The safe version takes a parabola that opens up.`;
    if (part < 1) return `${to} The whole jump would not go down enough, so only ${digits(part, 3)} of it is taken.`;
    if (method.value === "bfgs") return `${to} The curvature is only a guess from the slopes so far.`;
    return `${to} That is the lowest point of the parabola.`;
  }

  function draw() {
    view.clear();
    const p = plot();
    const [lowX, highX] = p.x;
    const now = steps.step;
    const { x, y, jump, part } = visits[now];
    const last = now === visits.length - 1;
    p.axes();
    p.clip(() => {
      p.line(groups(walk.line(lowX, highX, POINTS), 2), colors.s1, 3);
      visits.slice(0, now).forEach((v) => p.dot([v.x, v.y], 3.5, colors.muted, { ring: false }));
      if (last) return;
      const parabola = groups(walk.parabola(now, lowX, highX, POINTS), 2);
      p.line(parabola, colors.s2, 2, [7, 5]);
      const goal = x + part * jump;
      const [a, b] = [Math.min(x, goal), Math.max(x, goal)].map((v) => Math.max(lowX - 1, Math.min(highX + 1, v)));
      const way = groups(walk.parabola(now, a, b, 60), 2);
      p.line(way, colors.s2, 4);
      const end = goal > x ? way.at(-1) : way[0];
      const next = visits[now + 1];
      if (goal > lowX && goal < highX) {
        p.line([end, [goal, next.y]], colors.muted, 1.5, [3, 4]);
        p.dot(end, 4, colors.s2);
        p.dot([goal, next.y], 6, colors.s1);
      }
    });
    if (!last) {
      const goal = x + part * jump;
      const beyond = goal < lowX ? "left" : goal > highX ? "right" : "";
      if (beyond) p.label(beyond === "left" ? p.left + 8 : p.right - 8, p.top + 34, `${beyond === "left" ? "← " : ""}goes to ${short(goal)}${beyond === "right" ? " →" : ""}`, { align: beyond, color: colors.s2 });
    }
    if (x > lowX && x < highX) p.dot([x, y], 8, colors.s2);
    else p.label((p.left + p.right) / 2, p.top + 14, `Now at ${short(x)}, outside of the picture`, { align: "center", color: colors.s2 });
    table.replaceChildren(...visits.slice(0, now + 1).map((v, i) => {
      const [place, good] = digitsOf(v.x);
      return h("tr", {}, h("td", {}, String(i)), h("td", { "data-value": `place-${i}` }, place), h("td", { "data-value": `digits-${i}` }, good));
    }).slice(-11));
    say(sentence(now));
  }

  draggable(view, () => {
    const p = plot();
    const { x, y } = visits[0];
    return [p.handle([x, y], (to) => {
      start.value = Math.max(p.x[0], Math.min(p.x[1], to));
      change();
    })];
  });
  change();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
