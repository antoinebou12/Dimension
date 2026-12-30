// One layer of a resin print, from the outline to the picture of light and the places that fail.

import { View, colors, fade, mix, rgb } from "../view.js";
import { algorithm, caption, choice, controls, digits, h, legend, player, readouts, stage } from "../ui.js";
import { Mask, Sheet, drawCutPart, hanging, label, sizeOf, unpackLines, unpackScreen, unpackTriangles } from "../slicer.js";

export const PARTS = [["arch", "Arch"], ["pot", "Flower pot"], ["hollow-ball", "Hollow ball"], ["bracket", "Bracket"], ["overlap", "Ball in a block"]];
/** Each part with a layer where a lot happens. */
const LAYERS = { arch: 17, pot: 20, "hollow-ball": 12, bracket: 14, overlap: 12 };
const LINES = [
  [0, "*for each* layer: cut the part at the height z of its middle", "closed loops", 0],
  [1, "*for each* row of pixels:", "", 1],
  [2, "find where the loops cross the row, from left to right", "", 1],
  [2, "between two crossings: light, *if* the winding number is above 0", "", 1],
  [1, "gray of a pixel = the share of it that is inside", "", 2],
  [1, "hard = pixels with a gray of 128 or more", "", 2],
  [1, "put hard pixels that touch into pieces", "connected components", 3],
  [1, "island = a piece without a hard pixel in the layer before", "", 3],
  [1, "sealed = liquid pixels without a way to the open vat", "", 4],
  [1, "the pull grows with the area of hard and sealed pixels", "", 5],
  [1, "time = light + lift", "the same for each layer", 5],
];
const LAST = 5;
const SWEEP = 3.5;
const CLEAR = [0, 0, 0, 0];

