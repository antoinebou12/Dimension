// Sheets of glass, wood and bricks that crack spring by spring, each in its own pattern.

import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";
import { groups } from "../fields.js";

const [COLUMNS, ROWS] = [64, 42];
/** Milliseconds that the program may break springs in one picture. */
const BUDGET = 9;
/** Length and height of a brick, as in Rust. */
const [LONG, HIGH] = [8, 4];
const NOTES = {
  glass: "A stone hits the middle and pushes the glass away on all sides. Glass has no weak direction, so the cracks run out like the rays of a star, as far from each other as they can.",
  wood: "Wood is a bundle of fibers. The fibers are strong, but the glue between them is weak. So the crack goes around the fibers and not through them.",
  bricks: "The ground sinks below the right half and takes the end of the wall with it. The mortar is weaker than the bricks, so the cracks climb along the joints like a staircase. You can see such cracks at old houses.",
};

/**
 * Lines along the cracks. Each broken spring only knows its own short piece, so this connects the middles of
 * pieces that touch, and of those with one whole spring in between.
 */
function joined(cracks) {
  const middles = cracks.map(([ax, ay, bx, by]) => [(ax + bx) / 2, (ay + by) / 2]);
  const corners = new Map();
  cracks.forEach(([ax, ay, bx, by], i) => {
    for (const at of [[ax, ay], [bx, by]]) {
      const key = at.map((v) => v.toFixed(3)).join();
      if (!corners.has(key)) corners.set(key, { at, all: [] });
      corners.get(key).all.push(i);
    }
  });
  const lines = [];
  const loose = [];
  for (const { at, all } of corners.values()) {
    if (all.length === 2) lines.push([middles[all[0]], middles[all[1]], all[0]]);
    else if (all.length > 2) for (const i of all) lines.push([middles[i], at, i]);
    else loose.push({ at, i: all[0], free: true });
  }
  const cells = new Map();
  const cell = (x, y) => `${Math.floor(x)},${Math.floor(y)}`;
  for (const end of loose) {
    const key = cell(...end.at);
    if (!cells.has(key)) cells.set(key, []);
    cells.get(key).push(end);
  }
  for (const end of loose) {
    if (!end.free) continue;
    let [best, near] = [null, 0.95];
    for (let k = 0; k < 9; k++) {
      for (const other of cells.get(cell(end.at[0] + (k % 3) - 1, end.at[1] + Math.floor(k / 3) - 1)) ?? []) {
        const far = Math.hypot(other.at[0] - end.at[0], other.at[1] - end.at[1]);
        if (other.free && other.i !== end.i && far < near) [best, near] = [other, far];
      }
    }
    end.free = false;
    if (best) best.free = false;
    lines.push([middles[end.i], best ? middles[best.i] : end.at, end.i]);
  }
  return lines;
}

/** The same picture each time for a number. */
const random = (seed) => () => (seed = (seed * 16807) % 2147483647) / 2147483647;

