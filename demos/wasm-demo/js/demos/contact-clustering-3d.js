// Bodies that fall on a floor of tiles. Patches put the contacts with many tiles together.

import { View, colors, mix } from "../view.js";
import { barChart } from "../chart.js";
import { caption, choice, controls, stage } from "../ui.js";
import { split } from "../mesh.js";
import { hull2d, sub } from "../math.js";
import { Solids } from "../solids.js";
import { iconButton } from "../icons.js";
import { Pile, drawContact, onClick, paletteColor, throwFromEye } from "../piles.js";

const SCENES = {
  tiles: { size: 6, view: { target: [0, 0.2, 0], fit: [1.15, 0.72] } },
  trough: { size: 4, view: { target: [0, 0.6, 0], fit: [1.05, 0.75] } },
};

export function mount(root, { PileLab }) {
  const { left, right } = split(root);
  const scene = choice(left, "Scene", [["tiles", "Tiles"], ["trough", "Trough"]], "tiles", () => {
    tiles.value = SCENES[scene.value].size;
    start();
  });
  const view = new View(stage(left, "Bodies on a floor of tiles. Click to throw a ball, and drag to look from another side.", "tall"), { yaw: 0.5, pitch: 0.45, ...SCENES.tiles.view });
  const solids = new Solids(view);
  const say = caption(left);
  const bar = controls(right);
  const tiles = bar.slider("Tiles in a row", { min: 1, max: 9, value: 6 }, () => start());
  const angle = bar.slider("Normals differ by at most", { min: 5, max: 170, step: 5, value: 25, format: (v) => `${v}°` }, () => choose());
  const seen = bar.toggle("Look through the bodies", true);
  iconButton(bar, "drop", "Let them fall again", () => start());
  const chart = barChart(right, { title: "Contacts for the solver", format: String });
  let pile;

  function start() {
    pile?.free();
    Object.assign(view, SCENES[scene.value].view);
    view.resize();
    pile = new Pile(PileLab, scene.value, tiles.value);
    choose();
  }

  const choose = () => pile.lab.keep("patches", 0.45, (angle.value * Math.PI) / 180);
  onClick(view, (event) => throwFromEye(pile, view, event));

  function draw() {
    view.clear();
    view.floor(1, 0.25);
    const items = pile.items((body) => (body.fixed ? colors.shape : mix(colors.shape, colors.stage, 0.6)));
    solids.draw(seen.checked ? items.filter((_, i) => pile.bodies[i].fixed) : items, { shadows: !seen.checked });
    if (seen.checked) for (const body of pile.bodies) if (!body.fixed) wires(body);
    const patches = Map.groupBy(pile.contacts, (c) => c.patch);
    for (const [number, members] of patches) {
      const color = paletteColor(number);
      outline(members, color);
      for (const c of members) {
        if (c.order < 0) view.dot(c.place, 2, color, { ring: false, lift: 1e3 });
        else drawContact(view, c, color, { radius: 4.5, long: 0.09 });
      }
    }
    view.flush();
  }

  /** The edges of a body, so that its contacts stay visible. */
  function wires(body) {
    if (body.radius) {
      view.ball(body.place, body.radius, colors.shape, { alpha: 0.5 });
      return;
    }
    const at = body.outline.flatMap(([x, y]) => [-1, 1].map((side) => pile.at(body, [x, y, side * body.half])));
    const count = body.outline.length;
    const line = (i, k) => view.line(at[i], at[k], colors.muted, 1.2);
    for (let i = 0; i < count; i++) {
      const next = (i + 1) % count;
      line(2 * i, 2 * next);
      line(2 * i + 1, 2 * next + 1);
      if (count < 9) line(2 * i, 2 * i + 1);
    }
  }

  /** The area of a patch: the hull of its points, seen along the normal of the first one. */
  function outline(members, color) {
    if (members.length < 3) return;
    const [u, v] = sides(members[0].normal);
    const from = members[0].place;
    const across = (c) => [u, v].map((side) => sub(c.place, from).reduce((sum, x, k) => sum + x * side[k], 0));
    const corners = hull2d(members.map(across));
    if (corners.length < 3) return;
    view.polygon(corners.map(([a, b]) => [0, 1, 2].map((k) => from[k] + a * u[k] + b * v[k])), { fill: `${color}38`, stroke: color, width: 1.5, lift: 900 });
  }

  start();
  return {
    redraw: draw,
    frame(dt) {
      if (pile.run(dt)) {
        const pairs = Map.groupBy(pile.contacts, (c) => `${c.body} ${c.other}`);
        const [found, kept] = pile.lab.counts();
        const each = [...pairs.values()].reduce((sum, list) => sum + Math.min(4, list.length), 0);
        chart.update([
          { name: "All of them", value: found, color: "muted" },
          { name: "Four for each pair", value: each, color: "s2" },
          { name: "Four for each patch", value: kept, color: "s1" },
        ]);
        say(angle.value > 90 && scene.value === "trough"
          ? "Both slopes are one patch now and share four contacts. They still hold the box here, but nothing makes sure that each slope gets one."
          : "Each tile gives contacts of its own. For the box, they are all the same floor. As one patch, four contacts are enough.");
      }
      draw();
    },
  };
}

/** Two directions across a normal. */
function sides([x, y, z]) {
  const flat = Math.hypot(x, z);
  if (flat < 0.1) return [[1, 0, 0], [0, 0, 1]];
  const u = [z / flat, 0, -x / flat];
  return [u, [y * u[2], z * u[0] - x * u[2], -y * u[0]]];
}
