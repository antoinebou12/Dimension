// The table behind word vectors: which words have which neighbors, as counts or compared with chance.

import { View, colors, mix } from "../view.js";
import { choice, h, readouts, stage } from "../ui.js";
import { block, fixed, formula, fraction, live, onDrag, tone, write } from "../language.js";

const TONES = ["s1", "s2", "s3", "word-4", "word-5", "word-6", "ink-2", "muted"];

export function mount(root, { WordArrows, arrowWords, arrowGroups, arrowCosine }) {
  const names = arrowWords();
  const groups = arrowGroups();
  const count = names.length;
  // The same sentences as in the training above.
  const model = new WordArrows(3000, 2, 4);
  const counts = model.neighborCounts();
  const compared = model.mutualInformation();
  model.free();
  const sums = names.map((_, i) => counts.slice(i * count, (i + 1) * count).reduce((a, b) => a + b, 0));
  const all = sums.reduce((a, b) => a + b, 0);
  const most = Math.max(...counts);

  const mode = choice(root, "Table", [["chance", "Compared with chance"], ["counts", "Counts"]], "chance", () => (dirty = true));
  const canvas = stage(root, "A table with one row and one column for each word. Dark cells are frequent neighbors.", "tall");
  canvas.classList.add("grab", "counts-stage");
  const numbers = readouts(root, { pair: "Chosen pair", count: "Times that they are neighbors", chance: "By chance it would be", similar: "Rows most similar to this one" });
  const box = h("div");
  root.append(box);
  const show = formula(box, `cell = max(0, ln ${fraction("count · all", "row sum · column sum")})`, [
    ["count", "how often both words are at most two places apart"],
    ["row sum, column sum", "all neighbors of the one word, and of the other"],
    ["all", "the sum of the whole table"],
  ]);

  const view = new View(canvas, { flat: true });
  let [row, column] = [names.indexOf("dog"), names.indexOf("runs")];
  let place = null;
  let dirty = true;

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const cell = Math.min((width - 70) / count, (height - 64) / count);
    const x0 = (width - 60 - cell * count) / 2 + 56;
    const y0 = 54;
    place = { x0, y0, cell };
    const font = (bold) => `${bold ? 700 : 400} ${Math.min(12, Math.max(7.5, cell * 0.86))}px system-ui, sans-serif`;
    names.forEach((name, i) => {
      const color = tone(TONES[groups[i]]);
      write(c, name, x0 - 5, y0 + (i + 0.78) * cell, { align: "right", edge: false, color: i === row ? colors.ink : color, font: font(i === row) });
      c.save();
      c.translate(x0 + (i + 0.75) * cell, y0 - 5);
      c.rotate(-Math.PI / 2);
      write(c, name, 0, 0, { edge: false, color: i === column ? colors.ink : color, font: font(i === column) });
      c.restore();
    });
    const chance = mode.value === "chance";
    for (let i = 0; i < count; i++) {
      for (let j = 0; j < count; j++) {
        const at = i * count + j;
        // Few pairs have large counts, so the root makes the small ones visible.
        const share = chance ? Math.min(1, compared[at] / 3) : Math.sqrt(counts[at] / most);
        c.fillStyle = mix(colors.mid, colors.s1, share);
        c.fillRect(x0 + j * cell, y0 + i * cell, cell - 1, cell - 1);
      }
    }
    block(c, x0 - 1, y0 + row * cell - 1, cell * count + 1, cell + 1, { stroke: colors.s2, line: 1.5 });
    block(c, x0 + column * cell - 1, y0 - 1, cell + 1, cell * count + 1, { stroke: colors.s2, line: 1.5 });

    const table = chance ? compared : counts;
    const rowOf = (i) => table.slice(i * count, (i + 1) * count);
    const similar = names.map((name, i) => [name, i === row ? -1 : arrowCosine(rowOf(row), rowOf(i))]).sort((a, b) => b[1] - a[1]).slice(0, 3);
    const n = counts[row * count + column];
    const expected = (sums[row] * sums[column]) / all;
    numbers.set({
      pair: `${names[row]}, ${names[column]}`,
      count: n.toLocaleString("en"),
      chance: fixed(expected, 1),
      similar: similar.map(([name, cos]) => `${name} ${fixed(cos)}`).join(", "),
    });
    show(`cell of ${live(names[row], "s2")} and ${live(names[column], "s2")} = max(0, ln ${fraction(`${n} · ${all}`, `${sums[row]} · ${sums[column]}`)}) = ${n ? `max(0, ${fixed(Math.log(n / expected))})` : "max(0, −∞)"} = ${live(fixed(compared[row * count + column]))}`);
  }

  onDrag(canvas, (x, y) => {
    if (!place) return false;
    const inside = (v) => Math.max(0, Math.min(count - 1, Math.floor(v / place.cell)));
    [row, column] = [inside(y - place.y0), inside(x - place.x0)];
    dirty = true;
    return true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const move = { ArrowLeft: [0, -1], ArrowRight: [0, 1], ArrowUp: [-1, 0], ArrowDown: [1, 0] }[e.key];
    if (!move) return;
    e.preventDefault();
    [row, column] = [(row + move[0] + count) % count, (column + move[1] + count) % count];
    dirty = true;
  });

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
