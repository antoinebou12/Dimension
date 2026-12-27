// A grain on a plate that you push in any direction. A spring holds it, up to the circle of friction.

import { View, colors, draggable, fade, mix } from "../view.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { ring } from "../grains-3d.js";
import { label } from "../plot.js";

/** Meters. */
const RADIUS = 0.01;
const MM = 1e-3;
/** A newton as this many meters. */
const ARROW = 0.0011;
/** How far the grain can be shifted, in mm. */
const FAR = 2.4;
/** Seconds for one round. */
const ROUND = 5;

const mm = (v) => `${Number(v).toFixed(1)} mm`;
const newtons = (v) => `${digits(v, 3)} N`;

export function mount(root, { DemTouch }) {
  const pair = h("div", { class: "pair" });
  const [one, two] = [h("div"), h("div")];
  pair.append(one, two);
  root.append(pair);
  one.append(h("h3", {}, "The grain on a plate"));
  two.append(h("h3", {}, "The contact from above, much larger"));
  const canvas = stage(one, "A grain that is pressed on a plate, with an arrow for each force. Drag to look from another side.");
  const above = stage(two, "The contact from above. The grain pulls an anchor behind it on a leash. You can drag the grain.");
  legend(root, [["s1", "Grain, and the normal force"], ["s3", "Anchor, leash and sideways force"], ["bad", "Slips"]]);
  const bar = controls(root);
  const overlap = bar.slider("Overlap δ", { min: 0.2, max: 2, step: 0.1, value: 1.2, format: mm }, () => go());
  const friction = bar.slider("Friction μ", { min: 0, max: 1, step: 0.05, value: 0.6 }, () => restart());
  bar.button("Push in a circle", () => (trip = { time: 0, way: circle }));
  bar.button("Push to the side and forward", () => (trip = { time: 0, way: corner }));
  bar.button("Lift the grain", () => restart());
  const numbers = readouts(root, { state: "The contact", normal: "Normal force N", sideways: "Sideways force", limit: "Most that friction holds, μ · N" });
  const say = caption(root);

  const view = new View(canvas, { target: [0, 0.0075, 0], fit: [0.021, 0.0165], yaw: 0.45, pitch: 0.42 });
  const map = new View(above, { flat: true, fit: [1.12 * FAR, 1.12 * FAR] });
  let contact = null;
  /** Shift in mm, to the right and to the back. */
  let place = [0, 0];
  let state = [0, 0, 0, 0, 0, 0];
  let trail = [];
  let anchors = [];
  let trip = null;

  const circle = (t) => {
    const start = Math.min(1, 4 * t);
    const angle = 2 * Math.PI * Math.max(0, t - 0.25) / 0.75;
    return [1.6 * start * Math.cos(angle), 1.6 * start * Math.sin(angle)];
  };
  const corner = (t) => (t < 0.5 ? [4 * t * 1.6 - 1.6, -1.2] : [1.6, 5.6 * (t - 0.5) - 1.2]);

  function restart() {
    contact?.free();
    contact = new DemTouch(friction.value);
    place = [0, 0];
    trail = [];
    anchors = [];
    trip = null;
    go();
  }

  /** The anchor is where the spring is fixed to the plate. */
  const anchor = () => [place[0] - state[4] / MM, place[1] - state[5] / MM];

  function go(next = place) {
    place = next.map((v) => Math.max(-FAR, Math.min(FAR, v)));
    state = contact.moveTo(overlap.value * MM, place[0] * MM, place[1] * MM);
    trail.push(place);
    anchors.push(anchor());
    for (const list of [trail, anchors]) list.splice(0, list.length - 600);
    const [normal, x, y, slips] = state;
    numbers.set({ state: slips ? "Slips" : "Sticks", normal: newtons(normal), sideways: newtons(Math.hypot(x, y)), limit: newtons(friction.value * normal) });
    say(slips
      ? "The leash is as long as friction allows, so the anchor is dragged behind. The force has its full size and follows the direction of the leash."
      : "The anchor holds. The force pulls the grain back to it, and it grows with the length of the leash.");
    view.dirty = map.dirty = true;
  }

  draggable(map, () => [{
    at: [...place, 0],
    reach: 1e4,
    move: ([x, y]) => {
      trip = null;
      go([x, y]);
    },
  }]);

  function draw() {
    const { context: c } = view;
    const [normal, x, y, slips] = state;
    const color = slips ? colors.bad : colors.s3;
    view.clear();
    // To the back of the plate is up in the other picture.
    const at = [place[0] * MM, RADIUS - overlap.value * MM, -place[1] * MM];
    ring(view, 0.019, -0.0012, colors.muted, { fill: mix(colors.stage, colors.muted, 0.3) });
    ring(view, 0.019, 0, colors.muted, { fill: mix(colors.stage, colors.muted, 0.16) });
    // The dent, where the grain and the plate would overlap.
    const dent = Math.sqrt(2 * RADIUS * overlap.value * MM);
    c.beginPath();
    for (let i = 0; i <= 40; i++) {
      const angle = (2 * Math.PI * i) / 40;
      const [px, py] = view.project([at[0] + dent * Math.cos(angle), 0, at[2] + dent * Math.sin(angle)]);
      if (i) c.lineTo(px, py);
      else c.moveTo(px, py);
    }
    c.fillStyle = fade(color, 0.45);
    c.fill();
    view.ball(at, RADIUS, colors.shape, { alpha: 0.75 });
    view.flush();
    view.arrow([at[0], 0, at[2]], [0, ARROW * normal, 0], colors.s1, 5);
    const side = [ARROW * x, 0, -ARROW * y];
    if (Math.hypot(...side) > 0.0004) {
      view.arrow([at[0], 0, at[2]], side, color, 5, 1);
      view.text([at[0] + side[0], 0, at[2] + side[2]], newtons(Math.hypot(x, y)), { dx: 8, dy: 16, color });
    }
    view.text([at[0], ARROW * normal, at[2]], newtons(normal), { dx: 10, dy: 4, color: colors.s1 });
    view.flush();
  }

  function drawMap() {
    const { context: c, scale } = map;
    const [normal, x, y, slips] = state;
    const color = slips ? colors.bad : colors.s3;
    map.clear();
    const px = ([a, b]) => map.project([a, b, 0]).slice(0, 2);
    // A grid with lines every millimeter.
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    const wide = Math.ceil(map.width / scale / 2);
    for (let i = -wide; i <= wide; i++) {
      for (const [a, b] of [[[i, -9], [i, 9]], [[-wide, i], [wide, i]]]) {
        c.beginPath();
        c.moveTo(...px(a));
        c.lineTo(...px(b));
        c.stroke();
      }
    }
    const line = (points, stroke, width, dash = []) => {
      c.beginPath();
      points.forEach((p, i) => (i ? c.lineTo(...px(p)) : c.moveTo(...px(p))));
      c.setLineDash(dash);
      c.strokeStyle = stroke;
      c.lineWidth = width;
      c.lineJoin = c.lineCap = "round";
      c.stroke();
      c.setLineDash([]);
    };
    line(trail, fade(colors.s1, 0.35), 3);
    line(anchors, fade(colors.s3, 0.5), 3);
    // Force and length of the leash belong together, so the limit of friction is a circle.
    const force = Math.hypot(x, y);
    const leash = Math.hypot(state[4], state[5]) / MM;
    const [gx, gy] = px(place);
    if (force > 1e-6 && leash > 1e-6) {
      const limit = (leash * friction.value * normal) / force;
      c.beginPath();
      c.arc(gx, gy, limit * scale, 0, 7);
      c.fillStyle = fade(color, 0.1);
      c.fill();
      c.setLineDash([6, 6]);
      c.strokeStyle = colors.bad;
      c.lineWidth = 2;
      c.stroke();
      c.setLineDash([]);
      label(c, gx, gy - limit * scale - 8, "limit μ · N", { align: "center", color: colors.bad });
    }
    const end = anchor();
    line([place, end], color, 4);
    const [ax, ay] = px(end);
    c.fillStyle = color;
    c.fillRect(ax - 6, ay - 6, 12, 12);
    c.beginPath();
    c.arc(gx, gy, 10, 0, 7);
    c.fillStyle = colors.s1;
    c.fill();
    c.strokeStyle = colors.stage;
    c.lineWidth = 3;
    c.stroke();
    const [bx, by] = [14, map.height - 14];
    c.beginPath();
    c.moveTo(bx, by);
    c.lineTo(bx + scale, by);
    c.strokeStyle = colors.muted;
    c.lineWidth = 3;
    c.stroke();
    label(c, bx + scale + 8, by + 4, "1 mm", { color: colors.muted, light: true });
  }

  restart();
  trip = { time: 0, way: circle };
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (trip && !map.busy) {
        trip.time = Math.min(1, trip.time + Math.min(dt, 0.05) / ROUND);
        const { time, way } = trip;
        go(way(time));
        if (time === 1) trip = null;
      }
      if (view.dirty || map.dirty) {
        draw();
        drawMap();
      }
      view.dirty = map.dirty = false;
    },
  };
}
