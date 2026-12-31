// The same solid with few pieces and with many, and what every number of pieces costs.

import { View } from "../view.js";
import { Solids } from "../solids.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { NAMES, SOLIDS, look, share, tone } from "../convex-pieces.js";

/** Milliseconds of computing for each picture. */
const BUDGET = 9;
const COUNTS = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32];

export function mount(root, { ConvexLab, dentedSolid }) {
  const shape = choice(root, "Solid", NAMES, "duck", () => restart());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const sides = [side("Few", 3, 0), side("Many", 9, 1)];
  const say = caption(root);
  const chart = lineChart(root, { title: "Volume that the pieces have too much", x: "Pieces", y: "Extra volume", height: 230, format: (v) => `${Math.round(v)} %` });
  let whole = 1;
  let mesh = null;
  let results, lab, phase;

  function side(name, start, index) {
    const box = h("div", {}, h("h3", {}, name));
    pair.append(box);
    const view = new View(stage(box, `The solid as ${name.toLowerCase()} convex pieces`), SOLIDS.duck);
    const numbers = readouts(box, { pieces: "Pieces", extra: "Extra volume" });
    const pick = controls(box).slider("Most pieces", { min: 0, max: COUNTS.length - 1, value: start, format: (i) => COUNTS[i] }, () => show());
    return { index, view, solids: new Solids(view), numbers, pick };
  }

  function restart() {
    for (const s of sides) for (const { meshes } of results?.values() ?? []) meshes[s.index].forEach((m) => s.solids.free(m));
    lab?.free();
    mesh?.free();
    mesh = dentedSolid(shape.value);
    whole = mesh.volume;
    [results, lab] = [new Map(), null];
    for (const s of sides) {
      Object.assign(s.view, SOLIDS[shape.value]);
      s.view.resize();
    }
  }

  /** One cut or one join for the next number of pieces. The two that you see come first. */
  function advance() {
    const wanted = [...sides.map((s) => COUNTS[s.pick.value]), ...COUNTS].find((n) => !results.has(n));
    if (!lab) {
      lab = new ConvexLab(mesh, wanted, 0.0005, 32);
      [lab.wanted, phase] = [wanted, "cut"];
    } else if (phase === "cut") {
      if (!lab.cut().length) phase = "join";
    } else if (!lab.join().length) {
      lab.settle();
      const volume = lab.volumes().reduce((a, b) => a + b, 0);
      const looks = Array.from(lab.ids(), (_, i) => look(lab.piece(i)));
      results.set(lab.wanted, {
        count: looks.length,
        extra: Math.max(0, volume / whole - 1),
        // Each stage has its own graphics memory, so it needs its own copies.
        meshes: sides.map(() => looks.map((l) => ({ ...l.mesh }))),
      });
      lab.free();
      lab = null;
      show();
    }
  }

  function show() {
    for (const s of sides) {
      const found = results.get(COUNTS[s.pick.value]);
      if (found) s.numbers.set({ pieces: found.count, extra: share(found.extra) });
      s.view.dirty = true;
    }
    const points = COUNTS.filter((n) => results.has(n)).map((n) => [results.get(n).count, 100 * results.get(n).extra]);
    chart.update({ series: [{ name: "Extra", color: "s1", points }] });
    const [few, many] = sides.map((s) => results.get(COUNTS[s.pick.value]));
    if (few && many) say(`${few.count} against ${many.count} pieces: the extra volume goes from ${share(few.extra)} to ${share(many.extra)}, but the physics has ${(many.count / few.count).toFixed(1).replace(".0", "")} times as many shapes to look at.`);
  }

  function draw({ index, view, solids, pick }) {
    const pieces = results.get(COUNTS[pick.value])?.meshes[index] ?? [];
    view.clear();
    solids.draw(pieces.map((piece, i) => ({ mesh: piece, color: tone(i) })));
    view.flush();
  }

  restart();
  return {
    redraw() {
      for (const s of sides) s.view.dirty = true;
    },
    frame() {
      const begin = performance.now();
      while (results.size < COUNTS.length && performance.now() - begin < BUDGET) advance();
      for (const s of sides) {
        if (!s.view.dirty) continue;
        s.view.dirty = false;
        draw(s);
      }
    },
  };
}
