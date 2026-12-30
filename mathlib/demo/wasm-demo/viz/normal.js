// The normal of one point from its neighbors, and the light on it.

import { colors, fade, mix } from "../../demos/js/view.js";
import { caption, choice, h, readouts } from "../../demos/js/ui.js";
import { Space, plus, times } from "../linear/space.js";

const EXAMPLES = {
  slope: { left: 1.4, right: 0.4, front: 0.7, back: 1.1, middle: 1, sun: [-0.5, -0.4, 1] },
  flat: { left: 0.8, right: 0.8, front: 0.8, back: 0.8, middle: 0.8, sun: [-0.7, -0.4, 1] },
  peak: { left: 0.4, right: 0.4, front: 0.4, back: 0.4, middle: 1.4, sun: [0.5, -0.4, 1] },
  dark: { left: 0.2, right: 1.8, front: 1, back: 1, middle: 1, sun: [1, 0, 0.35] },
};
/** Places of the neighbors, and of the point itself. */
const PLACES = { left: [-1, 0], right: [1, 0], front: [0, -1], back: [0, 1], middle: [0, 0] };
const LONG = { normal: 1, sun: 1.35 };
const GOLD = "#c98500";
const fixed = (v) => v.toFixed(2).replace("-", "−").replace(/^−(0\.00)$/, "$1");

