// The eye of a camera moves away until all rays are parallel, and its picture becomes orthographic.

import { View, colors } from "../../demos/js/view.js";
import { label } from "../../demos/js/plot.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../../demos/js/ui.js";
import { Camera, Glide, OBJECTS, dragToTurn, drawCamera, num, project } from "./scene.js";
import { drawPhoto, drawWorld, fitCamera, pixel } from "./world.js";

const VIEWS = {
  free: ["Like a photo", { around: 32, height: 24 }],
  front: ["Front", { around: 0, height: 0 }],
  side: ["Side", { around: 90, height: 0 }],
  top: ["Top", { around: 0, height: 90 }],
  isometric: ["Isometric", { around: 45, height: 35.264 }],
};
const TEXTS = {
  free: "The eye is infinitely far away, and all rays are parallel. Edges with the same length and direction are equally long in the picture, no matter how far away they are.",
  front: "Exactly from the front, one sees no side and no top of a box. Widths and heights are true, so one can measure them in the picture.",
  side: "Exactly from the side, the picture shows depths and heights, and leaves out the widths.",
  top: "A floor plan. Widths and depths are true, and nothing tells how high a thing is.",
  isometric: "Isometric: the camera looks along the diagonal of a cube. Lengths in all three directions are shortened equally, to 82%. Many games and building plans are drawn like this.",
};
const ROOM = [7.6, 5.6];
/** How far behind the camera the picture from outside still shows an eye. */
const FAR_AWAY = 9;

/** An upper edge of both blue boxes, on the side of the camera. It lies as flat in the picture as possible. */
function edges({ right, back }) {
  const wide = Math.abs(right[0]) >= Math.abs(right[2]);
  return OBJECTS.slice(0, 2).map(({ center: [x, , z], corners }) => {
    const [half, top] = [corners[6][0] - x, corners[6][1]];
    const front = half * (Math.sign(wide ? back[2] : back[0]) || 1);
    return [-half, half].map((s) => (wide ? [x + s, top, z + front] : [x + front, top, z + s]));
  });
}

export function mount(root, lib) {
  // It looks between both blue boxes.
  const camera = new Camera({ target: [-0.9, 0.7, -1.2], near: 1.9, far: 10.5, fov: 42 });
  const from = choice(root, "Look from", Object.entries(VIEWS).map(([id, [name]]) => [id, name]), "free", (id) => {
    const goal = VIEWS[id][1];
    const around = camera.around + ((((goal.around - camera.around + 180) % 360) + 360) % 360) - 180;
    turn.to({ around: camera.around, height: camera.height, yaw: outside.yaw, pitch: outside.pitch }, { around, height: goal.height, ...aside(around, goal.height) });
    kind = id;
  });
  const split = h("div", { class: "main-side camera-split" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const outside = new View(stage(left, "A camera from outside, with red rays from both ends of two equally long edges. The farther the eye moves away, the more parallel the rays are, and the pyramid of the view becomes a box.", "outside"), {
    target: [-0.6, 0.6, -0.6], fit: ROOM, yaw: -0.3, pitch: 0.4,
  });
  legend(left, [["ink", "Eye"], ["s1", "What it sees, with the picture on the near plane"], ["bad", "Two edges of the same length, and their rays"]]);
  right.append(h("h3", {}, "The picture"));
  const own = new View(stage(right, "The picture of the camera with the two red edges. Drag to look from another side.", "own"), { flat: true });
  const row = controls(right);
  const button = row.button("Move the eye away", () => lens.to({ lens: camera.lens }, { lens: Number(camera.lens < 0.5) }));
  const away = row.slider("Distance of the eye", { min: 0, max: 1, step: 0.005, value: 0, format: (v) => (v === 1 ? "∞" : num(camera.distance / (1 - v))) }, (v) => {
    lens.stop();
    camera.set({ lens: v });
  });
  const out = readouts(right, { fov: "Field of view", ratio: "The edge behind looks" });
  const say = caption(root);

  let kind = "free";
  let dirty = true;
  /** Where to look at the camera from, to see its rays from the side. */
  const aside = (around, height) => ({ yaw: ((around - 50) * Math.PI) / 180, pitch: height > 60 ? 0.25 : 0.4 });
  const lens = new Glide((values) => camera.set(values), 3);
  const turn = new Glide(({ around, height, yaw, pitch }) => {
    camera.set({ around, height });
    Object.assign(outside, { yaw, pitch });
  });
  Object.assign(outside, aside(camera.around, camera.height));
  camera.follow(() => {
    away.value = camera.lens;
    dirty = true;
  });
  dragToTurn(own.canvas, camera, () => {
    turn.stop();
    from.value = kind = "free";
  });

  function drawOutside(now, pair) {
    const view = outside;
    fitCamera(view, now.place, ROOM);
    view.clear();
    drawWorld(view, lib, now);
    const behind = Math.min(camera.eyeDistance - camera.distance, FAR_AWAY);
    for (const edge of pair) {
      for (const p of edge) view.line(now.rayStart(p, behind), p, colors.bad, 1.4, { lift: 0.4 });
      view.line(...edge, colors.bad, 4, { lift: 2 });
      view.line(...project(lib, now.both, edge).map(now.onNear), colors.bad, 2.5, { lift: 1 });
    }
    if (behind < FAR_AWAY) drawCamera(view, now.rayStart(camera.target, behind), now);
    view.flush();
  }

  /** The length of an edge in the picture, in heights of the picture. */
  function drawEdge(now, edge, name) {
    const [a, b] = project(lib, now.both, edge).map((p) => pixel(own, p));
    const c = own.context;
    c.beginPath();
    c.moveTo(...a);
    c.lineTo(...b);
    c.strokeStyle = colors.bad;
    c.lineWidth = 4;
    c.lineCap = "round";
    c.stroke();
    const size = Math.hypot(b[0] - a[0], b[1] - a[1]) / own.height;
    const top = Math.min(a[1], b[1]);
    label(c, (a[0] + b[0]) / 2, top > 24 ? top - 9 : Math.max(a[1], b[1]) + 20, name, { color: colors.bad, align: "center" });
    return size;
  }

  function draw() {
    const now = camera.look(lib);
    const pair = edges(now);
    drawOutside(now, pair);
    Object.assign(own.canvas.style, { aspectRatio: String(camera.aspect), width: "100%" });
    drawPhoto(own, lib, now);
    const [front, rear] = [["front", 0], ["behind", 1]].map(([name, i]) => drawEdge(now, pair[i], name));
    const percent = Math.round((100 * rear) / front);
    const flat = camera.lens === 1;
    out.set({
      fov: flat ? "0°" : `${num((360 / Math.PI) * Math.atan(camera.size / 2 / camera.eyeDistance), 2)}°`,
      ratio: percent === 100 ? "equally long" : `${percent}% as long`,
    });
    button.textContent = camera.lens < 0.5 ? "Move the eye away" : "Bring the eye back";
    if (flat) say(TEXTS[kind]);
    else if (camera.lens > 0.01) say(`The eye is ${num(camera.eyeDistance)} away from the middle of the scene now, and the lens zooms in, so that the middle keeps its size. The rays get more and more parallel.`);
    else say(`A perspective: all rays meet in the eye. Both red edges have the same length, but the rays of the farther one are closer together. So it is only ${percent}% as long in the picture.`);
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      lens.step(dt);
      turn.step(dt);
      if (dirty || outside.dirty || own.dirty) draw();
      dirty = outside.dirty = own.dirty = false;
    },
  };
}
