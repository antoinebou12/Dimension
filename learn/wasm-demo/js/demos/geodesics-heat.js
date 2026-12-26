// Heat that spreads over a surface from wherever the reader clicks.

import { View } from "../view.js";
import { glow } from "../fields.js";
import { SHAPES, SHAPE_VIEW, Surface, clickable, picker, shapeOptions, skin } from "../surface.js";
import { Stopwatch, caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { count, split } from "../mesh.js";

/** Each click brings enough heat to warm the whole shape by this many degrees. */
const WARM = 10;
/** The brightest color, in degrees. */
const HOT = 50;
const FIRST = { duck: [-0.1, -0.15], knot: [0.25, -0.5], ring: [0.2, -0.5], ball: [-0.1, 0.1] };

export function mount(root, { SurfaceHeat, pickSurface, surfaceShape }) {
  const shape = choice(root, "Shape", shapeOptions, "duck", () => build());
  const { left, right } = split(root);
  const view = new View(stage(left, "A shape that gets warm where you click"), SHAPE_VIEW);
  const surface = new Surface(view);
  const pick = picker(view, pickSurface);
  left.append(h("p", { class: "heat-scale" }, "0 °C", h("i"), `${HOT} °C and more`));
  const say = caption(left);
  const bar = controls(right);
  bar.button("Heat another point", () => warm(pick.anywhere(mesh)));
  bar.button("Cool everything", () => (reset(), show()));
  const time = bar.slider("Time per step", { min: -4, max: 1, step: 0.25, value: -2.75, format: (v) => digits(10 ** v, 2) }, (v) => {
    heat.setTime(10 ** v);
    running = true;
  });
  const numbers = readouts(right, { hottest: "Hottest point", coldest: "Coldest point", left: "Heat that is still there", cost: "One step takes", vertices: "Vertices" });
  const watch = new Stopwatch();
  let mesh = null;
  let heat = null;
  let area = 0;
  let added = 0;
  let running = false;
  let dirty = true;
  let clock = 0;

  function build() {
    mesh?.free();
    mesh = surfaceShape(shape.value, 0.06);
    view.target = SHAPES[shape.value].target;
    surface.setSkin(skin(mesh));
    area = mesh.area;
    reset();
    warm(pick.onScreen(mesh, ...FIRST[shape.value]) ?? pick.anywhere(mesh));
    numbers.set({ vertices: count(surface.skin.count) });
  }

  function reset() {
    heat?.free();
    heat = new SurfaceHeat(mesh, 10 ** time.value);
    added = 0;
    running = false;
  }

  function warm(point) {
    if (!point) return;
    heat.add(point.at, WARM * area);
    added += WARM * area;
    step();
    running = true;
  }

  function step() {
    watch.run(() => heat.step());
    show();
  }

  function show() {
    const t = heat.temperatures;
    let [low, high] = [Infinity, -Infinity];
    for (const v of t) [low, high] = [Math.min(low, v), Math.max(high, v)];
    running &&= high - low > 0.02;
    surface.setValues(t.map((v) => v / HOT));
    numbers.set({
      hottest: `${high >= 100 ? count(high) : high.toFixed(1)} °C`,
      coldest: `${Math.abs(low).toFixed(1)} °C`,
      left: added ? `${((100 * heat.total) / added).toFixed(4)} %` : "-",
      cost: `${watch.value.toFixed(1)} ms`,
    });
    say(!added
      ? "Everything is cold. Click on the shape."
      : high - low > 0.02
        ? "The heat runs along the surface. It never jumps through the air between two parts, even if they almost touch."
        : `The heat is even now: ${high.toFixed(1)} °C everywhere. Click on the shape to heat another point.`);
    dirty = true;
  }

  clickable(view, (e) => warm(pick.under(mesh, e)));
  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      clock += dt;
      if (running && clock > 1 / 70) {
        clock = 0;
        step();
      }
      if (!dirty && !view.dirty) return;
      view.clear();
      surface.draw({ palette: glow() });
      view.flush();
      dirty = view.dirty = false;
    },
  };
}
