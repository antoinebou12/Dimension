// A puck slides to a wall and back. The program knows its end, but not always the slope of it.

import { lineChart } from "../chart.js";
import { groups } from "../fields.js";
import { View, colors, fade } from "../view.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";

/** Seconds until the end, and the starts of the chart. The puck slides with 1 m/s. */
const [TIME, FROM, TO] = [1.6, 0.4, 1.2];
/** The second puck starts this much further away, in meters. */
const APART = 0.06;
const signed = (v, n = 3) => digits(v, n).replace("-", "−");
const cm = (v) => `${digits(100 * v, 2)} cm`;

export function mount(root, { puckWay, puckEnds }) {
  const wall = choice(root, "The wall", [["step", "Looks after each step"], ["moment", "Finds the exact moment"], ["soft", "Soft wall"]], "step", () => load());
  const row = h("div", { class: "pair" });
  root.append(row);
  const [left, right] = [h("div"), h("div")];
  row.append(left, right);
  const canvas = stage(left, "Distance of two pucks from the wall over time. Each dot is one step of the program.", "photo-low");
  legend(left, [["s1", "The puck"], ["s2", "The same, started a bit further away"], ["muted", "The real world"]]);
  const chart = lineChart(right, { title: "Where the puck ends, for each start", x: "Start in m", y: "End in m", height: 270 });
  const say = caption(root);
  const bar = controls(root);
  const start = bar.slider("Start", { min: FROM + 0.1, max: TO - 0.1, step: 0.005, value: 0.75, format: (v) => `${v.toFixed(3)} m` }, () => load());
  const step = bar.slider("Time for one step", { min: 0.01, max: 0.1, step: 0.01, value: 0.1, format: (v) => `${v.toFixed(2)} s` }, () => load());
  const soft = bar.slider("Softness of the wall", { min: 0.04, max: 0.1, step: 0.01, value: 0.08, format: cm }, () => load());
  const numbers = readouts(root, { slope: "Slope from the tape", truth: "Slope in the real world", right: "Starts with a slope close to it" });
  const view = new View(canvas, { flat: true, orbit: false });
  let ways = [];

  function load() {
    soft.input.disabled = wall.value !== "soft";
    ways = [start.value, start.value + APART].map((x) => [...puckWay(x, wall.value, soft.value, step.value, TIME)]);
    const ends = groups(puckEnds(FROM, TO, 321, wall.value, soft.value, step.value, TIME), 3);
    const [[at, end, slope]] = groups(puckEnds(start.value, start.value, 1, wall.value, soft.value, step.value, TIME), 3);
    const reach = 0.12;
    chart.update({ series: [
      { name: "The program", color: "s1", points: ends.map(([x, y]) => [x, y]) },
      { name: "Its slope", color: "s2", points: [-reach, 0, reach].map((d) => [at + d, end + slope * d]).filter(([, y]) => y > -0.5 && y < 2) },
      { name: "The real world", quiet: true, points: [FROM, TO].map((x) => [x, TIME - x]) },
    ] });
    const good = ends.filter(([, , s]) => Math.abs(s + 1) < 0.1).length / ends.length;
    numbers.set({ slope: signed(slope), truth: "−1", right: `${Math.round(100 * good)}%` });
    say({
      step: "Both pucks turn around after the same number of steps, so the one from further away also ends further away. The slope is exactly right for this program, and wrong for the world. Shorter steps do not help: the teeth get smaller, but each one still goes up.",
      moment: "The program calculates when the puck touches the wall, and starts back from there. Now the moment depends on the start, and the slope is right for each length of the steps.",
      soft: good > 0.9 ? "The wall pushes back before the puck arrives, and more with each step. The program feels the wall coming, and the slope is right."
        : "The puck moves too far in one step for such a hard wall. The push comes too late or too strongly, and the slope can be anything. Shorter steps repair it.",
    }[wall.value]);
    view.dirty = true;
  }

  function draw() {
    const c = view.context;
    view.clear();
    const [padX, top, bottom] = [34, 16, view.height - 42];
    const x = (t) => padX + (t / TIME) * (view.width - padX - 14);
    const y = (far) => bottom - (far / (TO + 0.05)) * (bottom - top);
    c.fillStyle = fade(colors.muted, 0.35);
    c.fillRect(padX, bottom, view.width - padX - 14, 9);
    c.fillStyle = colors["ink-2"];
    c.font = "13px system-ui, sans-serif";
    c.textAlign = "left";
    c.fillText("Wall", padX, bottom + 26);
    c.textAlign = "right";
    c.fillText("Time →", view.width - 14, bottom + 26);
    c.save();
    c.translate(14, (top + bottom) / 2);
    c.rotate(-Math.PI / 2);
    c.textAlign = "center";
    c.fillText("Distance", 0, 0);
    c.restore();
    c.lineJoin = c.lineCap = "round";
    ways.forEach((way, i) => {
      const from = way[0];
      c.beginPath();
      c.moveTo(x(0), y(from));
      c.lineTo(x(from), y(0));
      c.lineTo(x(TIME), y(TIME - from));
      c.setLineDash([5, 5]);
      c.strokeStyle = colors.muted;
      c.lineWidth = 1.2;
      c.stroke();
      c.setLineDash([]);
      const color = i ? colors.s2 : colors.s1;
      const time = (k) => k * step.value;
      c.beginPath();
      way.forEach((far, k) => (k ? c.lineTo(x(time(k)), y(far)) : c.moveTo(x(0), y(far))));
      c.strokeStyle = color;
      c.lineWidth = 2;
      c.stroke();
      const radius = step.value < 0.03 ? 2 : 3.5;
      way.forEach((far, k) => {
        c.beginPath();
        c.arc(x(time(k)), y(far), radius, 0, 7);
        c.fillStyle = color;
        c.fill();
      });
    });
  }

  load();
  return {
    redraw: draw,
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
