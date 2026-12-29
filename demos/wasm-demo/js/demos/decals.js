// Decals on a duck and on the walls around it, projected in the shader or as clipped triangles.

import { View, colors, draggable } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { DecalPainter, MOST } from "../decals.js";
import { iconButton } from "../icons.js";
import { count, split } from "../mesh.js";
import { clickable } from "../surface.js";
import { vectors } from "../math.js";

/** In the order of the pictures in Rust. */
const PICTURES = [["hole", "Bullet hole"], ["sticker", "Sticker"], ["splash", "Paint"], ["squares", "Squares"]];
const WAYS = [["projected", "Projected in the shader"], ["mesh", "Mesh of clipped triangles"]];
/** Rays that place the first decals: a picture, its size and turn, and where the ray starts and goes. */
const FIRST = [
  [2, 1.5, 10, [-1.2, 0.75, 1], [-0.75, -0.25, -1]],
  [0, 0.42, 0, [1.35, 1.2, 1.5], [0, 0, -1]],
  [0, 0.5, 80, [1.72, 0.72, 1.5], [0, 0, -1]],
  [0, 0.36, 200, [1.5, 0.32, 1.5], [0, 0, -1]],
  [1, 0.62, 12, [-0.3, 0.06, 2], [0.1, 0, -1]],
];
const EDGES = [0, 1, 2, 3, 4, 5, 6, 7].flatMap((i) => [1, 2, 4].filter((bit) => !(i & bit)).map((bit) => [i, i | bit]));

