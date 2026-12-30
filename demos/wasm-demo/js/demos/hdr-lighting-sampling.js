// Where the rays to the sky go: to random directions, or to bright ones.

import { Pixels } from "../pixels.js";
import { skies } from "../skies.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { View, colors } from "../view.js";

const MAP = [512, 256];
const SIZE = [192, 120];
/** Paths per pixel of the picture that counts as right. */
const BETTER = 160;
const POINTS = 400;
const BUDGET = 12;
const TURN = 2.4;
/** Points this close to the middle of the sun count as hits, as a part of the height of the sky. */
const NEAR = 0.012;

export function mount(root, wasm) {
  let now = null;
  let sides = [];
  let better = null;
  let dirty = true;

  const show = skies(root, wasm, (next) => {
    now = next;
    start(true);
  });
  const material = choice(root, "Material", [["matte", "Matte"], ["gold", "Gold"]], "matte", () => start(true));
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const views = [["Random directions", false], ["Bright directions", true]].map(([name, bright]) => {
    const box = h("div", {}, h("h3", {}, name));
    pair.append(box);
    return {
      bright,
      map: new View(stage(box, `The sky with ${POINTS} points: ${name.toLowerCase()}`, "sky-map"), { flat: true }),
      ball: new View(stage(box, `A ball lit through these points: ${name.toLowerCase()}`, "sky-ball"), { flat: true }),
      out: readouts(box, { hits: "Points in the sun", rays: "Rays", error: "Mean error" }),
      sky: new Pixels(...MAP),
      image: new Pixels(...SIZE),
    };
  });
  const row = controls(root);
  const samples = row.slider("Paths per pixel", { min: 0, max: 5, value: 2, format: (v) => String(2 ** v) }, () => start(false));
  const say = caption(root);

  const ball = (bright, count) => new wasm.SkyBall(now.sky, material.value, SIZE, TURN, bright, count, 0);

  /** The better picture only depends on the sky and the material. */
  function start(all) {
    for (const { tracer } of sides) tracer.free();
    sides = views.map((view) => ({ view, tracer: ball(view.bright, 2 ** samples.value), busy: true }));
    if (all) {
      better?.tracer.free();
      better = { tracer: ball(true, BETTER), busy: true };
    }
    dirty = true;
  }

  function drawMaps() {
    const bytes = now.sky.preview(...MAP);
    const sun = now.sky.sun();
    views.forEach(({ bright, map, sky, out }) => {
      sky.rgba(bytes);
      map.clear();
      const { x, y, scale } = sky.fit(map, { smooth: true });
      const c = map.context;
      const places = now.sky.throw(POINTS, bright, 5);
      let hits = 0;
      for (let i = 0; i < places.length; i += 2) hits += Math.hypot(2 * (places[i] - sun[0]), places[i + 1] - sun[1]) < NEAR;
      out.set({ hits: sun.length ? `${hits} of ${POINTS}` : "no sun" });
      c.lineWidth = 1;
      c.strokeStyle = "rgba(0, 0, 0, 0.7)";
      c.fillStyle = colors.s2;
      for (let i = 0; i < places.length; i += 2) {
        c.beginPath();
        c.arc(x + places[i] * MAP[0] * scale, y + places[i + 1] * MAP[1] * scale, 2.2, 0, 7);
        c.stroke();
        c.fill();
      }
    });
  }

  function drawBalls() {
    for (const { view, tracer } of sides) {
      view.image.rgba(tracer.pixels(0));
      view.ball.clear();
      view.image.fit(view.ball, { smooth: false });
    }
  }

  function compare() {
    const errors = sides.map(({ tracer }) => tracer.errorTo(better.tracer));
    sides.forEach(({ view, tracer }, i) => view.out.set({ error: `${digits(100 * errors[i], 2)} %`, rays: tracer.rays.toLocaleString("en") }));
    const ratio = errors[0] / errors[1];
    // A path on the right may send more rays, because it asks the sun and the rest of the sky.
    const more = (ratio * ratio * sides[0].tracer.rays) / sides[1].tracer.rays;
    say(ratio > 1.15
      ? `The error on the left is ${digits(ratio, 2)} times as large. It falls at best with the root of the number of rays, so for the same quality the left side needs at least ${digits(more, 2)} times as many rays as the right one.`
      : "This sky has about the same brightness everywhere, so it does not matter much where the rays go.");
  }

  function redraw() {
    drawMaps();
    drawBalls();
    if (better.tracer.samples > 0 && !better.busy) compare();
  }

  show();
  return {
    redraw,
    frame() {
      const begin = performance.now();
      const rest = () => performance.now() - begin < BUDGET;
      const wasBusy = sides.some((side) => side.busy);
      for (const side of sides) while (side.busy && rest()) side.busy = side.tracer.run(2);
      if (dirty || views.some(({ map, ball }) => map.dirty || ball.dirty)) {
        for (const { map, ball } of views) map.dirty = ball.dirty = false;
        dirty = false;
        redraw();
      } else if (wasBusy) {
        drawBalls();
      }
      const wasOpen = better.busy || wasBusy;
      while (better.busy && rest()) better.busy = better.tracer.run(2);
      if (better.busy) say(`Tracing a better picture to measure the error: ${Math.floor((100 * better.tracer.samples) / BETTER)} %`);
      if (wasOpen && !better.busy && !sides.some((side) => side.busy)) compare();
    },
  };
}
