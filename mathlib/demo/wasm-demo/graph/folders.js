// Three orders in which one can visit a tree, and what each one is good for.

import { View, colors, fade, mix } from "../../demos/js/view.js";
import { caption, choice, player, stage } from "../../demos/js/ui.js";
import { stroke } from "./net.js";

/** Name, the folder that it is in, and its size in MB. Folders have no own size. */
const FILES = [
  ["home", -1, 0], ["photos", 0, 0], ["work", 0, 0], ["notes", 0, 1], ["beach", 1, 8], ["2025", 1, 0], ["plan", 2, 2], ["film", 2, 40],
  ["cat", 5, 5], ["dog", 5, 6],
];
const SPOTS = [[0, 1.5], [-2.2, 0.5], [1, 0.5], [2.9, 0.5], [-3.1, -0.5], [-1.3, -0.5], [0.4, -0.5], [1.7, -0.5], [-1.9, -1.5], [-0.7, -1.5]];
const ORDERS = {
  pre: ["Folder first", "dfsPreorder"],
  post: ["Folder last", "dfsPostorder"],
  level: ["Level by level", "bfs"],
};
const isFolder = (i) => FILES.some(([, inside]) => inside === i);

export function mount(root, lib) {
  const how = choice(root, "Order", Object.entries(ORDERS).map(([id, [name]]) => [id, name]), "post", () => {
    play.restart();
    visit();
  });
  const view = new View(stage(root, "Folders and files as a tree, with the number of each visit.", "folder-stage"), { flat: true, fit: [3.7, 2.05], orbit: false });
  const say = caption(root);
  const play = player(root, { label: "Visit", interval: 0.8, onChange: () => explain() });
  let order = [];

  function visit() {
    const call = ORDERS[how.value][1];
    const edges = FILES.flatMap(([, inside], i) => (i ? [[inside, i, 1]] : []));
    // DFS starts with the newest neighbor, so the left one is added last.
    if (call !== "bfs") edges.reverse();
    const graph = lib.WasmGraph.fromEdges(FILES.length, new Float64Array(edges.flat()));
    if (call === "bfs") {
      const result = graph.bfs(0);
      order = Array.from(result.getOrder());
      result.free();
    } else {
      order = Array.from(graph[call](0));
    }
    graph.free();
    play.setMax(order.length);
    explain();
  }

  /** The size of a file, or of a folder whose content was visited before it. */
  const size = (i) => FILES[i][2] + FILES.reduce((sum, [, inside], k) => sum + (inside === i ? size(k) : 0), 0);

  function explain() {
    if (!order.length) return;
    view.dirty = true;
    const now = order[play.step - 1];
    if (now === undefined) return say("Nothing is visited yet.");
    const name = FILES[now][0];
    const text = {
      pre: isFolder(now) ? `First the folder "${name}", then all that is in it. A list of files is written like this.` : `The file "${name}" comes right after its folder.`,
      post: isFolder(now) ? `All that is in "${name}" was visited before, so its size is known now: ${size(now)} MB. This order also deletes folders safely.` : `The file "${name}" has ${size(now)} MB.`,
      level: `"${name}" comes after everything that is less deep. The first match of a search is the one with the shortest path.`,
    };
    say(text[how.value]);
  }

  function draw() {
    view.clear();
    const small = view.width < 480;
    const at = SPOTS.map(([x, y]) => view.project([x, y, 0]));
    const visits = new Map(order.slice(0, play.step).map((i, k) => [i, k + 1]));
    const now = order[play.step - 1];
    FILES.forEach(([, inside], i) => inside >= 0 && stroke(view, [at[inside], at[i]], fade(colors.ink, 0.3), 2));
    FILES.forEach(([name], i) => {
      const [x, y] = at[i];
      const [wide, high] = small ? [21, 11] : [40, 15];
      const seen = visits.has(i);
      view.push(5, (c) => {
        c.beginPath();
        // A folder has a tab at its top.
        if (isFolder(i)) c.roundRect(x - wide, y - high - (small ? 4 : 5), 0.8 * wide, high, 4);
        c.roundRect(x - wide, y - high, 2 * wide, 2 * high, 4);
        c.fillStyle = seen ? colors.s1 : mix(colors.stage, colors.ink, 0.12);
        c.fill();
        c.font = `600 ${small ? 10 : 13}px system-ui, sans-serif`;
        c.textAlign = "center";
        c.fillStyle = seen ? "#ffffff" : colors.ink;
        c.fillText(name, x, y + 4);
        if (how.value === "post" && seen) {
          c.lineWidth = 4;
          c.strokeStyle = colors.stage;
          c.strokeText(`${size(i)} MB`, x, y + high + (small ? 11 : 15));
          c.fillStyle = colors["ink-2"];
          c.fillText(`${size(i)} MB`, x, y + high + (small ? 11 : 15));
        }
        if (!seen) return;
        c.beginPath();
        c.arc(x + wide, y - high, small ? 8 : 11, 0, 7);
        c.fillStyle = i === now ? colors.s2 : colors.ink;
        c.strokeStyle = colors.stage;
        c.lineWidth = 2;
        c.fill();
        c.stroke();
        c.fillStyle = i === now ? "#ffffff" : colors.stage;
        c.fillText(String(visits.get(i)), x + wide, y - high + 4);
      });
    });
    view.flush();
  }

  visit();
  return {
    redraw: draw,
    frame(dt) {
      play.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
