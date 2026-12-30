/**
 * A curve through measured points: straight lines, a spline and one polynomial through all of them.
 * The curves come from the library (`mathlib/src/interpolation.rs`).
 */
import { axes, controls, digits, dot, el, figure, inside, legend, line, pointerAt } from "../figure.js";

const CURVES = [["lines", "straight lines", 2], ["spline", "spline", 1], ["polynomial", "one polynomial", 4]];
const runge = (x) => 1 / (1 + 25 * x * x);

export function interpolation(host, lib) {
  const bar = controls(host);
  const example = bar.choice("Points", [["day", "a day in spring"], ["runge", "a smooth hill"], ["step", "a step"]], "day", load);
  const active = new Set(["lines", "spline", "polynomial"]);
  bar.toggles("Curves", CURVES, active, () => fig.redraw());
  const amount = controls(host).slider("Number of points", { min: 5, max: 21, step: 2, value: 11, format: (v) => String(Math.round(v)) }, load);
  const about = el("p", { class: "lab-note" });
  host.append(about);
  let data = null; // { x, y, range, truth, labels }
  let frame = null;
  let held = -1;
  let picked = null;

  const at = (kind, places) => lib.curveThrough(kind, data.x, data.y, Float64Array.from(places));
  const fig = figure(host, {
    label: "Measured points that can be dragged, with three curves through them",
    id: "canvas-interpolation",
    height: 360,
    className: "draggable",
    draw(ctx, width, height, c) {
      if (!data) return;
      const area = { left: 56, top: 14, width: width - 70, height: height - 58 };
      const [from, to] = [data.x[0], data.x.at(-1)];
      frame = axes(ctx, c, area, { range: [from, to], ...data.xAxis }, { range: data.range, space: 40, ...data.yAxis });
      const places = Array.from({ length: 401 }, (_, i) => from + ((to - from) * i) / 400);
      inside(ctx, area, () => {
        if (data.truth) line(ctx, places.map((x) => [frame.px(x), frame.py(data.truth(x))]), c.muted, 2, [6, 4]);
        for (const [key, , color] of CURVES) {
          if (active.has(key)) line(ctx, [...at(key, places)].map((y, i) => [frame.px(places[i]), frame.py(y)]), c.s[color - 1], key === "spline" ? 3 : 2);
        }
        if (picked != null) line(ctx, [[frame.px(picked), area.top], [frame.px(picked), area.top + area.height]], c.muted, 1);
      });
      data.x.forEach((x, i) => dot(ctx, frame.px(x), frame.py(data.y[i]), c.text, i === held ? 8 : 6, c.bg));
    },
  });
  const keys = legend(host);
  const note = el("p", { class: "lab-note", id: "out-interpolation", "aria-live": "polite" });
  host.append(note);

  function load() {
    amount.input.closest("label").hidden = example.value === "day";
    const n = Math.round(amount.value);
    const spread = Float64Array.from({ length: n }, (_, i) => (2 * i) / (n - 1) - 1);
    data = {
      day: {
        x: Float64Array.from([0, 3, 6, 9, 12, 15, 18, 21, 24]), y: Float64Array.from([7, 5.5, 5, 10, 15.5, 17.5, 14, 10, 7.5]),
        range: [0, 24], xAxis: { label: "hour of the day", ticks: [0, 3, 6, 9, 12, 15, 18, 21, 24] }, yAxis: { label: "temperature in °C" },
        about: "Somebody read the thermometer every three hours. How warm was it in between? Drag the points and point at a time.",
      },
      runge: {
        x: spread, y: spread.map(runge), range: [-0.5, 1.5], truth: runge, xAxis: { label: "x" }, yAxis: { label: "y" },
        about: "The points lie exactly on the dashed hill. More points should help. They do for the lines and the spline, but the polynomial swings more and more at the ends. Carl Runge found this in 1901.",
      },
      step: {
        x: spread, y: spread.map((x) => (x < 0 ? 0 : 1)), range: [-0.75, 1.75], xAxis: { label: "x" }, yAxis: { label: "y" },
        about: "A sudden step. The spline is smooth, so it has to swing a little before and after. The straight lines do not, but they have corners.",
      },
    }[example.value];
    about.textContent = data.about;
    keys(data.truth ? [{ name: "where the points come from", dash: true }] : []);
    picked = null;
    tell();
  }
  function tell() {
    fig.redraw();
    if (data.truth) {
      const places = Array.from({ length: 401 }, (_, i) => i / 200 - 1);
      const worst = (key) => Math.max(...[...at(key, places)].map((y, i) => Math.abs(y - data.truth(places[i]))));
      note.textContent = `Largest distance from the hill with ${data.x.length} points: ${CURVES.map(([key, name]) => `${name} ${digits(worst(key), 2)}`).join(", ")}.`;
    } else if (picked != null) {
      const clock = `${Math.floor(picked)}:${String(Math.floor((picked % 1) * 60)).padStart(2, "0")}`;
      note.textContent = `${example.value === "day" ? `At ${clock}` : `At x = ${digits(picked)}`}: ${CURVES.map(([key, name]) => `${name} ${digits(at(key, [picked])[0])}${example.value === "day" ? " °C" : ""}`).join(", ")}.`;
    } else {
      note.textContent = "Point at the picture to read the curves.";
    }
  }

  fig.canvas.addEventListener("pointerdown", (event) => {
    const [px, py] = pointerAt(fig.canvas, event);
    const far = [...data.x].map((x, i) => Math.hypot(frame.px(x) - px, frame.py(data.y[i]) - py));
    held = far.indexOf(Math.min(...far));
    if (far[held] > 40) held = -1;
    else fig.canvas.setPointerCapture(event.pointerId);
    move(event);
  });
  function move(event) {
    if (!frame) return;
    const [px, py] = pointerAt(fig.canvas, event);
    if (held >= 0) {
      const [low, high] = data.range;
      data.y[held] = Math.max(low, Math.min(high, frame.vy(py)));
      // A moved point does not lie on the hill any more.
      if (data.truth) Object.assign(data, { truth: null });
      keys([]);
    }
    picked = Math.max(data.x[0], Math.min(data.x.at(-1), frame.vx(px)));
    tell();
  }
  fig.canvas.addEventListener("pointermove", move);
  fig.canvas.addEventListener("pointerup", () => {
    held = -1;
    fig.redraw();
  });
  load();
}
