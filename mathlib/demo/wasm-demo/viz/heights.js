// From a table of heights to a picture of land, step by step. The reader can paint the heights.

import { colors, fade, mix, rgb } from "../../demos/js/view.js";
import { caption, choice, controls, h, player, readouts } from "../../demos/js/ui.js";
import { Terrain, WIDE, gray } from "./terrain.js";

/** Squares for each unit of the map, which is 4 × 3 units large. */
const SIZES = [2, 4, 8, 16];
const LANDS = [["hills", "Hills and lakes"], ["waves", "Waves"], ["cliff", "A cliff"], ["flat", "Flat, for painting"]];
const PALETTES = [["land", "Land"], ["viridis", "Viridis"], ["height", "Blue to yellow"]];
const [HEIGHTS, TRIANGLES, NORMALS, LIGHT, COLORS, FINER] = [0, 1, 2, 3, 4, 5];
const LEVELS = 9;
const BRUSH = 0.42;
/** Height that the brush adds in a second. */
const SPEED = 0.55;
const WINDS = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
const number = (n) => n.toLocaleString("en-US");

export function mount(root, lib) {
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const view = new Terrain(left, "The land. With a brush, the pointer raises or lowers it.", {});
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 3.2, onChange: (step) => {
    // The last step shows the same with many more points, and the way back takes them away again.
    if (step === FINER && before < FINER) [kept, points.value] = [points.value, SIZES.length - 1];
    else if (step < FINER && before === FINER && kept !== null) points.value = kept;
    before = step;
    build();
  } });

  const land = controls(side).select("Heights", LANDS, "hills", () => {
    strokes = [];
    build();
  });
  side.append(h("h3", {}, "Pointer on the land"));
  const tool = choice(side, "Pointer on the land", [["look", "Look"], ["raise", "Raise"], ["lower", "Lower"]], "look", (id) => {
    view.canvas.classList.toggle("paint", id !== "look");
    view.dirty = true;
  });
  const row = controls(side);
  const points = row.slider("Points", { min: 0, max: SIZES.length - 1, value: view.width < 480 ? 0 : 1, format: (i) => `${WIDE * SIZES[i] + 1} × ${3 * SIZES[i] + 1}` }, () => {
    kept = null;
    build();
  });
  const from = row.slider("Sun from", { min: 0, max: 350, step: 5, value: 315, format: (v) => WINDS[Math.round(v / 45) % 8] }, () => change());
  const high = row.slider("Sun height", { min: 10, max: 90, step: 5, value: 50, format: (v) => `${v}°` }, () => change());
  const palette = controls(side).select("Colors", PALETTES, "land", () => change());
  const lines = controls(side).toggle("Lines of equal height", true, () => change());
  const out = readouts(side, { points: "Points", triangles: "Triangles", light: "Darkest and brightest" });

  let map = null;
  let triangles = [];
  /** Every dab of the brush, so that a table with more points gets the same painting. */
  let strokes = [];
  let pointer = null;
  let hover = null;
  let before = 0;
  let kept = null;

  /** Makes the table again. */
  function build() {
    const cells = SIZES[points.value];
    const next = new lib.WasmHeightMap(land.value, WIDE * cells + 1, 3 * cells + 1, WIDE);
    for (const stroke of strokes) next.raise(...stroke);
    map?.free();
    map = next;
    triangles = map.triangles();
    change();
  }

  function change() {
    const cells = SIZES[points.value];
    view.setTable(cells, map.heights());
    const light = map.light(...sun());
    out.set({
      points: `${number(light.length)}`,
      triangles: number(triangles.length / 3),
      light: steps.step < LIGHT ? "–" : `${Math.round(100 * light.reduce((a, b) => Math.min(a, b)))}% to ${Math.round(100 * light.reduce((a, b) => Math.max(a, b)))}%`,
    });
    explain(cells);
    view.dirty = true;
  }

  function sun() {
    const [a, b] = [from.value, high.value].map((v) => (v * Math.PI) / 180);
    return [Math.sin(a) * Math.cos(b), Math.cos(a) * Math.cos(b), Math.sin(b)];
  }

  function explain(cells) {
    const cliff = land.value === "cliff";
    say([
      "A table with one height for each point, and nothing else. From above it is a gray picture: black is low, white is high. Many games store their land in such a picture.",
      `Connect each point with its neighbors: every square becomes two triangles, here in blue and orange. But all of them have the same color, so without the lines you could not see the shape.${cliff ? " At the cliff, the triangles are stretched, because there are no points in between." : ""}`,
      "For light, we have to know how the ground is tilted. The normal is a direction that points straight away from it. On flat ground it points up, and from above you see only a dot. The lines get longer where it is steep.",
      `Light that comes along the normal is full, light from the side is weak, and behind that it is dark. That is all it takes to see the shape. ${from.value > 100 && from.value < 260 ? "From above, light from the south can turn hills into holes. Do you see it?" : "Maps have their sun in the north west by habit. Try the south, from above: hills may look like holes."}`,
      `Then a color for each height, times the light.${lines.checked ? " A line connects places of the same height. Where the lines are close together, it is steep." : ""}`,
      `Exactly the same steps, but with ${number(view.heights.length)} points instead of a few. ${cliff ? "Now the cliff is steeper, but it can never be vertical, and nothing can hang over." : "Pick a brush and paint your own land."}`,
    ][steps.step]);
  }

  function draw() {
    const { step } = steps;
    view.start();
    if (step === HEIGHTS) {
      if (view.flat) view.cellsOf(gray);
      else view.pins(gray);
    } else if (step <= NORMALS) {
      view.surface(rgb(mix(colors.stage, colors.ink, 0.16)));
      if (step === TRIANGLES) square();
      view.edges(triangles, fade(colors.ink, step === TRIANGLES ? 0.6 : 0.22), 1.1);
      if (step === NORMALS) view.normals(map.normals(), 0.24, colors.s2);
    } else {
      view.surface(shade(step));
      view.walls();
      if (step >= COLORS && lines.checked) contours();
      view.sun(sun());
    }
    if (hover && tool.value !== "look") view.circle(hover, BRUSH, { stroke: colors.ink, width: 1.6, lift: 6 });
    view.finish();
  }

  /** Red, green and blue at each corner. */
  function shade(step) {
    const light = map.light(...sun());
    const paint = step >= COLORS ? map.colors(palette.value) : null;
    // A bit of light comes from the sky, also into the dark places.
    return Float32Array.from({ length: 3 * light.length }, (_, i) => Math.min(255, (paint ? paint[i] : 215) * (0.32 + 0.8 * light[Math.floor(i / 3)])));
  }

  /** The two triangles of the square in the middle. */
  function square() {
    const { columns, rows } = view;
    const k = Math.floor(0.62 * rows) * columns + Math.floor(columns / 2);
    const at = triangles.findIndex((corner, i) => i % 6 === 0 && corner === k);
    [colors.s1, colors.s2].forEach((color, n) => {
      const seen = [0, 1, 2].map((i) => view.project(view.corner(triangles[at + 3 * n + i])));
      view.add(seen.reduce((sum, p) => sum + p[2], 0) / 3 + 4 * view.lift, (c) => {
        c.beginPath();
        for (const [x, y] of seen) c.lineTo(x, y);
        c.closePath();
        c.fillStyle = fade(color, 0.85);
        c.fill();
      });
    });
  }

  function contours() {
    const ends = map.contours(LEVELS);
    view.pieces(Array.from({ length: ends.length / 4 }, (_, i) => [[ends[4 * i], ends[4 * i + 1], 0], [ends[4 * i + 2], ends[4 * i + 3], 0]]), "rgba(10, 20, 30, 0.45)", 1.1);
  }

  const { canvas } = view;
  const place = (e) => (view.meets(e) ? view.unproject(e).slice(0, 2) : null);
  canvas.addEventListener("pointerdown", (e) => {
    // Beside the land, the pointer turns the picture.
    if (tool.value === "look" || !place(e)) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    pointer = hover = place(e);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (tool.value === "look") return;
    hover = place(e);
    if (pointer) pointer = hover ?? pointer;
    view.dirty = true;
  });
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => {
    pointer = null;
    view.busy = false;
  });
  canvas.addEventListener("pointerleave", () => {
    hover = null;
    view.dirty = true;
  });

  steps.setMax(FINER);
  build();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (pointer) {
        const stroke = [...pointer, BRUSH, (tool.value === "raise" ? 1 : -1) * SPEED * Math.min(dt, 0.05)];
        strokes.push(stroke);
        map.raise(...stroke);
        change();
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
