// A mug becomes a ring. Its holes are counted again from the triangles of every picture.

import { View, colors, mix } from "../view.js";
import { Surface, plain, skin } from "../surface.js";
import { caption, controls, readouts, stage } from "../ui.js";
import { count, split } from "../mesh.js";

/** Seconds from the mug to the ring. */
const LONG = 5;

export function mount(root, { mugToRing, surfaceTopology }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A mug that slowly becomes a ring"), { fit: [1.45, 1.05], yaw: 0.42, pitch: 0.55 });
  const surface = new Surface(view);
  const say = caption(left);
  const bar = controls(right);
  const change = bar.slider("From mug to ring", { min: 0, max: 100, value: 0, format: (v) => `${v} %` }, () => {
    way = 0;
    stale = true;
  });
  bar.button("Play", () => {
    way = change.value > 50 ? -1 : 1;
    time = change.value / 100;
  });
  const out = readouts(right, { vertices: "Vertices V", edges: "Edges E", faces: "Triangles F", euler: "V − E + F", holes: "Holes" });

  let way = matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 1;
  let time = 0;
  let stale = true;

  function load() {
    stale = false;
    const t = change.value / 100;
    const mesh = mugToRing(t);
    const [vertices, edges, faces, , , holes] = surfaceTopology(mesh);
    surface.setSkin(skin(mesh));
    mesh.free();
    out.set({ vertices: count(vertices), edges: count(edges), faces: count(faces), euler: vertices - edges + faces, holes });
    say(t === 0
      ? "A mug has one hole, the one in its handle. The place for the coffee is only a dent."
      : t < 0.45 ? "First the dent gets flat. A dent can be pushed out, so it does not count."
        : t < 1 ? "Now the rest of the mug shrinks into the handle. Nothing is torn, and nothing is glued."
          : "And here is the ring. For topology, it was a ring all the time.");
    view.dirty = true;
  }

  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (way) {
        time = Math.min(1, Math.max(0, time + (way * dt) / LONG));
        const next = Math.round(100 * time);
        if (next !== change.value) {
          change.value = next;
          stale = true;
        }
        if (time === (way > 0 ? 1 : 0)) way = 0;
      }
      if (stale) load();
      if (view.dirty) {
        view.clear();
        surface.draw({ palette: plain(mix(colors.s1, colors.stage, 0.25)) });
        view.flush();
      }
      view.dirty = false;
    },
  };
}
