// The camera from outside, and next to it the picture that it takes.

import { View, colors, draggable, fade } from "../../demos/js/view.js";
import { label } from "../../demos/js/plot.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../../demos/js/ui.js";
import { CORNERS, Glide, RANGES, camera, dragToTurn, drawCamera, matchingSize, num, project } from "./scene.js";
import { drawPhoto, drawWorld, fitCamera, pixel } from "./world.js";

const LOOK = { around: 32, height: 24 };
const PRESETS = {
  normal: ["Normal", { fov: 34, near: 2.4, far: 11, distance: 6.5, ...LOOK }],
  wide: ["Wide angle", { fov: 80, near: 0.8, far: 9, distance: 3.6, ...LOOK, lens: 0 }],
  tele: ["Telephoto", { fov: 14, near: 5, far: 18, distance: 12, ...LOOK, lens: 0 }],
  near: ["Near plane cuts", { fov: 34, near: 4.4, far: 11, distance: 5, ...LOOK }],
  far: ["Far plane cuts", { fov: 34, near: 2.4, far: 6.5, distance: 6.5, ...LOOK }],
};
const SLIDERS = { fov: "Field of view", size: "Height of the picture", near: "Near plane", far: "Far plane", distance: "Distance", around: "Around", height: "Height" };
const ROOM = [6.9, 4.9];