export function mount(root, lib) {
  let now = structuredClone(EXAMPLES.slope);
  let facts = null;

  const bar = h("div", { class: "viz-bar" });
  root.append(bar);
  const example = choice(bar, "Examples", [["slope", "Slope"], ["flat", "Flat"], ["peak", "Peak"], ["dark", "Away from the sun"]], "slope", (name) => {
    now = structuredClone(EXAMPLES[name]);
    change();
  });
  const dims = choice(bar, "Dimensions", [["2d", "2D"], ["3d", "3D"]], "2d", (id) => {
    space.flat = id === "2d";
    change();
  });
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const space = new Space(left, "A point and its neighbors. All of them and the tip of the sun can be dragged.", {
    handles: () => [
      { at: tip(facts.sun, LONG.sun), move: aim },
      ...names().map((name) => ({ at: top(name), move: (p) => {
        now[name] = Math.max(0, Math.min(2, p.at(-1)));
        example.value = undefined;
        change();
      } })),
    ],
  });
  space.canvas.classList.add("tall");
  const out = readouts(side, { across: "Slope to the right", along: "Slope to the back", angle: "Angle to the sun", light: "Light" });
  const say = caption(side);

  const names = () => (space.flat ? ["left", "right", "middle"] : Object.keys(PLACES));
  /** A place with its height, for the flat picture or the one in space. */
  const at = ([x, y], height) => (space.flat ? [x, height] : [x, y, height]);
  const top = (name) => at(PLACES[name], now[name]);
  const tip = ([x, y, up], long) => at([long * x, long * y], now.middle + long * up);

  /** Turns the sun to a point. */
  function aim(p) {
    const way = plus(p, top("middle"), -1);
    const [x, y, up] = way.length === 2 ? [way[0], 0, way[1]] : way;
    if (Math.hypot(x, y, up) < 0.2) return;
    now.sun = [x, y, Math.max(0.05, up)];
    example.value = undefined;
    change();
  }

  /** Three rows of three heights. The corners lie so that both slopes go on. */
  function table() {
    const { left, right, middle } = now;
    const [front, back] = space.flat ? [middle, middle] : [now.front, now.back];
    return [front, middle, back].flatMap((row) => [left, middle, right].map((column) => row + column - middle));
  }

  function change() {
    const heights = Float64Array.from(table());
    const map = lib.WasmHeightMap.from(3, 1, heights);
    const [x, y, up] = space.flat ? [now.sun[0], 0, now.sun[2]] : now.sun;
    const long = Math.hypot(x, y, up);
    const normal = Array.from(map.normals().subarray(12, 15));
    const light = Array.from(map.light(x, y, up));
    map.free();
    const sun = [x / long, y / long, up / long];
    const cos = normal.reduce((sum, v, i) => sum + v * sun[i], 0);
    facts = { heights, normal, light, sun, slope: [-normal[0] / normal[2], -normal[1] / normal[2]], degrees: Math.round((Math.acos(Math.min(1, cos)) * 180) / Math.PI) };
    const { slope, degrees } = facts;
    const percent = `${Math.round(100 * light[4])}%`;
    out.set({ across: fixed(slope[0]), along: space.flat ? "–" : fixed(slope[1]), angle: `${degrees}°`, light: percent });
    const [a, b] = [now.right, now.left].map((v) => v.toFixed(1));
    say(`The right neighbor is ${a} high, the left one ${b}, and they are 2 steps apart. So the slope is (${a} − ${b}) / 2 = ${fixed(slope[0])}. `
      + (space.flat ? "" : `The same with the other two neighbors gives ${fixed(slope[1])} to the back. `)
      + (cos <= 0 ? `The normal is ${degrees}° away from the sun, so the ground looks the other way. No light.` : `The normal is ${degrees}° away from the sun, and cos ${degrees}° = ${percent} of the light arrives.`));
    space.aim([at([-1.2, -1], -0.2), at([1.2, 1], 2.35)], { least: 1.2 });
    draw();
  }

  const tone = (light) => mix("#16181c", "#fff6da", 0.06 + 0.94 * light);

  function draw() {
    const { flat } = space;
    const { heights, light, normal, sun, degrees, slope } = facts;
    space.start();
    if (flat) cut();
    else patch(heights, light);
    // The slope between the neighbors, moved to the point.
    for (const [from, to, color] of [["left", "right", colors.s1], ["front", "back", colors.s3]].slice(0, flat ? 1 : 2)) {
      space.line(top(from), top(to), color, 2, { dash: [6, 5], lift: 3 });
      const [way, k] = [plus(PLACES[to], PLACES[from], -1), flat || from === "left" ? 0 : 1];
      const half = (s) => at(times(way, 0.28 * s), now.middle + 0.56 * s * slope[k]);
      space.line(half(-1), half(1), color, 3.5, { lift: 4 });
    }
    const middle = top("middle");
    space.arrow(middle, tip(sun, LONG.sun), GOLD, { width: 3, lift: 5 });
    space.arrow(middle, tip(normal, LONG.normal), colors.s2, { width: 4, lift: 6 });
    const [x, y] = space.pixel(tip(sun, LONG.sun));
    const [nx, ny] = space.pixel(tip(normal, LONG.normal));
    // Each name stands on its own side, also when both arrows are close together.
    const side = nx < x ? -1 : 1;
    space.label([nx + 36 * side, ny], "Normal", colors.s2);
    space.view.push(1e4, (c) => {
      c.beginPath();
      c.arc(x, y, 11, 0, 7);
      c.fillStyle = "#ffd21f";
      c.fill();
      c.strokeStyle = GOLD;
      c.lineWidth = 2;
      c.stroke();
    });
    space.label([x - 32 * side, y], "Sun", colors.ink);
    arc(normal, sun, degrees);
    for (const name of names()) {
      if (name === "middle") continue;
      space.dot(top(name), colors.ink, { radius: 6, lift: 7 });
      space.handle(top(name), colors.ink);
    }
    const [mx, my] = space.pixel(middle);
    space.view.push(1e4, (c) => {
      c.beginPath();
      c.arc(mx, my, 12, 0, 7);
      c.fillStyle = tone(light[4]);
      c.fill();
      c.strokeStyle = colors.s2;
      c.lineWidth = 3;
      c.stroke();
    });
    space.finish();
  }

  /** The angle between the normal and the sun. */
  function arc(normal, sun, degrees) {
    if (degrees < 8) return;
    const between = (t) => {
      const mixed = normal.map((v, i) => v * (1 - t) + sun[i] * t);
      return tip(times(mixed, 1 / Math.hypot(...mixed)), 0.55);
    };
    for (let i = 0; i < 12; i++) space.line(between(i / 12), between((i + 1) / 12), colors.ink, 1.6, { lift: 6 });
    const [x, y] = space.pixel(between(0.5));
    const [mx, my] = space.pixel(top("middle"));
    const long = Math.hypot(x - mx, y - my) || 1;
    space.label([x + (20 * (x - mx)) / long, y + (16 * (y - my)) / long], `${degrees}°`, colors.ink);
  }

  /** The flat picture is a cut through the ground. */
  function cut() {
    const line = ["left", "middle", "right"].map(top);
    const [left, , right] = line;
    const base = -0.25;
    space.polygon([[-1, base], ...line, [1, base]], { fill: mix(colors.stage, colors.ink, 0.13), lift: -10 });
    space.line(left, line[1], colors.ink, 3, { lift: 1 });
    space.line(line[1], right, colors.ink, 3, { lift: 1 });
    for (const [x] of [[-1], [0], [1]]) space.line([x, base], top({ "-1": "left", 0: "middle", 1: "right" }[x]), fade(colors.ink, 0.3), 1.2, { dash: [3, 4] });
    ["Left neighbor", "Point", "Right neighbor"].forEach((name, i) => space.label(space.pixel([i - 1, base], 0, 16), name, colors["ink-2"], true));
  }

  /** In space, there are four squares around the point. */
  function patch(heights, light) {
    const place = (k) => [(k % 3) - 1, Math.floor(k / 3) - 1, heights[k]];
    for (const k of [0, 1, 3, 4]) {
      for (const corners of [[k, k + 1, k + 3], [k + 1, k + 4, k + 3]]) {
        const mean = corners.reduce((sum, q) => sum + light[q], 0) / 3;
        space.polygon(corners.map(place), { fill: tone(mean), stroke: fade(colors.ink, 0.35), width: 1 });
      }
    }
    const base = -0.25;
    for (let k = 0; k < 9; k++) if (k !== 4) space.line([...place(k).slice(0, 2), base], place(k), fade(colors.ink, 0.25), 1.2, { lift: -5 });
    space.polygon([[-1, -1, base], [1, -1, base], [1, 1, base], [-1, 1, base]], { stroke: fade(colors.ink, 0.25), lift: -10 });
  }

  change();
  return {
    frame(dt) {
      if (space.tick(dt)) draw();
    },
    redraw: draw,
  };
}
