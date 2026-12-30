// Ink lines around a duck, live on the graphics card, from three buffers that a renderer has anyway.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { EdgePainter } from "../edge-painter.js";

const SHOW = [["0", "Drawing"], ["1", "Only the lines"], ["-", "Without lines"]];
const angle = (v) => 2 * Math.sin((v * Math.PI) / 360);
/** The buffers, with the smallest change that counts. */
const BUFFERS = [
  { name: "Color", about: "patterns", slider: { min: 0.02, max: 0.8, step: 0.02, value: 0.16, format: (v) => `${Math.round(100 * v)}%` }, limit: (v) => v },
  { name: "Distance", about: "outlines", slider: { min: 0.002, max: 0.1, step: 0.002, value: 0.012, format: (v) => `${(100 * v).toFixed(1)}%` }, limit: (v) => v },
  { name: "Normals", about: "corners", slider: { min: 5, max: 90, step: 1, value: 30, format: (v) => `${v}°` }, limit: angle },
];

export function mount(root, { EdgeFilter, edgeScene }) {
  const show = choice(root, "Picture", SHOW, "0", () => explain());
  const canvas = stage(root, "A duck, a box and a ring with ink lines around them. Drag to turn.", "tall");
  const view = new View(canvas, { target: [0, 0.07, 0.1], fit: [2.1, 1.5], yaw: 0.55, pitch: 0.3 });
  legend(root, [["s1", "From color"], ["s2", "From distance"], ["s3", "From normals"]]);
  const say = caption(root);

  const cards = h("div", { class: "triple" });
  root.append(cards);
  for (const buffer of BUFFERS) {
    const card = h("div");
    cards.append(card);
    buffer.view = new View(stage(card, `The buffer with the ${buffer.name.toLowerCase()} and the lines that it gives`, "small"), { flat: true });
    const bar = controls(card);
    buffer.on = bar.toggle(`${buffer.name}: ${buffer.about}`, true, () => explain());
    buffer.least = bar.slider("Smallest change", buffer.slider, () => (dirty = true));
  }

  const bar = controls(root);
  const operator = bar.select("Compare with", [["sobel", "Sobel: 8 neighbors"], ["roberts", "Roberts cross: 4 pixels"]], "sobel", () => (dirty = true));
  const width = bar.slider("Width of the lines", { min: 1, max: 6, value: 2, format: (v) => `${v} px` }, () => (dirty = true));
  const bends = bar.toggle("Forgive flat surfaces", true, () => explain());
  const cartoon = bar.toggle("Cartoon light", true, () => (dirty = true));
  const turning = bar.toggle("Keep turning", !matchMedia("(prefers-reduced-motion: reduce)").matches);
  iconButton(bar, "check", "Compare with the Rust code", () => compare());
  const out = readouts(root, { speed: "Pictures per second", pixels: "Pixels per picture", wrong: "Pixels that differ from Rust", inked: "Pixels with a line" });

  const painter = new EdgePainter(view, edgeScene(56));
  let detail = 2;
  let dirty = true;
  let turn = 0;
  let late = 0;
  let time = 1 / 60;
  let frames = 0;

  function settings() {
    // Lines of Sobel reach to both sides, those of Roberts only to one.
    const reach = Math.max(1, Math.round((operator.value === "sobel" ? 0.5 : 1) * detail * width.value));
    return { operator: operator.value, reach, limits: BUFFERS.map(({ least, limit }) => limit(least.value)), bends: bends.checked, detail };
  }

  function explain() {
    dirty = true;
    const on = BUFFERS.filter((b) => b.on.checked).map((b) => b.name);
    if (show.value === "-" || !on.length) say("This is what the renderer draws without the second pass.");
    else if (!bends.checked && on.includes("Distance")) say("Now turn the picture until you look flat along the floor. It gets dark, because its distance changes a lot from pixel to pixel there, although nothing ends. The demo below shows why.");
    else if (show.value === "1" && on.length > 1) say("Blue: only the color changes. Green: the surface turns. Orange: the distance jumps, so one thing ends in front of another one.");
    else if (on.length === 3) say("Each buffer finds what the others miss. Switch them off one after the other. Drag the picture to turn it.");
    else if (on.join() === "Color") say("Color finds the tiles, the eye and the tape on the box. It cannot see where two things of the same color meet.");
    else if (on.join() === "Distance") say("Distance finds where one thing ends in front of another one. The edges of the box between two visible sides are missing or thin, because the distance has no jump there.");
    else if (on.join() === "Normals") say("Normals find the edges of the box, where the surface turns. The tiles are gone, because the floor has one normal.");
    else say(`Lines from ${on.join(" and ").toLowerCase()}.`);
  }

  function compare() {
    painter.render(settings());
    const { operator: name, reach, limits, bends: flat } = settings();
    const filter = new EdgeFilter(name, reach, new Float32Array(limits), flat);
    const { wrong, inked } = painter.compare(filter);
    filter.free();
    out.set({ wrong: `${(100 * wrong).toFixed(2)}%`, inked: `${(100 * inked).toFixed(1)}%` });
    dirty = true;
  }

  /** Fills a view with the middle of the picture. */
  function copy(to) {
    const { width: w, height: h2 } = painter.canvas;
    const scale = Math.max(to.width / w, to.height / h2);
    const [dw, dh] = [w * scale, h2 * scale];
    to.context.imageSmoothingQuality = "high";
    to.context.drawImage(painter.canvas, (to.width - dw) / 2, (to.height - dh) / 2, dw, dh);
  }

  function draw() {
    // While it only turns, one of the three small pictures is new in each frame.
    turn = (turn + 1) % 3;
    const all = dirty;
    dirty = view.dirty = false;
    painter.render(settings());
    BUFFERS.forEach(({ view: small, on }, i) => {
      if (!all && i !== turn && !small.dirty) return;
      small.dirty = false;
      small.clear();
      painter.show(2 + i);
      small.context.globalAlpha = on.checked ? 1 : 0.35;
      copy(small);
      small.context.globalAlpha = 1;
    });
    view.clear();
    const used = BUFFERS.map(({ on }) => (on.checked && show.value !== "-" ? 1 : 0));
    painter.show(show.value === "1" ? 1 : 0, { used, cartoon: cartoon.checked });
    copy(view);
    view.flush();
    out.set({ pixels: `${((painter.canvas.width * painter.canvas.height) / 1e6).toFixed(2)} million` });
  }

  explain();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (turning.checked && !view.canvas.matches(":active")) view.turn(0.35 * Math.min(dt, 0.1), 0);
      // After the last turn, two of the small pictures still show an older one.
      late = dirty || view.dirty || BUFFERS.some((b) => b.view.dirty) ? 3 : late - 1;
      if (late <= 0) return;
      draw();
      time += 0.05 * (dt - time);
      if (++frames % 20) return;
      out.set({ speed: Math.round(1 / Math.max(time, 1e-3)) });
      // A slow graphics card gets a quarter of the pixels.
      if (detail === 2 && time > 0.03) detail = 1;
    },
  };
}
