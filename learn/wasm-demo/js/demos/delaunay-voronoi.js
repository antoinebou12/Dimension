// The Voronoi cells and the Delaunay triangles of the same points, and Lloyd's method.

import { groups, lines } from "../fields.js";
import { nanoseconds } from "../flat.js";
import { Board } from "../points.js";
import { mover } from "../mover.js";
import { choice, controls, digits, legend, readouts } from "../ui.js";
import { colors, fade, mix } from "../view.js";

const COUNTS = [3, 5, 10, 20, 40, 80, 150, 300, 600];
/** Steps of Lloyd's method per second. */
const PACE = 30;
/** The method stops when no point moves farther than this in one step. */
const STILL = 2e-4;

export function mount(root, { DelaunayMap, delaunayCircles, delaunayEven, delaunayPoints }) {
  const show = choice(root, "What to show", [["both", "Both"], ["cells", "Voronoi cells"], ["triangles", "Delaunay triangles"]], "both", () => (view.dirty = true));
  const board = new Board(root, "Points with their Voronoi cells and the Delaunay triangles between them", "tall", (i) => {
    change();
    panel.update(i);
  });
  const { view } = board;
  legend(root, [["s1", "Voronoi cells, with a stronger blue if they are larger"], ["s2", "Delaunay triangles"]]);
  const row = controls(root);
  const kind = row.select("Points", [["scattered", "Scattered"], ["clusters", "In three groups"], ["grid", "On a grid"], ["circle", "On a circle"]], "scattered", () => load());
  const count = row.slider("Number of points", { min: 0, max: COUNTS.length - 1, value: 4, format: (v) => COUNTS[v] }, () => load());
  const button = row.button("Even out the points", () => run(!running));
  const circles = row.toggle("Circles of the triangles", false, () => (view.dirty = true));
  const out = readouts(root, {
    triangles: "Triangles",
    edges: "Sides of triangles",
    angle: "Smallest angle",
    ratio: "Largest cell / smallest cell",
    time: "Time for triangles and cells",
  });
  const panel = mover(root, {
    title: "Move a point with sliders", name: "Point", axes: ["Left to right", "Down to up"], low: -0.96, high: 0.96,
    count: () => board.places.length,
    get: (i) => board.places[i],
    move: (i, place) => {
      board.place(i, place);
      change();
    },
  });

  let running = false;
  let wait = 0;
  let flat = null;
  let map = null;
  let cells = [];
  let areas = [];
  let time = 0;

  function load() {
    run(false);
    board.fill(delaunayPoints(kind.value, COUNTS[count.value], 4));
    // The other kinds spread over the whole picture, but a circle has to stay round.
    const [wide, high] = kind.value === "circle" ? [Math.max(1, board.aspect), Math.max(1, 1 / board.aspect)] : [1, 1];
    board.places = board.places.map(([x, y]) => [x / wide, y / high]);
    change();
    time = nanoseconds((times) => {
      for (let i = 0; i < times; i++) compute().free();
    }) / 1e6;
    panel.update(0);
  }

  function run(on) {
    running = on;
    button.textContent = on ? "Stop" : "Even out the points";
  }

  const compute = () => new DelaunayMap(flat, board.aspect, 1);

  function change() {
    map?.free();
    flat = board.flat();
    map = compute();
    cells = lines(map.cells());
    areas = map.areas();
    view.dirty = true;
  }

  /** One step of Lloyd's method. Returns how far the farthest point has moved. */
  function step() {
    const next = delaunayEven(flat, board.aspect, 1);
    let far = 0;
    groups(next, 2).forEach(([x, y], i) => {
      far = Math.max(far, Math.hypot(x - flat[2 * i], y - flat[2 * i + 1]));
      board.place(i, [x / board.aspect, y]);
    });
    change();
    return far;
  }

  function draw() {
    view.clear();
    const { scale, width, height } = view;
    const [withCells, withTriangles] = [show.value !== "triangles", show.value !== "cells"];
    const triangles = map.triangles();
    if (withCells) {
      const mean = (4 * board.aspect) / cells.length;
      view.push(0, (c) => {
        c.lineJoin = "round";
        cells.forEach((cell, i) => {
          // Half of the mean is pale, and twice the mean is strong.
          const size = Math.min(1, Math.max(0, 0.5 + 0.5 * Math.log2(areas[i] / mean)));
          c.beginPath();
          cell.forEach(([x, y], k) => (k ? c.lineTo : c.moveTo).call(c, width / 2 + scale * x, height / 2 - scale * y));
          c.closePath();
          c.fillStyle = mix(colors.stage, colors.s1, 0.08 + 0.42 * size);
          c.fill();
          c.strokeStyle = colors.s1;
          c.lineWidth = cells.length > 400 ? 1 : 2;
          c.stroke();
        });
      });
    }
    if (withTriangles) board.shapes(flat, triangles, 3, { stroke: colors.s2, width: cells.length > 400 ? 0.8 : 1.5, fill: withCells ? null : fade(colors.s2, 0.08), lift: 2 });
    if (circles.checked && triangles.length) {
      const all = delaunayCircles(flat, triangles);
      board.circles(all, { stroke: fade(colors.ink, cells.length > 100 ? 0.12 : 0.3), width: 1, lift: 3 });
      if (cells.length <= 100) for (const [x, y] of groups(all, 3)) view.dot([x, y, 0], 3.5, colors.s3, { lift: 4 });
    }
    board.dots({ radius: cells.length > 400 ? 1.8 : cells.length > 100 ? 3 : 5 });
    view.flush();

    const count = triangles.length / 3;
    const [largest, smallest] = [Math.max(...areas), Math.min(...areas)];
    out.set({
      triangles: count,
      edges: (3 * count + map.hull().length) / 2,
      angle: count ? `${map.smallestAngle.toFixed(1)}°` : "–",
      ratio: smallest > 0 ? digits(largest / smallest, 3) : "–",
      time: `${digits(time, 2)} ms`,
    });
  }

  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      const fits = !board.fit();
      if (!map || (!fits && kind.value === "circle")) load();
      else if (!fits) change();
      wait += dt;
      if (running && wait > 1 / PACE) {
        wait = 0;
        if (step() < STILL) run(false);
        panel.update();
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