export function mount(root, lib) {
  const lens = choice(root, "Lens", [["perspective", "Perspective"], ["orthographic", "Orthographic"]], "perspective", (kind) => {
    if (camera.lens === 0) camera.set({ size: matchingSize(camera) });
    glide.to({ lens: camera.lens }, { lens: Number(kind === "orthographic") });
  });
  const preset = choice(root, "Camera", Object.entries(PRESETS).map(([id, [name]]) => [id, name]), "normal", (id) => {
    glide.stop();
    camera.set(PRESETS[id][1]);
    camera.set({ size: matchingSize(camera), lens: Math.round(camera.lens) });
    fit();
  });
  const split = h("div", { class: "main-side camera-split" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const outside = new View(stage(left, "The scene from outside: a camera, the space that it sees as a see-through pyramid or box between the near and the far plane, and solid objects. The parts outside of it are gray. Drag to turn, or drag the camera.", "outside"), {
    target: [-0.3, 0.6, 0.3], fit: ROOM, yaw: -0.3, pitch: 0.4,
  });
  outside.canvas.id = "canvas-camera-outside";
  legend(left, [["ink", "Camera, drag it"], ["s1", "What it sees, with the picture on the near plane"], ["shape", "Outside, the camera does not see it"], ["bad", "Rays to four corners"]]);

  right.append(h("h3", {}, "What the camera sees"));
  const own = new View(stage(right, "The picture of the camera. Drag to move the camera around.", "own"), { flat: true });
  own.canvas.id = "canvas-camera-own";
  const row = controls(right);
  const sliders = Object.fromEntries(Object.entries(SLIDERS).map(([key, name]) => {
    const [min, max, step, unit] = RANGES[key];
    return [key, row.slider(name, { min, max, step, value: camera[key], format: (v) => `${num(v)}${unit}` }, (v) => { camera.set({ [key]: v }); fit(); })];
  }));
  const shapeOf = row.select("Shape of the picture", [["1", "Square"], ["1.3333", "4 : 3"], ["1.6", "16 : 10"], ["2.35", "Cinema"]], "1.6", (v) => camera.set({ aspect: Number(v) }));
  const out = readouts(right, { seen: "Objects in the picture" });
  const say = caption(root);
  const glide = new Glide((values) => camera.set(values));
  const fit = () => fitCamera(outside, camera.look(lib).place, ROOM);
  let dirty = true;

  camera.follow(() => {
    for (const [key, slider] of Object.entries(sliders)) slider.value = camera[key];
    const flat = camera.lens > 0.5;
    sliders.fov.input.parentElement.hidden = flat;
    sliders.size.input.parentElement.hidden = !flat;
    if (!glide?.goal) lens.value = flat ? "orthographic" : "perspective";
    Object.assign(own.canvas.style, { aspectRatio: String(camera.aspect), width: `min(100%, ${21 * camera.aspect}rem)` });
    preset.value = Object.entries(PRESETS).find(([, [, values]]) => Object.entries(values).every(([k, v]) => Math.abs(camera[k] - v) < 1e-6))?.[0];
    dirty = true;
  });

  function drawOutside(now) {
    const view = outside;
    view.clear();
    drawWorld(view, lib, now);
    for (const corner of now.nearPlane) view.line(now.rayStart(corner), corner, fade(colors.s1, 0.6), 1, { dash: [4, 4] });
    for (const { name, at } of CORNERS) {
      if (!lib.isInView(now.both, ...at)) continue;
      view.line(now.rayStart(at), at, colors.bad, 1.6, { lift: 0.4 });
      view.dot(at, 4, colors.bad, { lift: 2 });
      view.text(at, name, { color: colors.bad, dx: 6, dy: -6 });
      view.dot(now.onNear(project(lib, now.both, [at])[0]), 3, colors.bad, { ring: false, lift: 1 });
    }
    drawCamera(view, now.place, now);
    view.flush();
  }

  function drawOwn(now) {
    drawPhoto(own, lib, now);
    const c = own.context;
    for (const { name, at } of CORNERS) {
      if (!lib.isInView(now.both, ...at)) continue;
      const [x, y] = pixel(own, project(lib, now.both, [at])[0]);
      c.beginPath();
      c.arc(x, y, 3.5, 0, 7);
      c.fillStyle = colors.bad;
      c.fill();
      label(c, x + 6, y - 6, name, { color: colors.bad });
    }
  }

  function sentence(now) {
    const cut = now.objects.filter((o) => o.state === "cut");
    const nearest = Math.min(...now.objects[0].corners.map(now.depthOf));
    if (camera.lens > 0 && camera.lens < 1) return "The eye moves away and the lens zooms in, until all rays are parallel.";
    if (nearest < camera.near && now.objects[0].state !== "outside") return "The near plane goes through the box in the middle. Everything in front of the plane is missing in the picture, so one looks into the open box.";
    if (camera.lens === 1) return "All rays are parallel, and the pyramid is a box. Both blue boxes are equally large in the picture, although one is farther away. Change the distance: nothing gets larger or smaller.";
    if (camera.fov >= 65) return "A wide angle: the pyramid is broad and the camera stands close. The box in front gets large and the same box behind it small.";
    if (camera.fov <= 20) return "A long lens from far away: the pyramid is slim. Now both blue boxes look almost equally large, although one is much farther away.";
    if (cut.length) return `The ${list(cut.map((o) => o.name))} ${cut.length === 1 ? "is" : "are"} only partly inside of the frustum. The picture ends there, and the gray part is never drawn.`;
    return "Everything that lies inside of the pyramid is in the picture. Drag the camera, or turn this view to look at the pyramid from the side.";
  }
  const list = (names) => (names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0]);

  // Drag the camera itself in the outside view, or turn it around the scene in its own picture.
  draggable(outside, () => [{ at: camera.look(lib).place, reach: 34, move: (place) => camera.setPlace(place) }]);
  dragToTurn(own.canvas, camera);

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      glide.step(dt);
      if (!dirty && !outside.dirty && !own.dirty) return;
      const now = camera.look(lib);
      drawOutside(now);
      if (dirty || own.dirty) drawOwn(now);
      const seen = now.objects.filter((o) => o.state !== "outside").length;
      const cut = now.objects.filter((o) => o.state === "cut").length;
      out.set({ seen: `${seen} of ${now.objects.length}${cut ? `, ${cut} cut` : ""}` });
      if (dirty) say(sentence(now));
      dirty = outside.dirty = own.dirty = false;
      shapeOf.value = String(camera.aspect);
    },
  };
}
