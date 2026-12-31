// Photons fly from the lamp, bend in glass, bounce off the ring, and leave marks on the table.

import { iconButton } from "../icons.js";
import { mulAdd, sub, length } from "../math.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { View, colors, fade, mix } from "../view.js";

const [PAINT, , GLASS, NOTHING] = [0, 1, 2, 3];
const SPEED = 3.2;
/** Older marks make room for new ones. */
const MARKS = 14_000;
const AMBER = "#f59f00";
const GOLD = "#d9a441";

export function mount(root, { PhotonFlights }) {
  const canvas = stage(root, "A table with a glass ball and a golden ring. Photons fly from a lamp and leave dots where they land. Drag to turn.", "tall grab");
  const view = new View(canvas, { target: [0.1, 0.62, 0], fit: [2.5, 1.45], yaw: 0.28, pitch: 0.62 });
  legend(root, [["s2", "Photon on its way"], ["s1", "Stored after a mirror or glass"], ["s3", "Stored after a bounce on paint"], ["muted", "Straight from the lamp, not stored"]]);
  const say = caption(root);
  const bar = controls(root);
  const rate = bar.slider("Photons per second", { min: 1, max: 12, value: 6, format: (v) => String(2 ** v) });
  const turn = bar.slider("Place of the lamp", { min: 0, max: 350, step: 10, value: 50, format: (v) => `${v}°` }, () => restart());
  bar.button("5000 at once", () => {
    for (const photon of read(flights.shoot(5000))) for (const piece of photon) land(piece);
    dirty = true;
  });
  iconButton(bar, "trash", "Clear the table", () => restart());
  const numbers = readouts(root, { sent: "Photons sent", stored: "Marks stored", bent: "Stored after glass or the ring" });

  let flights = null;
  let things = null;
  let flying = [];
  let marks = [];
  let direct = [];
  let count = { sent: 0, stored: 0, bent: 0 };
  let owed = 0;
  let dirty = true;

  function restart() {
    flights?.free();
    flights = new PhotonFlights((turn.value * Math.PI) / 180);
    const t = flights.things();
    things = { lamp: [[t[0], t[1], t[2]], t[3]], ball: [[t[4], t[5], t[6]], t[7]], ring: [[t[8], t[9], t[10]], t[11], t[12]] };
    [flying, marks, direct] = [[], [], []];
    count = { sent: 0, stored: 0, bent: 0 };
    dirty = true;
  }

  /** The pieces of each photon. */
  function read(flat) {
    const out = [];
    let last = -1;
    for (let i = 0; i < flat.length; i += 12) {
      if (flat[i] !== last) out.push([]);
      last = flat[i];
      const own = out.at(-1);
      const from = [flat[i + 1], flat[i + 2], flat[i + 3]];
      const to = [flat[i + 4], flat[i + 5], flat[i + 6]];
      own.push({ from, to, kind: flat[i + 7], stored: flat[i + 8] === 1, first: own.length === 0, bent: own.length > 0 && own.at(-1).kind !== PAINT });
    }
    count.sent += out.length;
    return out;
  }

  function land(piece) {
    if (piece.kind !== PAINT) return;
    if (piece.stored) {
      count.stored++;
      if (piece.bent) count.bent++;
      marks.push(piece);
      if (marks.length > MARKS) marks.splice(0, MARKS / 10);
    } else if (piece.first) {
      direct.push(piece);
      if (direct.length > 1500) direct.splice(0, 300);
    }
  }

  function move(dt) {
    owed += dt * 2 ** rate.value;
    const start = Math.floor(owed);
    owed -= start;
    if (start > 0) for (const pieces of read(flights.shoot(start))) flying.push({ pieces, at: 0, way: 0 });
    flying = flying.filter((photon) => {
      photon.way += SPEED * dt;
      for (;;) {
        const piece = photon.pieces[photon.at];
        const far = piece.kind === NOTHING ? 1.5 : length(sub(piece.to, piece.from));
        if (photon.way < far) return true;
        photon.way -= far;
        land(piece);
        if (++photon.at >= photon.pieces.length) return false;
      }
    });
  }

  /** Many dots of one color as one path. */
  function dots(list, color, size, lift) {
    const path = new Path2D();
    for (const { to } of list) {
      const [x, y] = view.project(to);
      path.rect(x - size / 2, y - size / 2, size, size);
    }
    view.push(lift, (c) => {
      c.fillStyle = color;
      c.fill(path);
    });
  }

  function draw() {
    view.clear();
    view.polygon([[-2.6, 0, -2], [-2.6, 0, 2], [2.6, 0, 2], [2.6, 0, -2]], { fill: mix(colors.shape, colors.stage, 0.45), stroke: colors.shape, lift: -1e4 });
    const onTable = (piece) => Math.abs(piece.to[0]) < 2.6 && Math.abs(piece.to[2]) < 2 && piece.to[1] < 0.01;
    dots(direct.filter(onTable), fade(colors.muted, 0.6), 1.5, -9e3);
    dots(marks.filter((piece) => onTable(piece) && !piece.bent), colors.s3, 2, -8.9e3);
    dots(marks.filter((piece) => onTable(piece) && piece.bent), colors.s1, 2, -8.8e3);

    const [ring, wide, half] = things.ring;
    const steps = 40;
    for (let i = 0; i < steps; i++) {
      const at = (k, y) => [ring[0] + wide * Math.cos((2 * Math.PI * k) / steps), ring[1] + y, ring[2] + wide * Math.sin((2 * Math.PI * k) / steps)];
      const light = 0.5 + 0.5 * Math.cos((2 * Math.PI * i) / steps - 1);
      view.polygon([at(i, -half), at(i + 1, -half), at(i + 1, half), at(i, half)], { fill: fade(mix(GOLD, "#ffffff", 0.45 * light), 0.62), stroke: fade(GOLD, 0.5), width: 0.5 });
    }
    view.ball(...things.ball, colors["seq-0"], { alpha: 0.5 });
    view.ball(...things.lamp, AMBER);
    view.text(things.lamp[0], "Lamp", { dx: 12, dy: -10 });
    for (const { pieces, at, way } of flying) {
      const { from, to } = pieces[at];
      const far = length(sub(to, from)) || 1;
      const step = sub(to, from).map((v) => v / far);
      const inGlass = pieces[at].kind === GLASS && pieces[at].bent;
      view.line(mulAdd(from, step, Math.max(0, way - 0.16)), mulAdd(from, step, way), inGlass ? colors.s1 : colors.s2, 2);
    }
    view.flush();
    numbers.set(count);
  }

  restart();
  say("A photon that hits paint is stored there, unless it comes straight from the lamp. Then chance decides whether it goes on. The blue marks draw a bright spot behind the glass and a heart inside of the ring.");
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      move(dt);
      draw();
      dirty = view.dirty = false;
    },
  };
}
