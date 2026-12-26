// The colors of a picture as points in 3D, and the k colors that k-means finds for them.

import { View, colors } from "../view.js";
import { controls, h, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { Pixels } from "../pixels.js";

const [WIDTH, HEIGHT] = [160, 100];
/** A small copy of the picture, to try every number of colors. */
const [SMALL_WIDTH, SMALL_HEIGHT] = [80, 50];
const MOST = 32;
/** One of so many pixels is a point in the cloud. */
const EVERY = 6;

/** Red, green and blue from 0 to 255 as a place in a cube from −1 to 1. */
const place = (r, g, b) => [r / 127.5 - 1, g / 127.5 - 1, b / 127.5 - 1];
const css = (r, g, b) => `rgb(${Math.round(r)}, ${Math.round(g)}, ${Math.round(b)})`;
const hex = (...v) => `#${v.map((x) => Math.round(x).toString(16).padStart(2, "0")).join("")}`;

export function mount(root, { KmeansPicture }) {
  const canvas = stage(root, "The colors of the picture as a cloud of points in a cube. The axes are red, green and blue", "tall");
  const bar = controls(root);
  const count = bar.slider("Colors", { min: 1, max: MOST, value: 8 }, () => (changed = true));
  const pull = bar.slider("Move each pixel to its center", { min: 0, max: 100, value: 0, format: (v) => `${v}%` }, () => (view.dirty = true));
  const turning = bar.toggle("Turn", !matchMedia("(prefers-reduced-motion: reduce)").matches);
  const row = h("div", { class: "pair" });
  root.append(row);
  const [before, after] = ["Before", "After"].map((name) => {
    const title = h("h3", {}, name);
    const cell = h("div", {}, title);
    row.append(cell);
    return { title, view: new View(stage(cell, `The picture ${name.toLowerCase()}`, "photo"), { flat: true }), pixels: new Pixels(WIDTH, HEIGHT) };
  });
  const numbers = readouts(root, { size: "Memory", error: "Typical error", rounds: "Rounds", work: "Distances with the bounds", time: "Time with the bounds", plain: "Time without them" });
  const chart = lineChart(root, { title: "Typical error for each number of colors", x: "Colors", y: "Error", height: 210 });

  const view = new View(canvas, { fit: [1.75, 1.6], yaw: 0.7, pitch: 0.3 });
  const picture = new KmeansPicture(WIDTH, HEIGHT);
  const small = new KmeansPicture(SMALL_WIDTH, SMALL_HEIGHT);
  const bytes = picture.pixels();
  before.pixels.rgb(bytes);
  before.title.textContent = `Before: ${picture.countColors().toLocaleString("en")} colors`;
  const cloud = [];
  for (let i = 0; i < WIDTH * HEIGHT; i += EVERY) {
    const [r, g, b] = bytes.subarray(3 * i, 3 * i + 3);
    cloud.push({ pixel: i, at: place(r, g, b), color: css(r, g, b) });
  }
  let centers = [];
  let labels = new Uint32Array();
  /** Seconds until both versions run once more for a fair time, so that they do not disturb the slider. */
  let wait = 0;
  let flat = true;
  let changed = false;
  const errors = [];

  function timed(bounds) {
    const start = performance.now();
    picture.reduce(count.value, bounds);
    return performance.now() - start;
  }

  function reduce() {
    picture.reduce(count.value, true);
    const chosen = picture.centers();
    labels = picture.labels();
    const members = new Uint32Array(count.value);
    for (const label of labels) members[label] += 1;
    centers = Array.from(members, (size, i) => {
      const color = chosen.subarray(3 * i, 3 * i + 3);
      return { at: place(...color), color: hex(...color), radius: 0.03 + 0.14 * Math.cbrt(size / labels.length) };
    });
    after.pixels.rgb(picture.reduced());
    after.title.textContent = `After: ${count.value} ${count.value === 1 ? "color" : "colors"}`;
    const all = picture.rounds() * labels.length * count.value;
    const bits = Math.ceil(Math.log2(count.value));
    numbers.set({
      size: `${bits} instead of 24 bits per pixel`,
      error: `${picture.error().toFixed(1)} of 255`,
      rounds: picture.rounds(),
      work: `${Math.round((100 * picture.distances()) / all)}% of ${(all / 1e6).toFixed(2)} million`,
      time: "…",
      plain: "…",
    });
    chart.update({ marker: count.value });
    wait = 0.4;
    changed = false;
    flat = view.dirty = true;
  }

  function draw() {
    view.clear();
    view.wireBox([-1, -1, -1], [1, 1, 1], colors.line, 1, { lift: -50 });
    for (const [name, end] of [["red", [1, -1, -1]], ["green", [-1, 1, -1]], ["blue", [-1, -1, 1]]]) {
      view.line([-1, -1, -1], end, colors.muted, 2, { lift: -50 });
      view.text(end, name, { color: colors.muted });
    }
    const t = pull.value / 100;
    for (const { pixel, at, color } of cloud) {
      const goal = centers[labels[pixel]].at;
      const [x, y, z] = view.project(t ? at.map((v, k) => v + (goal[k] - v) * t) : at);
      view.push(z, (c) => {
        c.fillStyle = color;
        c.fillRect(x - 1.6, y - 1.6, 3.2, 3.2);
      });
    }
    for (const { at, color, radius } of centers) {
      const [x, y, z, k] = view.project(at);
      view.push(z, (c) => {
        c.beginPath();
        c.arc(x, y, radius * k, 0, 7);
        c.fillStyle = color;
        c.fill();
        c.lineWidth = 2;
        c.strokeStyle = colors.ink;
        c.stroke();
      });
    }
    view.flush();
  }

  canvas.addEventListener("pointerdown", () => (turning.checked = false));
  canvas.addEventListener("keydown", (e) => e.key.startsWith("Arrow") && (turning.checked = false));
  reduce();
  return {
    redraw: () => (flat = view.dirty = true),
    frame(dt) {
      if (changed) reduce();
      if (wait > 0 && (wait -= dt) <= 0) numbers.set({ plain: `${timed(false).toFixed(1)} ms`, time: `${timed(true).toFixed(1)} ms` });
      if (errors.length < MOST) {
        small.reduce(errors.length + 1, true);
        errors.push([errors.length + 1, small.error()]);
        chart.update({ series: [{ name: "Error", color: "s1", points: errors }] });
      }
      if (turning.checked) view.turn(0.25 * dt, 0);
      if (view.dirty) draw();
      view.dirty = false;
      for (const { view: paper, pixels } of [before, after]) {
        if (flat || paper.dirty) pixels.fit(paper);
        paper.dirty = false;
      }
      flat = false;
    },
  };
}
