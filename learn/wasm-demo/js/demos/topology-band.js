// A rubber band on a ball or a ring. It shrinks to a point, unless a hole is in the way.

import { View, colors, draggable, mix } from "../view.js";
import { Surface, picker, plain, skin } from "../surface.js";
import { caption, controls, digits, readouts, stage } from "../ui.js";
import { split } from "../mesh.js";
import { vectors } from "../math.js";

/** Shape, times around the tube, times around the hole. */
const BANDS = {
  ball: ["ball", 0, 1],
  patch: ["ring", 0, 0],
  tube: ["ring", 1, 0],
  hole: ["ring", 0, 1],
  both: ["ring", 1, 1],
};
const TEXT = {
  ball: ["On a ball, every band can slip off. Mathematicians call this simply connected.", "It slipped over the pole and shrank to a point. There is no way to put a band around a ball so that it stays."],
  patch: ["This band lies on the ring, but it goes around nothing.", "It shrank to a point, as on a ball."],
  tube: ["This band goes around the tube, through the hole.", "It is as tight as it can be and still there. To take it off, you would have to cut the band or the ring."],
  hole: ["This band goes once around the hole.", "It slid to the inner side, where the way is the shortest. The hole does not let it get any shorter."],
  both: ["This one goes around the tube and around the hole at the same time.", "Also stuck. It is a new kind of band: no pulling turns it into one of the other two."],
};
/** Steps of the band per second. */
const PACE = 1500;

export function mount(root, { RubberBand, surfaceShape, pickSurface }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A rubber band on a surface"), { fit: [1.45, 1.1], yaw: 0.35, pitch: 0.62 });
  const surface = new Surface(view);
  const pick = picker(view, pickSurface);
  const say = caption(left);
  const bar = controls(right);
  const kind = bar.select("Band", [["ball", "Around a ball"], ["patch", "On a ring, around nothing"], ["tube", "Around the tube"], ["hole", "Around the hole"], ["both", "Around both"]], "tube", () => start());
  const pull = bar.button("Let go", () => (loose = true));
  bar.button("Start again", () => start());
  const out = readouts(right, { length: "Length", state: "The band" });

  let shape = null;
  let mesh = null;
  let band = null;
  let points = [];
  let before = 0;
  let calm = 0;
  let loose = false;
  let wait = 0;
  let steps = 0;

  function start() {
    const [name, around, through] = BANDS[kind.value];
    if (name !== shape) {
      mesh?.free();
      mesh = surfaceShape(name, 0.07);
      surface.setSkin(skin(mesh));
      shape = name;
    }
    band?.free();
    band = new RubberBand(name, around, through);
    [loose, wait, calm, before, steps] = [false, 0, 0, band.length(), 0];
    points = vectors(band.points());
    say(TEXT[kind.value][0]);
    out.set({ length: digits(before), state: "is held" });
    view.dirty = true;
  }

  // Dragging a point holds it on the surface under the pointer.
  let held = -1;
  draggable(view, () => points.map((at, i) => ({
    at,
    reach: 14,
    move(_, event) {
      const found = pick.under(mesh, event);
      if (!found) return;
      if (held < 0) held = i;
      band.hold(held, new Float32Array(found.place));
      [loose, calm] = [true, 0];
    },
  })).filter((_, i) => held < 0 || i === held));
  const release = () => {
    if (held < 0) return;
    held = -1;
    band.release();
    calm = 0;
  };
  view.canvas.addEventListener("pointerup", release);
  view.canvas.addEventListener("pointercancel", release);

  function move(dt) {
    steps += PACE * dt;
    const now = Math.min(120, Math.floor(steps));
    steps -= now;
    band.tighten(now);
    points = vectors(band.points());
    const length = band.length();
    calm = before - length < 2e-4 * length ? calm + dt : 0;
    before = length;
    const gone = length < 0.02;
    const done = held < 0 && (gone || calm > 0.6);
    out.set({ length: digits(gone ? 0 : length), state: gone ? "shrank to a point" : held >= 0 ? "is pulled" : done ? "is stuck" : "gets shorter" });
    if (!done) return;
    say(TEXT[kind.value][1]);
    loose = false;
  }

  start();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      wait += dt;
      if (wait > 1.2 && wait - dt <= 1.2) loose = true;
      if (loose) {
        move(dt);
        view.dirty = true;
      }
      if (view.dirty) {
        view.clear();
        surface.draw({ palette: plain(mix(colors.s1, colors.stage, 0.55)), ways: [{ points: [...points, points[0]], color: colors.s2, width: 5 }] });
        if (before < 0.02) view.dot(points[0], 6, colors.s2, { lift: 10 });
        if (held >= 0) view.dot(points[held], 7, colors.ink, { lift: 10 });
        view.flush();
      }
      pull.disabled = loose;
      view.dirty = false;
    },
  };
}
