// The same bent and twisted arm eight times, each with another way to move the skin.

import { View, colors, mix } from "../view.js";
import { caption, controls, h, stage } from "../ui.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";
import { barChart } from "../chart.js";
import { clamp } from "../math.js";
import { iconButton } from "../icons.js";

/** In the order of `Way::ALL` in Rust. */
const WAYS = [
  ["Linear blending", "1988"], ["Spherical blend", "2005"], ["Dual quaternions", "2007"], ["Twist and bend", "2012"],
  ["Bulge-free", "2014"], ["Delta mush", "2014"], ["Centers of rotation", "2016"], ["Direct delta mush", "2019"],
];
/** Distances between the arms, and how much of the arm around the elbow counts for the volume. */
const [WIDE, HIGH, REACH] = [0.6, 0.48, 0.09];
/** A loss or a gain of this part of the volume has the full color. */
const FULL = 0.6;
/** Radians in a second. */
const FASTEST = 2.5;
const radians = (degrees) => (degrees * Math.PI) / 180;
const degrees = (v) => `${v}°`;

export function mount(root, { SkinLab }) {
  const view = new View(stage(root, "Eight arms with the same bones. The skin is red where it lost volume. Drag to look from another side.", "tall"), { yaw: 0, pitch: 0.25 });
  const say = caption(root);
  const bar = controls(root);
  const twist = bar.slider("Twist the forearm", { min: -175, max: 175, step: 5, value: 170, format: degrees }, () => (playing = false));
  const elbow = bar.slider("Bend the elbow", { min: 0, max: 130, step: 5, value: 0, format: degrees }, () => (playing = false));
  const go = (a, b) => () => {
    [twist.value, elbow.value] = [a, b];
    playing = false;
  };
  iconButton(bar, "twist", "Candy paper", go(170, 0));
  iconButton(bar, "bend", "Sharp elbow", go(0, 125));
  iconButton(bar, "both", "Both", go(120, 95));
  const chart = barChart(root, { title: "Volume around the elbow that is left", format: (x) => `${Math.round(100 * x)} %` });

  const lab = new SkinLab();
  const solids = new Solids(view);
  const triangles = lab.triangles();
  const skins = WAYS.map((_, i) => new ClothSkin(triangles, lab.show(i), { half: 0.0004 }));
  const now = [0, 0];
  let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let clock = 0;

  /** Rows and columns that fit to the shape of the picture. */
  function layout() {
    const columns = view.width < 520 ? 2 : 4;
    const wide = columns === 2 ? 0.85 : WIDE;
    const rows = WAYS.length / columns;
    const fit = [0.5 * wide * columns, 0.5 * HIGH * rows + (columns === 2 ? 0.1 : 0.02)];
    if (view.fit[0] !== fit[0]) {
      view.fit = fit;
      view.resize();
    }
    return WAYS.map((_, i) => [((i % columns) - (columns - 1) / 2) * wide, ((rows - 1) / 2 - Math.floor(i / columns)) * HIGH]);
  }

  /** The color of skin that lost nothing, and the one that lost a lot. More volume goes the other way. */
  const paint = () => [mix(colors.shape, "#24405c", 0.45), colors.low];

  function update() {
    lab.setPose(now[1], now[0]);
    const bars = WAYS.map(([name], i) => {
      const points = lab.show(i);
      skins[i].move(points, lab.local().map((part) => clamp((1 - part) / FULL, -1, 1)));
      const left = lab.volume(REACH);
      return { name, value: left, color: left < 0.85 ? "low" : left > 1.05 ? "s1" : "s3" };
    });
    chart.update(bars, { max: 1.2 });
    return bars;
  }

  function draw() {
    const places = layout();
    const [color, core] = paint();
    // The arms stand next to each other on the screen, however you turn them.
    const at = places.map(([x, y]) => view.fromView([x, y, 0]));
    view.clear();
    solids.draw(skins.map((mesh, i) => ({ mesh, place: at[i], color, core })));
    WAYS.forEach(([name, year], i) => {
      const [x, y] = places[i];
      const place = view.fromView([x, y - 0.155, 0]);
      view.text(place, name, { dx: 0, dy: 0, align: "center" });
      view.text(place, `${year}, ${Math.round(100 * bars[i].value)} %`, { dx: 0, dy: 16, align: "center", color: colors.muted });
    });
    view.flush();
  }

  let bars = update();
  return {
    redraw: draw,
    frame(dt) {
      if (playing) {
        clock += dt;
        const part = clock % 8;
        twist.value = part < 4 ? 170 : 0;
        elbow.value = part < 4 ? 0 : 125;
      }
      const goal = [radians(twist.value), radians(elbow.value)];
      const moves = goal.some((g, i) => Math.abs(g - now[i]) > 1e-4);
      if (moves) {
        goal.forEach((g, i) => (now[i] += clamp(g - now[i], -FASTEST * dt, FASTEST * dt)));
        bars = update();
      }
      if (moves || view.dirty) {
        view.dirty = false;
        draw();
      }
      const [twisted, bent] = [Math.abs(twist.value), elbow.value];
      say(twisted > 90 && bent > 60
        ? "Bent and twisted at once. This is where the newer ways show their worth."
        : twisted > 90
          ? "The first arm looks like candy paper. Delta mush starts from the same skin, so it can only repair a part of it. All ways with quaternions stay round."
          : bent > 60
            ? "Linear blending loses volume at the elbow, and dual quaternions make its outside too thick. Look for the arm that is neither red nor bright."
            : "With small angles, you can hardly see a difference.");
    },
  };
}
