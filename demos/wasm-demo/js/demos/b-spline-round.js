// Shapes of a curve that turns around an axis. Only one weight makes them truly round.

import { View, colors, mix } from "../view.js";
import { table } from "../fields.js";
import { groups, netLines } from "../spline-net.js";
import { Surface, skin } from "../surface.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";

const SHAPES = [["ball", "Ball"], ["ring", "Ring"], ["vase", "Vase"]];
const FITS = { ball: [2.1, 1.85], ring: [2.4, 1.6], vase: [2.1, 1.7] };
const SIDE = 97;
const SEAM = 40;
/** Errors of this size get the strongest color. */
const STRONG = 0.2;

export function mount(root, { SplineRound }) {
  const exact = SplineRound.roundWeight();
  const shape = choice(root, "Shape", SHAPES, "ball", () => load());
  const view = new View(stage(root, "A round shape in space inside of its net of control points", "tall"), { fit: FITS.ball, yaw: 0.5, pitch: 0.42 });
  const surface = new Surface(view);
  const say = caption(root);
  const row = controls(root);
  const weight = row.slider("Weight of the corners", { min: 0.1, max: 2, step: "any", value: exact, format: (v) => v.toFixed(3) }, () => load());
  row.button("Set to 1/√2", () => set(exact));
  row.button("Set to 1", () => set(1));
  const lines = row.toggle("Show the net", true, () => (view.dirty = true));
  const out = readouts(root, { points: "Control points", out: "Most outside of round", in: "Most inside of round" });

  let points = [];
  let columns = 0;
  let seams = [];

  function set(value) {
    weight.value = value;
    load();
  }

  function load() {
    const round = new SplineRound(shape.value, weight.value, SIDE);
    surface.setSkin(skin(round));
    const errors = round.errors();
    surface.setValues(Float32Array.from(errors, (e) => 0.5 + (0.5 * e) / STRONG));
    points = groups(round.points(), 4);
    columns = round.columns;
    seams = groups(groups(round.seams(SEAM), 3), SEAM);
    round.free();
    const [low, high] = errors.reduce(([a, b], e) => [Math.min(a, e), Math.max(b, e)], [0, 0]);
    const part = (e) => (Math.abs(e) < 1e-12 ? "0 %" : `${(100 * Math.abs(e)).toFixed(1)} %`);
    out.set({ points: points.length, out: part(high), in: part(low) });
    const flat = weight.value < exact;
    say(Math.max(-low, high) < 1e-12
      ? "All circles on this shape are exact, apart from the rounding of the computer in the 16th digit."
      : `${flat ? "The corners pull too little, so the sides are too flat (blue)." : "The corners pull too much, so the shape bulges towards them (red)."}`);
    [view.fit, view.target] = [FITS[shape.value], [0, 0, 0]];
    view.resize();
  }

  function draw() {
    view.clear();
    const base = mix(colors.stage, colors.s3, 0.6);
    surface.draw({
      palette: table(colors.high, base, colors.low),
      ways: [
        ...seams.map((way) => ({ points: way, color: mix(colors.ink, base, 0.35), width: 1.3 })),
        ...(lines.checked ? netLines(points, columns) : []).map((way) => ({ points: way, color: colors.muted, width: 1.2 })),
      ],
    });
    if (lines.checked) {
      points.forEach((p, k) => {
        const [i, j] = [k % columns, Math.floor(k / columns)];
        const corner = j % 2 === 1 || (shape.value !== "vase" && i % 2 === 1);
        const color = corner ? colors.s2 : colors.ink;
        // Points on the far side are paler.
        const far = view.toView(p.slice(0, 3))[2] < -0.05;
        view.dot(p.slice(0, 3), corner ? 4.5 : 3, far ? mix(color, colors.stage, 0.55) : color);
      });
    }
    view.flush();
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