export function mount(root, { ResinSlicer, hardFrom }) {
  const part = choice(root, "Part", PARTS, "arch", (id) => {
    layer.input.max = 200;
    layer.value = LAYERS[id];
    build();
  });
  const pair = h("div", { class: "pair slicer" });
  root.append(pair);
  const canvas = stage(pair, "The part hangs upside down, cut at one height. Drag to turn it.", "grab");
  const flat = stage(pair, "The pixels from below, with the current result");
  const steps = player(root, { label: "Step", interval: 6, onChange: () => enter() });
  const say = caption(root);
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const mark = algorithm(left, LINES);
  const layer = controls(right).slider("Layer", { min: 1, max: 60, value: LAYERS.arch }, () => read());
  const numbers = readouts(right, { first: "Height of the plane", second: "Hard", third: "Sealed" });
  const names = [...right.querySelectorAll(".readouts dt")];

  const extras = new Map();
  const extra = (step) => {
    const box = h("div", { hidden: true });
    right.append(box);
    extras.set(step, box);
    return controls(box);
  };
  const direction = extra(1).toggle("Count the direction", true, () => build());
  const gray = extra(2);
  const pixel = gray.slider("Pixel", { min: 0.3, max: 2, step: 0.1, value: 0.7, format: (v) => `${v.toFixed(1)} mm` }, () => build());
  const smooth = gray.toggle("Gray edges", true, () => build());
  const supports = extra(3).toggle("Put supports below islands", false, () => build());
  legend(extras.get(3), [["s1", "Hangs on the layer before"], ["bad", "Hangs on nothing"], ["muted", "The layer before"]]);
  extra(4);
  legend(extras.get(4), [["seq-0", "Can flow away"], ["s2", "Sealed"], ["shape", "Hard"]]);

  const view = new View(canvas, { target: [0, -13, 0], fit: [30, 23], yaw: -0.55, pitch: -0.42 });
  const sheet = new Sheet(flat);
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const begin = calm ? 60 : 0;
  let slicer = null;
  let triangles = [];
  let columns = [];
  let size = [20, 20, 30];
  let now = {};
  let clock = begin;
  /** Where the reader put the magnifier. */
  let lens = null;
  let dirty = true;

  function build() {
    slicer?.free();
    slicer = new ResinSlicer(part.value, 0, pixel.value, smooth.checked, direction.checked, supports.checked);
    triangles = unpackTriangles(slicer.triangles());
    size = sizeOf(triangles);
    const flatColumns = slicer.supports();
    columns = Array.from({ length: flatColumns.length / 5 }, (_, i) => flatColumns.slice(5 * i, 5 * i + 5));
    layer.input.max = slicer.count;
    layer.value = Math.min(layer.value, slicer.count);
    view.target = [0, -0.5 * size[2], 0];
    sheet.fit(size[0] + 3, 1.25 * (size[1] + 2));
    lens = null;
    read();
  }

  function read() {
    const k = layer.value - 1;
    const h = slicer.thickness;
    const screen = unpackScreen(slicer.screen());
    now = {
      k,
      screen,
      z: (k + 0.5) * h,
      outline: unpackLines(slicer.outline(k)),
      light: slicer.light(k),
      cells: slicer.cells(k),
      before: k ? slicer.cells(k - 1) : null,
      sums: slicer.summary().subarray(5 * k, 5 * k + 5),
      images: {},
    };
    clock = begin;
    tell();
    dirty = true;
  }

  function enter() {
    for (const [step, box] of extras) box.hidden = step !== steps.step;
    mark(steps.step);
    clock = begin;
    tell();
    dirty = true;
  }

  function show(...pairs) {
    pairs.forEach(([name], i) => (names[i].textContent = name));
    numbers.set({ first: pairs[0][1], second: pairs[1][1], third: pairs[2][1] });
  }

  function tell() {
    const [hard, sealed, loose, islands, seconds] = now.sums;
    const area = (x) => `${digits(x)} mm²`;
    const step = steps.step;
    if (step < 2) show(["Height of the plane", `${now.z.toFixed(1)} mm`], ["Loops", String(now.outline.length)], ["Rows of pixels", String(now.screen.height)]);
    else if (step === 2) show(["Pixels", `${now.screen.width} × ${now.screen.height}`], ["Hard pixels", String(Math.round(hard / now.screen.pixel ** 2))], ["Hard area", area(hard)]);
    else if (step === 3) show(["New islands here", String(islands)], ["Hard", area(hard)], ["Hangs on nothing", area(loose)]);
    else if (step === 4) show(["Hard", area(hard)], ["Sealed", area(sealed)], ["Resin locked in for good", `${digits(slicer.locked)} mm³`]);
    else show(["Hard + sealed", area(hard + sealed)], ["Time for this layer", `${digits(seconds)} s`], ["Layers", String(slicer.count)]);
    say(words(step, sealed, loose, islands));
  }

  function words(step, sealed, loose, islands) {
    switch (step) {
      case 0: return "The first step is the same as for filament: a plane cuts the triangles, and the short lines join to closed loops. The part hangs upside down from a plate. Its first layer is at the top.";
      case 1: return direction.checked
        ? "The screen has rows of pixels. In each row, the loops are crossed at a few places. Going from left to right, a side that goes down adds 1 and a side that goes up takes 1 away. Light goes where the sum is above 0."
        : "Now each crossing switches between dark and light, whatever its direction is. For most parts, this gives the same picture. Look at “Ball in a block”: where both bodies overlap, there is a hole that nobody wanted.";
      case 2: return smooth.checked
        ? `A pixel at the edge is only partly inside. It gets that share of the light as a gray, so slanted edges look less like stairs. In this model, a pixel gets hard from a gray of ${hardFrom()} on, out of 255. Move the magnifier.`
        : "Each pixel is either on or off, depending on its middle. Slanted edges become stairs. Move the magnifier.";
      case 3: return loose
        ? islands ? "The red piece has nothing in the layer before it. It would get hard and stay on the film at the bottom of the vat. A support, a thin column, can hold it. The filament slicer calls such a place an overhang."
          : "The red piece began as an island in an earlier layer. It still hangs on nothing."
        : now.k ? "Each piece of this layer touches a hard pixel of the layer before. So everything hangs on the plate, through all the layers in between." : "The first layer sticks to the plate itself.";
      case 4: return sealed
        ? "The orange resin has hard walls around it, the plate or the part above it, and the film below. It cannot flow away. When the plate goes up, this space sucks on the film like a rubber cup. A small hole near the plate would let the air in."
        : "All liquid resin here can flow to the side, or up and around through earlier layers. Nothing is sealed. Try a layer of the arch between 1 and 19.";
      default: return "After the light, the plate moves up and pulls the layer off the film. The larger the hard and the sealed area, the harder the pull. The time does not depend on the area: the whole picture gets light at once.";
    }
  }

  /** The picture for a step. It is computed again when the layer or the theme changes. */
  function image(name, colorOf) {
    const key = colors.stage + colors.s1;
    if (now.images.key !== key) now.images = { key };
    return (now.images[name] ??= new Mask(now.screen).paint(colorOf));
  }

  const solid = (color, alpha = 255) => [...rgb(color), alpha];
  const lamp = () => {
    const [dark, bright] = [rgb(mix(colors.ink, colors.stage, colors.stage < "#888888" ? 0.88 : 0.12)), rgb("#ffffff")];
    return Array.from({ length: 256 }, (_, v) => [...dark.map((d, i) => d + ((bright[i] - d) * v) / 255), 255]);
  };
  const lightImage = () => {
    const table = lamp();
    return image("light", (i) => table[now.light[i]]);
  };

  function drawPart() {
    view.pitch = Math.min(-0.05, view.pitch);
    view.clear();
    const step = steps.step;
    const h = slicer.thickness;
    const c = view.context;
    if (step >= 3) {
      for (const [x, y, radius, from, to] of columns) {
        if (from <= now.k) view.capsule(hanging([x, y, from * h]), hanging([x, y, Math.min(to, now.k + 1) * h]), radius, colors.muted);
      }
    }
    plate();
    drawCutPart(view, triangles, now.z, hanging, { between: () => cap(c, step), ghost: true });
    label(c, "The part hangs from the plate", 12, 22);
  }

  /** The plate above the part, seen from below. */
  function plate() {
    const [x, y] = [size[0] + 3, size[1] + 5];
    const corners = [[-x, -y], [x, -y], [x, y], [-x, y]];
    const lower = corners.map(([a, b]) => hanging([a, b, 0]));
    const upper = corners.map(([a, b]) => hanging([a, b, -2]));
    const fill = mix(colors.shape, colors["ink-2"], 0.35);
    view.polygon(lower, { fill, stroke: colors.muted, lift: -1e3 });
    for (let i = 0; i < 4; i++) {
      const j = (i + 1) % 4;
      view.polygon([lower[i], lower[j], upper[j], upper[i]], { fill: mix(fill, "#000000", 0.18), stroke: colors.muted, lift: -1e3 - 1 });
    }
  }

  /** The cut face, in the colors of the step. */
  function cap(c, step) {
    const face = (loops, color) => {
      c.beginPath();
      for (const { points } of loops) {
        points.forEach(([x, y], i) => {
          const p = view.project(hanging([x, y, now.z]));
          i ? c.lineTo(p[0], p[1]) : c.moveTo(p[0], p[1]);
        });
        c.closePath();
      }
      c.fillStyle = color;
      c.fill("nonzero");
    };
    if (step < 3) face(now.outline, mix(colors.s2, colors.shape, 0.35));
    else rows(c, step);
    for (const { points } of now.outline) view.path([...points, points[0]].map(([x, y]) => hanging([x, y, now.z])), step < 3 ? colors.s2 : colors.ink, step < 3 ? 2.5 : 1);
  }

  /** Pixels of the same kind next to each other are drawn as one strip. */
  function rows(c, step) {
    const { x, y, pixel: wide, width, height } = now.screen;
    const kinds = step === 3 ? [null, null, colors.s1, colors.bad] : step === 4 ? [null, colors.s2, colors.shape, colors.shape] : [null, colors.s2, colors.s2, colors.s2];
    kinds.forEach((color, kind) => {
      if (!color) return;
      c.beginPath();
      for (let j = 0; j < height; j++) {
        for (let i = 0; i < width; i++) {
          if (now.cells[j * width + i] !== kind) continue;
          const first = i;
          while (i + 1 < width && now.cells[j * width + i + 1] === kind) i++;
          [[first, j], [i + 1, j], [i + 1, j + 1], [first, j + 1]].forEach(([u, v], n) => {
            const p = view.project(hanging([x + u * wide, y + v * wide, now.z]));
            n ? c.lineTo(p[0], p[1]) : c.moveTo(p[0], p[1]);
          });
          c.closePath();
        }
      }
      c.fillStyle = color;
      c.strokeStyle = color;
      c.lineWidth = 0.6;
      c.fill();
      c.stroke();
    });
  }

  function drawLayer() {
    const step = steps.step;
    const { c } = sheet;
    sheet.clear(["The cut", "Row by row", "The picture of light", "What hangs on what", "Where liquid resin can go", "What holds on to the film"][step]);
    if (step === 0) {
      sheet.fill(now.outline, fade(colors.s1, 0.18));
      sheet.stroke(now.outline, colors.s1, 3, { close: true });
      for (const { points } of now.outline) sheet.heads(points, colors.s1);
    } else if (step === 1) drawRows();
    else if (step === 2) {
      sheet.image(lightImage(), now.screen);
      const [x, y] = place();
      const zoom = Math.max(2.5, 26 / (now.screen.pixel * sheet.view.scale));
      sheet.magnify([x, y], zoom, Math.min(82, 0.3 * sheet.view.height), () => {
        sheet.image(lightImage(), now.screen);
        sheet.stroke(now.outline, colors.s2, 2.5, { close: true });
      });
    } else {
      const color = [null, null, solid(colors.s1), solid(colors.bad)];
      if (step === 3) {
        if (now.before) sheet.image(image("before", (i) => (now.before[i] >= 2 ? solid(colors.muted, 110) : CLEAR)), now.screen);
        c.globalAlpha = Math.min(1, clock / 1.2);
        sheet.image(image("pieces", (i) => color[now.cells[i]] ?? CLEAR), now.screen);
        c.globalAlpha = 1;
        sheet.stroke(now.outline, colors.ink, 1.3, { close: true });
      } else if (step === 4) {
        const kinds = [solid(colors["seq-0"]), solid(colors.s2), solid(colors.shape), solid(colors.shape)];
        sheet.image(image("liquid", (i) => kinds[now.cells[i]]), now.screen);
        sheet.stroke(now.outline, colors.ink, 1.3, { close: true });
      } else {
        sheet.image(image("held", (i) => (now.cells[i] ? solid(colors.s2, now.cells[i] === 1 ? 150 : 255) : CLEAR)), now.screen);
        sheet.stroke(now.outline, colors.ink, 1.3, { close: true });
      }
    }
    sheet.finish();
  }

  const place = () => lens ?? now.outline[0]?.points.reduce((a, b) => (a[0] + a[1] > b[0] + b[1] ? a : b)) ?? [0, 0];

  /** The rows that are done, and the crossings of the next one. */
  function drawRows() {
    const { c, view: page } = sheet;
    const { y, pixel: wide, height } = now.screen;
    const at = Math.min(height, Math.floor(((clock % (SWEEP + 2)) / SWEEP) * height));
    const table = lamp();
    c.save();
    c.beginPath();
    const [, edge] = sheet.at([0, y + (calm ? height : at) * wide]);
    c.rect(0, edge, page.width, page.height);
    c.clip();
    sheet.image(image("on", (i) => table[now.light[i]]), now.screen);
    c.restore();
    sheet.stroke(now.outline, colors.s1, 2.5, { close: true });
    if (at >= height || calm) return;
    const middle = y + (at + 0.5) * wide;
    const spans = slicer.row(now.k, middle);
    const [, py] = sheet.at([0, middle]);
    c.beginPath();
    c.moveTo(0, py);
    c.lineTo(page.width, py);
    c.setLineDash([5, 5]);
    c.strokeStyle = colors.muted;
    c.lineWidth = 1.2;
    c.stroke();
    c.setLineDash([]);
    for (let i = 0; i < spans.length; i += 2) {
      const ends = [[spans[i], middle], [spans[i + 1], middle]];
      sheet.stroke([{ points: ends }], colors.s2, 5);
      for (const p of ends) sheet.dot(p, 5, colors.s2);
    }
  }

  const carry = (e) => {
    lens = sheet.place(e);
    dirty = true;
  };
  flat.addEventListener("pointerdown", (e) => {
    if (steps.step !== 2) return;
    flat.setPointerCapture(e.pointerId);
    carry(e);
  });
  flat.addEventListener("pointermove", (e) => {
    flat.style.cursor = steps.step === 2 ? "grab" : "";
    flat.style.touchAction = steps.step === 2 ? "none" : "";
    if (steps.step === 2 && (e.buttons || e.pointerType === "mouse")) carry(e);
  });

  build();
  steps.setMax(LAST);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!calm) clock += dt;
      const moving = steps.step === 1 || (steps.step === 3 && clock < 1.4);
      if (dirty || view.dirty) drawPart();
      if (dirty || moving || sheet.view.dirty) drawLayer();
      dirty = view.dirty = sheet.view.dirty = false;
    },
  };
}
