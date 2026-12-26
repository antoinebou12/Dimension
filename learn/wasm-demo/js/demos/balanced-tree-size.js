// The shape and the height of both trees with up to a thousand keys.

import { colors, sequential } from "../view.js";
import { lineChart } from "../chart.js";
import { choice, controls, h, readouts } from "../ui.js";
import { groups, sheet } from "../flat.js";

const MOST = 1000;

export function mount(root, { KeyTree, treeHeights }) {
  const order = choice(root, "Order of the numbers", [["random", "Random order"], ["sorted", "Sorted"]], "random", () => build());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const lanes = [["With rotations", true], ["Without rotations", false]].map(([name, balanced]) => {
    const cell = h("div", {}, h("h3", {}, name));
    pair.append(cell);
    return { balanced, view: sheet(cell, `The shape of a large search tree, ${name.toLowerCase()}`, "low") };
  });
  const numbers = readouts(root, { size: "Numbers", low: "Height with rotations", high: "Height without", bound: "1.44 · log₂ n" });
  const count = controls(root).slider("Numbers in the tree", { min: 50, max: MOST, step: 50, value: 300 }, () => build());
  const chart = lineChart(root, { title: "Height of the tree", x: "Numbers in the tree", y: "levels" });
  let dirty = true;

  function build() {
    // Every order takes the first numbers of the same list, as the chart does.
    const heights = groups(treeHeights(order.value, MOST, 50), 3);
    const line = (i) => heights.map((row) => [row[0], row[i]]);
    const best = heights.map(([n]) => [n, Math.log2(n + 1)]);
    const series = [
      { name: "With", color: "s1", points: line(1) },
      { name: "Without", color: "s2", points: line(2) },
      { name: "log₂ n", quiet: true, points: best },
    ];
    chart.update({ series, marker: count.value });
    const row = heights.find(([n]) => n === count.value);
    numbers.set({ size: row[0], low: row[1], high: row[2], bound: (1.44 * Math.log2(row[0])).toFixed(1) });
    for (const lane of lanes) {
      const tree = new KeyTree(lane.balanced);
      lane.nodes = groups(tree.fill(order.value, MOST, count.value).subarray(2), 4);
      lane.levels = tree.height;
      tree.free();
    }
    dirty = true;
  }

  function draw({ view, nodes, levels }) {
    const c = view.context;
    const down = Math.min(16, (view.height - 20) / Math.max(1, levels - 1));
    const at = ([, level], i) => [8 + ((view.width - 16) * (i + 0.5)) / nodes.length, 10 + level * down];
    view.clear();
    c.lineWidth = 0.8;
    c.strokeStyle = colors.muted;
    c.beginPath();
    nodes.forEach((node, i) => {
      if (!node[2]) return;
      c.moveTo(...at(node, i));
      c.lineTo(...at(nodes[node[2] - 1], node[2] - 1));
    });
    c.stroke();
    nodes.forEach((node, i) => {
      c.fillStyle = sequential(1 - node[1] / levels);
      const [x, y] = at(node, i);
      c.fillRect(x - 1.5, y - 1.5, 3, 3);
    });
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (!dirty && !lanes.some(({ view }) => view.dirty)) return;
      for (const lane of lanes) {
        draw(lane);
        lane.view.dirty = false;
      }
      dirty = false;
    },
  };
}