export function mount(root, { CrackSheet }) {
  const kind = choice(root, "Material", [["glass", "Glass"], ["wood", "Wood"], ["bricks", "Brick wall"]], "glass", () => start());
  const canvas = stage(root, "A sheet of the material, with the cracks that grow in it", "paint");
  canvas.style.aspectRatio = "16 / 9";
  canvas.style.height = "auto";
  const say = caption(root);
  const bar = controls(root);
  const grain = bar.slider("Angle between the grain and the pull", { min: 0, max: 90, step: 5, value: 60, format: (v) => `${v}°` }, () => start());
  const mortar = bar.slider("Strength of the mortar", { min: 5, max: 200, step: 5, value: 20, format: (v) => `${v} % of a brick` }, () => start());
  const force = bar.toggle("Show the forces", false, () => {
    marks.hidden = !force.checked;
    view.dirty = true;
  });
  bar.button("Another one", () => {
    seed += 1;
    start();
  });
  const marks = h("div");
  legend(marks, [["low", "Pulled"], ["s1", "Pushed"]]);
  marks.hidden = true;
  root.append(marks);
  const numbers = readouts(root, { cracks: "Broken springs", strength: "Holds, compared with a pull across the grain", joints: "Cracks in the mortar" });
  const view = new View(canvas, { flat: true, target: [COLUMNS / 2 - 0.25, 17.7, 0], fit: [38, 21.4] });
  const picture = document.createElement("canvas");
  let sheet = null;
  let seed = 3;
  let cracks = [];
  let lines = [];
  let most = 0;
  let across = 0;
  let done = false;
  let painted = "";

  const make = (angle) => new CrackSheet(kind.value, COLUMNS, ROWS, kind.value === "bricks" ? mortar.value / 100 : angle, seed);

  function start() {
    sheet?.free();
    sheet = make(grain.value);
    [cracks, lines, most, done] = [[], [], 0, false];
    grain.input.parentElement.hidden = kind.value !== "wood";
    mortar.input.parentElement.hidden = kind.value !== "bricks";
    across = 0;
    if (kind.value === "wood") {
      const other = make(90);
      for (let load = other.advance(), k = 0; load > 0 && k < 12; load = other.advance(), k++) across = Math.max(across, load);
      other.free();
    }
    say(NOTES[kind.value]);
    view.dirty = true;
  }

  /** The material without cracks. It only changes with the size and the settings. */
  function paint(wide, high) {
    const key = [kind.value, grain.value, wide, high, colors.stage].join();
    if (key === painted) return;
    painted = key;
    [picture.width, picture.height] = [wide, high];
    const c = picture.getContext("2d");
    const unit = wide / (COLUMNS - 0.5);
    const next = random(11);
    if (kind.value === "glass") {
      const light = c.createLinearGradient(0, 0, wide, high);
      [[0, "#cfe6ee"], [0.35, "#a9cfdd"], [0.42, "#d9eef4"], [0.5, "#a4ccda"], [1, "#86b6c8"]].forEach(([at, color]) => light.addColorStop(at, color));
      c.fillStyle = light;
      c.fillRect(0, 0, wide, high);
    } else if (kind.value === "wood") {
      c.fillStyle = "#c69355";
      c.fillRect(0, 0, wide, high);
      c.save();
      c.translate(wide / 2, high / 2);
      c.rotate((grain.value * Math.PI) / 180);
      const reach = Math.hypot(wide, high) / 2;
      for (let x = -reach; x < reach; ) {
        const step = unit * (0.25 + 0.9 * next() ** 2);
        c.beginPath();
        const phase = 9 * next();
        for (let y = -reach; y <= reach; y += unit) c.lineTo(x + 0.5 * unit * Math.sin(y / (9 * unit) + x / (14 * unit)) + 0.12 * unit * Math.sin(y / (2 * unit) + phase), y);
        c.strokeStyle = fade(next() < 0.35 ? "#7a4a1e" : "#e0b57c", 0.25 + 0.5 * next());
        c.lineWidth = unit * (0.08 + 0.22 * next());
        c.stroke();
        x += step;
      }
      c.restore();
    } else {
      c.fillStyle = "#cdc6ba";
      c.fillRect(0, 0, wide, high);
      const rows = Math.ceil(high / unit / HIGH);
      for (let row = 0; row < rows; row++) {
        for (let i = 0; (i - 1) * LONG < COLUMNS; i++) {
          const x = (i - 0.5 * (row % 2)) * LONG;
          c.fillStyle = mix(["#a8503a", "#b65f44", "#99452f", "#ad6a50"][Math.floor(4 * next())], "#3a1a10", 0.18 * next());
          c.fillRect((x + 0.3) * unit, high - ((row + 1) * HIGH - 0.3) * unit, (LONG - 0.6) * unit, (HIGH - 0.6) * unit);
        }
      }
    }
  }

  function drawForces() {
    const points = groups(sheet.points(), 4);
    const springs = groups(sheet.springs(), 3);
    const largest = springs.reduce((top, s) => Math.max(top, Math.abs(s[2])), 1e-9);
    // One path for each strength, because there are thousands of springs.
    const levels = Array.from({ length: 12 }, () => []);
    for (const [a, b, strain] of springs) {
      const level = Math.min(5, Math.floor(6 * (Math.abs(strain) / largest) ** 0.6));
      if (level) levels[level + (strain > 0 ? 6 : 0)].push([a, b]);
    }
    view.push(2, (c) => {
      levels.forEach((list, i) => {
        c.beginPath();
        for (const [a, b] of list) {
          c.moveTo(...view.project([points[a][0], points[a][1], 0]).slice(0, 2));
          c.lineTo(...view.project([points[b][0], points[b][1], 0]).slice(0, 2));
        }
        c.strokeStyle = fade(i > 5 ? colors.low : colors.s1, 0.2 + 0.16 * (i % 6));
        c.lineWidth = 1 + 0.35 * (i % 6);
        c.stroke();
      });
    });
  }

  function draw() {
    view.clear();
    const [wide, high] = sheet.size();
    const [left, top] = view.project([0, high, 0]);
    const [right, bottom] = view.project([wide, 0, 0]);
    const ratio = canvas.width / view.width;
    paint(Math.round((right - left) * ratio), Math.round((bottom - top) * ratio));
    view.push(0, (c) => c.drawImage(picture, left, top, right - left, bottom - top));
    if (force.checked) drawForces();
    // Old cracks are open the most.
    const bright = kind.value === "glass";
    view.push(3, (c) => {
      c.lineCap = c.lineJoin = "round";
      const count = cracks.length;
      for (const [color, more] of [[bright ? "#ffffff" : "#00000055", 2.2], [bright ? "#33505c" : "#1c110b", 0]]) {
        c.strokeStyle = color;
        for (const [a, b, i] of lines) {
          c.beginPath();
          c.moveTo(...view.project([...a, 0]).slice(0, 2));
          c.lineTo(...view.project([...b, 0]).slice(0, 2));
          c.lineWidth = Math.max(1, (view.scale / 9) * (bright ? 0.9 : 1.1 + 1.7 * (1 - i / count))) + more;
          c.stroke();
        }
      }
    });
    if (kind.value === "glass") {
      view.dot([wide / 2, high / 2, 0], Math.max(5, 1.3 * view.scale), "#26323a", { lift: 5 });
    } else if (kind.value === "wood") {
      for (let k = 0; k < 6; k++) {
        const x = (wide * (k + 0.5)) / 6;
        view.arrow([x, high + 0.4, 0], [0, 2.4, 0], colors.low, 3.5, 4);
        view.arrow([x, -0.4, 0], [0, -2.4, 0], colors.low, 3.5, 4);
      }
    } else {
      view.polygon([[-3, -0.2, 0], [0.42 * wide, -0.2, 0], [0.58 * wide, -1.3, 0], [wide + 3, -1.3, 0], [wide + 3, -4, 0], [-3, -4, 0]], { fill: mix("#6b5a4a", colors.stage, 0.25), lift: 1 });
      view.arrow([0.8 * wide, -0.4, 0], [0, -2.6, 0], colors.low, 4, 4);
    }
    view.flush();
    const inJoints = cracks.filter((crack) => crack[4]).length;
    numbers.set({
      cracks: String(cracks.length),
      strength: kind.value === "wood" && across ? `${(most / across).toFixed(1)} times as much` : "–",
      joints: kind.value === "bricks" && cracks.length ? `${Math.round((100 * inJoints) / cracks.length)} %` : "–",
    });
  }

  start();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (!done) {
        const end = performance.now() + BUDGET;
        // Not faster than a few springs in a picture, so that you can follow it.
        for (let k = 0; k < 3 && !done && performance.now() < end; k++) {
          const load = sheet.advance();
          if (load > 0) most = Math.max(most, load);
          else done = true;
        }
        cracks = groups(sheet.cracks(), 5);
        lines = joined(cracks);
        view.dirty = true;
      }
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
