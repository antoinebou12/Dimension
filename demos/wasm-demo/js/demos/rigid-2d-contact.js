// How two convex shapes find their contact: all axes, two edges, two cuts, and at most two points.

import { View, colors, fade, mix, draggable } from "../view.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";

const PAIRS = {
  boxes: { names: ["plank", "box"], places: [[-0.2, -0.45, 0.05], [0.6, 0.38, 0.02]] },
  corner: { names: ["plank", "box"], places: [[0, -0.6, 0], [0.2, 0.5, 0.72]] },
  hexagon: { names: ["triangle", "hexagon"], places: [[-0.55, -0.3, 0.2], [0.55, 0.3, 0.35]] },
  capsule: { names: ["plank", "capsule"], places: [[0, -0.55, 0.1], [0.3, 0.08, 0.02]] },
  circle: { names: ["box", "circle"], places: [[-0.4, -0.35, 0.3], [0.55, 0.5, 0]] },
};
/** Gap up to which two shapes count as touching, in meters. */
const MARGIN = 0.05;

const pairs = (flat) => Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], 0]);

export function mount(root, { FlatContact }) {
  let contact = null;
  let places = [];
  let axes = [];
  let edges = null;
  let result = null;

  const pick = choice(root, "Shapes", [["boxes", "Edge on edge"], ["corner", "Corner on edge"], ["hexagon", "Triangle and hexagon"], ["capsule", "Capsule"], ["circle", "Circle"]], "boxes", load);
  const view = new View(stage(root, "Two shapes that overlap. Lines show the tested axes, the two edges and the contact points.", "grab"), { flat: true, fit: [2.6, 1.55] });
  legend(root, [["s1", "First shape"], ["s2", "Second shape"], ["s3", "Contact"]]);
  const say = caption(root);
  const steps = player(root, { label: "Step", onChange: () => (view.dirty = true), interval: 1.1 });
  const row = controls(root);
  const turn = row.slider("Turn of the second shape", { min: -180, max: 180, step: 1, value: 0, format: (v) => `${v}°` }, (v) => {
    places[1][2] = (v * Math.PI) / 180;
    find();
  });
  const out = readouts(root, { axes: "Axes to test", gap: "Largest gap", points: "Contact points" });

  draggable(view, () => places.map((place) => ({
    at: [place[0], place[1], 0],
    reach: 80,
    move: ([x, y]) => {
      place[0] = Math.max(-2.2, Math.min(2.2, x));
      place[1] = Math.max(-1.2, Math.min(1.2, y));
      find();
    },
  })));

  function load() {
    const { names, places: start } = PAIRS[pick.value];
    contact?.free();
    contact = new FlatContact(...names);
    places = start.map((place) => [...place]);
    turn.value = Math.round((places[1][2] * 180) / Math.PI);
    steps.restart();
    find();
  }

  function find() {
    contact.collide(places[0], places[1], MARGIN);
    const flat = contact.axes();
    axes = Array.from({ length: flat.length / 8 }, (_, i) => {
      const [owner, ax, ay, bx, by, nx, ny, gap] = flat.subarray(8 * i, 8 * i + 8);
      return { owner, ends: [[ax, ay, 0], [bx, by, 0]], normal: [nx, ny, 0], gap };
    });
    const e = contact.edges();
    edges = e.length ? { owner: e[0], corner: e[1] > 0, reference: pairs(e.subarray(2, 6)), incident: pairs(e.subarray(6, 10)), clipped: pairs(e.subarray(10, 14)) } : null;
    const c = contact.contact();
    result = c.length ? { normal: [c[0], c[1], 0], points: Array.from({ length: (c.length - 2) / 3 }, (_, i) => [c[2 + 3 * i], c[3 + 3 * i], c[4 + 3 * i]]) } : null;
    // One step per axis, then the two edges, the cut and the points.
    steps.setMax(axes.length ? axes.length + (edges ? 4 : 1) : 1);
    out.set({
      axes: axes.length || "none",
      gap: axes.length ? `${digits(100 * Math.max(...axes.map((a) => a.gap)), 3)} cm` : "–",
      points: result?.points.length ?? 0,
    });
    view.dirty = true;
  }

  function shape(which, strong) {
    const color = which ? colors.s2 : colors.s1;
    view.polygon(pairs(contact.outline(which)), {
      fill: fade(mix(color, colors.stage, 0.35), strong ? 0.55 : 0.4), stroke: color, width: 2, lift: -10,
    });
  }

  /** The points of a result with their normal. */
  function points() {
    if (!result) return;
    const [nx, ny] = result.normal;
    for (const [x, y] of result.points) {
      view.arrow([x, y, 0], [0.5 * nx, 0.5 * ny, 0], colors.s3, 3, 5);
      view.dot([x, y, 0], 6, colors.s3, { lift: 6 });
    }
  }

  function longLine([a, b], color, width, dash) {
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const k = 6 / Math.hypot(dx, dy);
    view.line([a[0] - k * dx, a[1] - k * dy, 0], [b[0] + k * dx, b[1] + k * dy, 0], color, width, { dash, lift: -5 });
  }

  function drawAxis({ owner, ends, normal, gap }, bright) {
    const color = bright ? (owner ? colors.s2 : colors.s1) : colors.muted;
    const middle = [(ends[0][0] + ends[1][0]) / 2, (ends[0][1] + ends[1][1]) / 2, 0];
    longLine(ends, fade(color, 0.7), 1.5, [6, 5]);
    view.line(...ends, color, 5, { lift: 2 });
    view.arrow(middle, [0.45 * normal[0], 0.45 * normal[1], 0], color, 2.5, 3);
    // From the edge to the deepest corner of the other shape.
    const tip = [middle[0] + gap * normal[0], middle[1] + gap * normal[1], 0];
    const apart = [6 * -normal[1], 6 * normal[0]];
    view.line([tip[0] - apart[0], tip[1] - apart[1], 0], [tip[0] + apart[0], tip[1] + apart[1], 0], fade(color, 0.7), 1.5, { dash: [2, 5], lift: -5 });
    view.text(middle, `${digits(100 * gap, 3)} cm`, { dx: 14 * normal[0] + 8, dy: -34 * normal[1], color: colors.ink });
  }

  function draw() {
    view.clear();
    const step = steps.step;
    shape(0, step === 0);
    shape(1, step === 0);
    const best = axes.reduce((a, b) => (b.gap > (a?.gap ?? -Infinity) ? b : a), null);
    const after = step - axes.length;

    if (!axes.length) {
      if (step > 0) points();
      say(step === 0
        ? "A circle has no edges, so there is no axis to test. Its center is a point with a radius."
        : result ? "The nearest point of the other shape gives the normal, and there is always only one contact point." : "The nearest point is farther away than the radius, so nothing touches.");
    } else if (step === 0) {
      say(`Do these two touch? In 2D, only the directions of their ${axes.length} edges can keep them apart.`);
    } else if (after <= 0) {
      const axis = axes[step - 1];
      drawAxis(axis, true);
      const apart = axis.gap > contact.radius(0) + contact.radius(1);
      const whose = axis.owner ? "second" : "first";
      say(apart
        ? `Edge ${step} of ${axes.length}, from the ${whose} shape: all of the other shape lies in front of it. A gap, so they do not touch.`
        : `Edge ${step} of ${axes.length}, from the ${whose} shape: the other shape reaches ${digits(-100 * axis.gap, 3)} cm behind it.`);
    } else if (!edges) {
      drawAxis(best, true);
      say(`The best axis keeps the shapes ${digits(100 * best.gap, 3)} cm apart. There is no contact, and no more work.`);
    } else {
      const own = edges.owner ? colors.s2 : colors.s1;
      const other = edges.owner ? colors.s1 : colors.s2;
      if (after < 4) view.line(...edges.reference, own, 6, { lift: 2 });
      if (after === 1) {
        drawAxis(best, true);
        say("This edge has the largest gap, or the smallest overlap. It becomes the reference edge, and its normal is the normal of the contact.");
      } else if (after === 2) {
        view.line(...edges.incident, other, 6, { lift: 3 });
        say("The edge of the other shape that faces it the most is the incident edge.");
      } else if (after === 3) {
        const [a, b] = edges.reference;
        const n = [-(b[1] - a[1]), b[0] - a[0]];
        for (const end of [a, b]) longLine([end, [end[0] + n[0], end[1] + n[1], 0]], fade(own, 0.7), 1.5, [6, 5]);
        view.line(...edges.incident, fade(other, 0.35), 6, { lift: 3 });
        if (!edges.corner) view.line(...edges.clipped, other, 6, { lift: 4 });
        say(edges.corner
          ? "The incident edge lies beside the reference edge, so two corners meet and make a single point."
          : "Two lines through the ends of the reference edge cut off what sticks out on both sides.");
      } else {
        points();
        const count = result.points.length;
        const depths = result.points.map((p) => digits(-100 * p[2], 3)).join(" cm and ");
        say(count === 2
          ? `Both ends that are left are contact points, ${depths} cm deep. Two points are enough to stop a turn, so a box stands on them.`
          : `Only one end is deep enough. The contact is a single point, ${depths} cm deep, and the shape can tip over it.`);
      }
    }
    view.flush();
  }

  load();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