export function mount(root, { DecalBox, DecalRoom, decalPictures }) {
  const way = choice(root, "How to draw it", WAYS, "projected", () => rebuild());
  const { left, right } = split(root);
  const view = new View(stage(left, "A duck in the corner of a room. A click puts a decal on it or on a wall.", "tall"), {
    target: [0.02, 0.45, 0.1], fit: [2.05, 1.5], yaw: 0.52, pitch: 0.24,
  });
  const say = caption(left);
  const picture = choice(right, "Picture", PICTURES, "sticker", (id) => change({ picture: number(id) }));
  const bar = controls(right);
  const size = bar.slider("Size", { min: 0.15, max: 1.6, step: 0.01, value: 0.62, format: (v) => v.toFixed(2) }, (v) => change({ size: v }));
  const turn = bar.slider("Turn", { min: -180, max: 180, step: 1, value: 12, format: (v) => `${v}°` }, (v) => change({ turn: v }));
  const depth = bar.slider("Depth of the box", { min: 0.05, max: 1.6, step: 0.01, value: 0.5, format: (v) => v.toFixed(2) }, (v) => change({ depth: v }));
  const gone = bar.slider("Gone at an angle of", { min: 30, max: 89, step: 1, value: 75, format: (v) => `${v}°` }, (v) => change({ gone: v }));
  const fades = bar.toggle("Fade with the angle", true, (on) => change({ fades: on }));
  const box = bar.toggle("Show the box", true, () => (dirty = true));
  const lines = bar.toggle("Show the triangles", true, () => (dirty = true));
  const lift = bar.slider("Lift", { min: 0, max: 0.02, step: 0.001, value: 0.004, format: (v) => v.toFixed(3) }, () => rebuild());
  iconButton(bar, "dice", "Put one somewhere", () => anywhere());
  iconButton(bar, "undo", "Take back", () => takeBack());
  const out = readouts(right, {
    decals: "Decals", touched: "Triangles in the box", pieces: "After clipping", area: "Area on the surface", time: "Time to clip",
  });

  const number = (id) => PICTURES.findIndex(([name]) => name === id);
  const room = new DecalRoom(44);
  const painter = new DecalPainter(view, room, decalPictures);
  const watch = new Stopwatch();
  const decals = [];
  let dirty = true;

  /** The box, and the clipped pieces if they are needed. */
  function build(decal) {
    decal.box?.free();
    painter.drop(decal.piece);
    const from = decal.fades ? 0.6 * decal.gone : 90;
    decal.box = new DecalBox(decal.point, decal.normal, new Float32Array([decal.size, decal.size, decal.depth]), decal.turn, from, decal.fades ? decal.gone : 90);
    decal.numbers = decal.box.numbers();
    const patch = watch.run(() => room.cut(decal.box, lift.value));
    Object.assign(decal, { touched: patch.touched, pieces: patch.triangles().length / 3, area: patch.area });
    decal.piece = way.value === "mesh" ? painter.upload(patch) : null;
    patch.free();
    dirty = true;
  }

  function rebuild() {
    decals.forEach(build);
    const mesh = way.value === "mesh";
    for (const control of [lift.input, lines]) control.disabled = !mesh;
    show();
  }

  function put(hit, look) {
    if (decals.length === MOST) remove(decals.shift());
    const decal = { point: hit.subarray(0, 3), normal: hit.subarray(3, 6), ...look };
    decals.push(decal);
    build(decal);
    show();
  }

  function remove(decal) {
    decal.box.free();
    painter.drop(decal.piece);
  }

  function takeBack() {
    if (decals.length) remove(decals.pop());
    show();
    dirty = true;
  }

  /** What the controls say. */
  const wanted = () => ({
    picture: number(picture.value), size: size.value, turn: turn.value, depth: depth.value, gone: gone.value, fades: fades.checked,
  });

  /** Changes the newest decal. */
  function change(what) {
    const last = decals.at(-1);
    if (!last) return;
    Object.assign(last, what);
    build(last);
    show();
  }

  const under = (event) => {
    const { origin, direction } = view.ray(event);
    return room.pick(new Float32Array(origin), new Float32Array(direction));
  };

  function anywhere() {
    const area = view.canvas.getBoundingClientRect();
    for (let i = 0; i < 100; i++) {
      const at = (start, long) => start + long * (0.15 + 0.7 * Math.random());
      const hit = under({ clientX: at(area.left, area.width), clientY: at(area.top, area.height) });
      if (hit.length) return put(hit, wanted());
    }
  }

  function show() {
    const last = decals.at(-1);
    out.set({
      decals: `${decals.length} of ${MOST}`,
      touched: last ? count(last.touched) : "–",
      pieces: last ? `${count(last.pieces)} triangles` : "–",
      area: last ? `${digits(last.area)} (picture ${digits(last.size ** 2)})` : "–",
      time: last ? `${digits(watch.value, 2)} ms` : "–",
    });
    if (!last) return say("Click on the duck, a wall or the floor to put a decal there.");
    if (way.value === "projected") {
      return say("The shader moves each pixel of the surface into the box and reads the picture there. It does not care about the triangles. Click anywhere for a new decal, or drag the orange dot.");
    }
    if (lift.value === 0) {
      return say("Without a lift, the pieces are exactly as deep as the surface. At each pixel, rounding decides which one is in front, and the picture gets torn. Turn the view to see it flicker.");
    }
    return say(`The box cuts ${count(last.touched)} triangles of the scene, and the pieces inside are drawn once more, ${lift.value.toFixed(3)} above the surface. Set the lift to 0 to see why.`);
  }

  function drawBox({ box }) {
    const corners = vectors(box.corners());
    // The bright side is the one with the slide, and it shines to the other side.
    for (const [a, b] of EDGES) {
      const front = (a & 4) && (b & 4);
      view.line(corners[a], corners[b], front ? colors.s2 : colors.ink, front ? 2.5 : 1.2, { dash: front ? undefined : [5, 4] });
    }
  }

  function draw() {
    dirty = view.dirty = false;
    view.clear();
    painter.draw(decals, { lines: lines.checked });
    const last = decals.at(-1);
    if (last && box.checked) drawBox(last);
    if (last) view.dot([...last.point], 6, colors.s2);
    view.flush();
  }

  draggable(view, () => {
    const last = decals.at(-1);
    if (!last) return [];
    const move = (_, event) => {
      const hit = under(event);
      if (!hit.length) return;
      Object.assign(last, { point: hit.subarray(0, 3), normal: hit.subarray(3, 6) });
      build(last);
      show();
    };
    return [{ at: [...last.point], reach: 16, move }];
  });
  clickable(view, (event) => {
    const hit = under(event);
    if (hit.length) put(hit, wanted());
  });

  for (const [kind, wide, angle, from, along] of FIRST) {
    const hit = room.pick(new Float32Array(from), new Float32Array(along));
    if (hit.length) put(hit, { picture: kind, size: wide, turn: angle, depth: 0.5, gone: 75, fades: true });
  }
  rebuild();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
    },
  };
}
