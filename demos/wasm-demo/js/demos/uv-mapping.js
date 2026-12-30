// A model with a checkerboard next to its flat map. It unfolds, and a triangle is marked in both.

import { MAPS, MODELS, PAINTS, drawMap, modelOptions, onScreen, paintOf, square, times, underPixel, underPlace, unpackAtlas } from "../atlas.js";
import { pointer, sheet } from "../flat.js";
import { count, percent } from "../mesh.js";
import { Textured, checker } from "../textured.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { View, colors } from "../view.js";

/** Seconds to unfold, to look at the map, and to fold again. */
const TRIP = [2.4, 0.9, 2.2];
const smooth = (t) => t * t * (3 - 2 * t);

export function mount(root, { UvAtlas }) {
  const model = choice(root, "Model", modelOptions, "duck", () => build());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "pair" }, left, right));
  const canvas = stage(left, "A model with a checkerboard, which can unfold to its flat map", "grab tall");
  const view = new View(canvas, { target: [0, 0.32, 0], fit: [1.75, 1.3], yaw: 0.45, pitch: 0.25 });
  const map = sheet(right, "The flat map of the model", "tall");
  const say = caption(root);

  const row = controls(root);
  const kind = row.select("Map", MAPS, "unwrap", () => build());
  const paint = row.select("Colors", PAINTS, "board", () => color());
  const fold = row.slider("Unfold", { min: 0, max: 100, value: 0, format: (v) => `${v} %` }, () => {
    trip = null;
    dirty = true;
  });
  const seams = row.toggle("Seams", true, () => (dirty = true));
  row.button("Unfold and back", () => (trip = 0));
  const out = readouts(root, {
    triangles: "Triangles",
    charts: "Charts",
    seams: "Length of the seams",
    angles: "Mean stretch of the angles",
    twice: "Used twice or more",
    used: "Used part of the picture",
  });

  const drawer = new Textured();
  const [skin, lines] = [drawer.layer(), drawer.layer()];
  const picture = checker();
  skin.picture(picture);
  let atlas = null;
  let chosen = [];
  let held = false;
  let trip = null;
  let dirty = true;

  function build() {
    const { target, fit } = MODELS[model.value];
    Object.assign(view, { target, fit });
    view.resize();
    atlas = unpackAtlas(new UvAtlas(model.value, kind.value, 57));
    skin.set(atlas.positions, atlas.uvs, atlas.triangles);
    lines.edges(atlas.positions, atlas.uvs, atlas.borders);
    [chosen, held] = [[], false];
    const { numbers } = atlas;
    out.set({
      triangles: count(numbers.count),
      charts: count(numbers.charts),
      seams: `${digits(numbers.seams, 2)} × the size`,
      angles: times(numbers.angles),
      twice: percent(numbers.twice),
      used: percent(numbers.used),
    });
    color();
  }

  function color() {
    skin.tint(paintOf(atlas, paint.value));
    dirty = true;
  }

  /** The unfolded map fills the stage. */
  const side = () => Array(2).fill((1.9 * Math.min(view.width, view.height)) / 2 / view.scale);

  function choose(found, hold = false) {
    if (held && !hold) return;
    held = hold && found.length > 0;
    if (found.join() === chosen.join()) return;
    chosen = found;
    dirty = true;
  }
  const onModel = (e) => underPixel(view, atlas, pointer(view, e), fold.value / 100, side());
  const onMap = (e) => underPlace(atlas, square(map).from(pointer(map, e)));
  for (const [stageCanvas, find] of [[canvas, onModel], [map.canvas, onMap]]) {
    let start = null;
    stageCanvas.addEventListener("pointerdown", (e) => (start = [e.clientX, e.clientY]));
    stageCanvas.addEventListener("pointermove", (e) => e.buttons === 0 && choose(find(e)));
    stageCanvas.addEventListener("pointerup", (e) => {
      if (start && Math.hypot(e.clientX - start[0], e.clientY - start[1]) < 5) choose(find(e), true);
      start = null;
    });
    stageCanvas.addEventListener("pointerleave", () => choose([]));
  }

  function explain() {
    if (!chosen.length) return "Point at a triangle in one of the pictures to find it in the other one. A click holds it.";
    if (chosen.length > 1) return `${chosen.length} triangles use this place of the picture. Paint on one of them, and it shows up on all.`;
    const [angles, size] = atlas.stretch.subarray(2 * chosen[0], 2 * chosen[0] + 2);
    const bent = angles > 100 ? "The map squeezes it to a line" : `The map stretches it ${digits(angles, 3)} times more in one direction than in the other`;
    return `Triangle ${count(chosen[0] + 1)} of chart ${atlas.charts[chosen[0]] + 1}. ${bent}, and it gets ${digits(size, 2)} times as much room as usual.`;
  }

  function draw() {
    const t = smooth(fold.value / 100);
    const flat = side();
    view.clear();
    const parts = [{ layer: skin }];
    if (seams.checked) parts.push({ layer: lines, lift: 0.002, color: colors.ink, width: 2 });
    drawer.draw(view, parts, { flatness: t, side: flat });
    for (const triangle of chosen) {
      const p = [0, 1, 2].map((k) => onScreen(view, atlas, atlas.triangles[3 * triangle + k], t, flat));
      view.push(1e3, (c) => {
        c.beginPath();
        p.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
        c.closePath();
        [c.fillStyle, c.strokeStyle, c.lineWidth, c.lineJoin] = [colors.bad, colors.bad, 4, "round"];
        c.fill();
        c.stroke();
      });
    }
    view.flush();
    drawMap(map, atlas, { paint: paintOf(atlas, paint.value), picture, chosen });
    say(explain());
    dirty = false;
  }

  build();
  if (!matchMedia("(prefers-reduced-motion: reduce)").matches) trip = -0.8;

  return {
    redraw: color,
    frame(dt) {
      if (trip !== null) {
        trip += dt;
        const [out, rest, back] = TRIP;
        const t = trip < out ? trip / out : trip < out + rest ? 1 : 1 - (trip - out - rest) / back;
        fold.value = Math.round(100 * Math.max(0, Math.min(1, t)));
        if (trip > out + rest + back) trip = null;
        dirty = true;
      }
      if (dirty || view.dirty || map.dirty) {
        view.dirty = map.dirty = false;
        draw();
      }
    },
  };
}
