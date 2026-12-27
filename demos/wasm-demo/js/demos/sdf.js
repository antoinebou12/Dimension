// Distance fields: a slice with distances, sphere tracing, a ball contact, and a rendered image.

import { View, colors, diverging, draggable, fade, rgb } from "../view.js";
import { caption, choice, controls, digits, legend, millimeters, readouts, stage } from "../ui.js";
import { normalize, scale, sub } from "../math.js";

const KINDS = [["smooth", "Box and ball, melted together"], ["union", "Box and ball"], ["difference", "Box minus ball"], ["rounded", "Rounded box"], ["ring", "Ring"]];
const RESOLUTIONS = ["exact", 8, 12, 16, 24, 32, 64];
const HALF_WIDTH = 2.7;

export function mount(root, { Field }) {
  const kind = choice(root, "Shape", KINDS, "smooth", () => rebuild());
  const row = document.createElement("div");
  row.className = "main-side";
  row.style.gridTemplateColumns = "minmax(0, 1.7fr) minmax(0, 1fr)";
  root.append(row);
  const [left, right] = [0, 1].map(() => row.appendChild(document.createElement("div")));
  const view = new View(stage(left, "A slice through the distance field with a ray and a ball that you can drag"), { flat: true, fit: [HALF_WIDTH, 0.5] });
  const picture = stage(right, "The same shape in 3D, drawn by sphere tracing");
  legend(root, [["high", "Outside"], ["low", "Inside"], ["s2", "Ball"], ["s3", "Contact"]]);
  const say = caption(root);
  const bar = controls(root);
  const blend = bar.slider("Rounding", { min: 0, max: 0.8, step: 0.05, value: 0.4, format: (v) => `${v.toFixed(2)} m` }, () => rebuild());
  const grid = bar.slider("Grid", { min: 0, max: 6, value: 0, format: (i) => (i ? `${RESOLUTIONS[i]}³ samples` : "exact formula") }, () => rebuild());
  const heat = bar.toggle("Color the picture by steps", false, () => (dirty = true));
  const numbers = readouts(root, { steps: "Steps of the ray", ball: "Ball to surface", pixels: "Average steps per pixel" });

  const points = { eye: [-2.3, 1.05, 0], aim: [-1.35, 0.68, 0], ball: [1.35, -0.65, 0], part: [0.55, 0.45, 0] };
  const RADIUS = 0.22;
  const PIXELS = 170;
  let field = null;
  let image = null;
  let dirty = true;
  let yaw = 0.5;

  draggable(view, () => [
    { at: points.eye, move: (p) => (points.eye = p) },
    { at: points.aim, move: (p) => (points.aim = p) },
    { at: points.ball, move: (p) => (points.ball = p) },
    ...(["ring", "rounded"].includes(kind.value) ? [] : [{ at: points.part, move: (p) => ((points.part = p), rebuild()) }]),
  ]);

  function rebuild() {
    field?.free();
    field = new Field(kind.value, points.part[0], points.part[1], blend.value);
    if (grid.value) {
      const sampled = field.grid(RESOLUTIONS[grid.value]);
      field.free();
      field = sampled;
    }
    image = null;
    dirty = true;
  }

  function slice() {
    const w = 320;
    const hgt = Math.max(2, Math.round((w * view.height) / view.width));
    const values = field.slice(w, hgt, HALF_WIDTH);
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [w, hgt];
    const c = canvas.getContext("2d");
    const data = c.createImageData(w, hgt);
    const table = Array.from({ length: 65 }, (_, i) => {
      const n = parseInt(diverging(((i - 32) / 32) * 0.75).slice(1), 16);
      return [n >> 16, (n >> 8) & 255, n & 255];
    });
    values.forEach((d, i) => {
      // Bands of 0.2 m, darker right at their edge, look like the contour lines of a map.
      const color = table[Math.max(0, Math.min(64, Math.round(32 + 32 * Math.max(-1, Math.min(1, d / 1.6)))))];
      const band = Math.abs(d / 0.2 - Math.round(d / 0.2)) < 0.07 ? 0.86 : 1;
      data.data.set([color[0] * band, color[1] * band, color[2] * band, 255], 4 * i);
    });
    c.putImageData(data, 0, 0);
    image = canvas;
  }

  function render() {
    const ratio = picture.clientWidth / picture.clientHeight || 1;
    const [w, hgt] = [Math.round(PIXELS * ratio), PIXELS];
    const bytes = field.render(w, hgt, yaw, -0.45);
    if (picture.width !== w || picture.height !== hgt) [picture.width, picture.height] = [w, hgt];
    const c = picture.getContext("2d");
    const data = c.createImageData(w, hgt);
    const [base, stageColor, few, many] = [colors.s1, colors.stage, colors["seq-0"], colors["seq-1"]].map(rgb);
    let total = 0;
    for (let i = 0; i < w * hgt; i++) {
      const [shade, steps] = [bytes[2 * i] / 255, bytes[2 * i + 1]];
      total += steps;
      const t = Math.min(1, steps / 40);
      for (let k = 0; k < 3; k++)
        data.data[4 * i + k] = heat.checked ? few[k] + (many[k] - few[k]) * t : shade ? Math.min(255, base[k] * (0.25 + 1.05 * shade)) : stageColor[k];
      data.data[4 * i + 3] = 255;
    }
    c.putImageData(data, 0, 0);
    numbers.set({ pixels: digits(total / (w * hgt), 2) });
  }

  function draw() {
    if (!image) slice();
    view.clear();
    view.context.imageSmoothingEnabled = true;
    view.context.drawImage(image, 0, 0, view.width, view.height);

    const march = field.march(points.eye, sub(points.aim, points.eye), 60);
    const count = march.length / 4;
    for (let i = 0; i < count; i++) {
      const [x, y, , d] = march.subarray(4 * i, 4 * i + 4);
      if (d > 0.012 && Math.abs(x) < 4) {
        const [sx, sy, , k] = view.project([x, y, 0]);
        view.push(2, (c) => {
          c.beginPath();
          c.arc(sx, sy, d * k, 0, 7);
          c.strokeStyle = fade(colors.ink, 0.55);
          c.lineWidth = 1.2;
          c.stroke();
        });
      }
      view.dot([x, y, 0], 3, colors.ink, { ring: false, lift: 4 });
    }
    const end = march.subarray(4 * (count - 1));
    view.line(points.eye, [end[0], end[1], 0], colors.ink, 1.8, { lift: 3 });
    view.dot(points.eye, 8, colors.ink, { lift: 6 });
    view.dot(points.aim, 6, colors.ink, { lift: 6 });
    view.text(points.eye, "ray", { dy: -12 });
    if (!["ring", "rounded"].includes(kind.value)) {
      view.dot(points.part, 6, colors.muted, { lift: 6 });
      view.text(points.part, "move", { dy: -10 });
    }

    const contact = field.contact(points.ball, RADIUS, 10);
    view.ball(points.ball, RADIUS, colors.s2);
    if (contact.length) {
      const [on, surface] = [[...contact.subarray(3, 6)], [...contact.subarray(6, 9)]];
      view.line(on, surface, colors.s3, 3, { lift: 5 });
      view.dot(surface, 5, colors.s3, { lift: 6 });
      if (contact[9] < 0) view.arrow(on, scale(normalize([-contact[0], -contact[1], 0]), 0.45), colors.s3, 3, 7);
    }
    view.flush();
    const hit = Math.abs(end[3]) < 2e-3;
    numbers.set({ steps: count, ball: contact.length ? millimeters(contact[9]) : "–" });
    say(`Each circle shows how far the ray may jump. ${hit ? `It reached the surface after ${count} steps.` : `It left the scene after ${count} steps.`} ${contact[9] < 0 ? "The ball overlaps the shape, and the arrow points straight out along the gradient." : "Drag the orange ball into the shape to get a contact."}`);
  }

  rebuild();
  let wait = 0;
  return {
    redraw: () => ((image = null), (dirty = true)),
    frame(dt) {
      if (view.dirty) image = null;
      if (dirty || view.dirty) draw();
      wait -= dt;
      if (dirty || wait <= 0) {
        // Ten pictures per second are plenty for a slow turn.
        if (!matchMedia("(prefers-reduced-motion: reduce)").matches) yaw += 0.03;
        render();
        wait = 0.1;
      }
      dirty = view.dirty = false;
    },
  };
}
