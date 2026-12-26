// A small web that you can change, with its ranks round by round and a random surfer.

import { View, colors, draggable, fade } from "../view.js";
import { label } from "../plot.js";
import { barChart } from "../chart.js";
import { caption, controls, digits, h, legend, player, readouts, stage } from "../ui.js";

const NAMES = ["Home", "News", "Shop", "Blog", "Help", "Maps", "Fan page"];
const PLACES = [[0, 0.1], [-1.9, 0.95], [1.9, 0.95], [-2.0, -0.85], [0.2, -1.25], [2.1, -0.75], [0.1, 1.35]];
// Maps is a dead end, and nobody links to the fan page.
const LINKS = [[0, 1], [0, 2], [0, 4], [1, 0], [2, 0], [3, 0], [3, 1], [4, 0], [2, 5], [4, 5], [6, 0], [6, 3], [1, 3]];
const ROUNDS = 40;
const MOST = 20_000;

export function mount(root, { PagerankWeb }) {
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const canvas = stage(left, "Pages as circles with arrows for their links. A larger circle has a higher rank", "tall");
  legend(left, [["s1", "Rank after this round"], ["s2", "The surfer, and the share of its visits"]]);
  const ranksChart = barChart(right, { title: "Rank", format: (v) => `${(100 * v).toFixed(1)}%`, onSelect: (i) => ((from.value = i), (dirty = true)) });
  const visitsChart = barChart(right, { title: "Visits of the surfer", format: (v) => `${(100 * v).toFixed(1)}%` });
  const steps = player(root, { label: "Round", interval: 0.45, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { change: "Change in this round", sum: "Sum of all ranks", visits: "Pages visited" });
  const bar = controls(root);
  const damping = bar.slider("Follows a link", { min: 0, max: 1, step: 0.01, value: 0.85, format: (v) => `${Math.round(100 * v)}%` }, () => build());
  const options = NAMES.map((name, i) => [i, name]);
  const from = bar.select("Link from", options, 5, () => (dirty = true));
  const to = bar.select("to", options, 0, () => (dirty = true));
  const swap = bar.button("Add this link", () => toggle(Number(from.value), Number(to.value)));
  bar.button("Start again", () => {
    [links, places] = [LINKS.map((l) => [...l]), PLACES.map((p) => [...p])];
    build();
  });

  const view = new View(canvas, { flat: true, fit: [2.75, 1.95] });
  let links = LINKS.map((l) => [...l]);
  let places = PLACES.map((p) => [...p]);
  let web = null;
  let rounds = [];
  let visits = NAMES.map(() => 0);
  let surfer = { from: 0, to: 0, t: 1, jump: false };
  let [total, counted] = [0, 0];
  let dirty = true;

  function toggle(a, b) {
    if (a === b) return;
    const known = links.findIndex(([x, y]) => x === a && y === b);
    if (known >= 0) links.splice(known, 1);
    else links.push([a, b]);
    build();
  }

  /** Computes all rounds once, so that the player can go back and forth. */
  function build() {
    web?.free();
    web = new PagerankWeb(NAMES.length, Uint32Array.from(links.flat()));
    rounds = [{ ranks: web.ranks(), change: 0 }];
    while (rounds.length <= ROUNDS) {
      const change = web.round(damping.value);
      rounds.push({ ranks: web.ranks(), change });
      if (change < 5e-7) break;
    }
    steps.setMax(rounds.length - 1, rounds.length - 1);
    visits = NAMES.map(() => 0);
    total = 0;
    surfer = { from: 0, to: 0, t: 1, jump: false };
    dirty = true;
  }

  draggable(view, () => places.map((p, i) => ({
    at: [...p, 0],
    reach: 34,
    move: ([x, y]) => {
      places[i] = [Math.max(-2.5, Math.min(2.5, x)), Math.max(-1.7, Math.min(1.7, y))];
      dirty = true;
    },
  })));
  // A click on one page and then on another one sets or removes a link.
  let down = null;
  const hit = (e) => {
    const box = canvas.getBoundingClientRect();
    const far = places.map((p) => {
      const [x, y] = view.project([...p, 0]);
      return Math.hypot(e.clientX - box.left - x, e.clientY - box.top - y);
    });
    const best = far.indexOf(Math.min(...far));
    return far[best] < 34 ? best : -1;
  };
  canvas.addEventListener("pointerdown", (e) => (down = { page: hit(e), x: e.clientX, y: e.clientY }));
  canvas.addEventListener("pointerup", (e) => {
    if (!down || down.page < 0 || Math.hypot(e.clientX - down.x, e.clientY - down.y) > 5) return;
    if (picked >= 0 && picked !== down.page) {
      toggle(picked, down.page);
      picked = -1;
    } else {
      picked = picked === down.page ? -1 : down.page;
      if (picked >= 0) from.value = picked;
    }
    dirty = true;
  });
  let picked = -1;

  const size = (rank) => Math.min(1, view.scale / 75) * (13 + 62 * Math.sqrt(rank));

  function surf(times) {
    let page = surfer.to;
    for (let i = 0; i < times; i++) {
      const next = web.surf(page, damping.value);
      surfer = { from: page, to: next, t: 0, jump: !links.some(([a, b]) => a === page && b === next) };
      visits[next] += 1;
      total += 1;
      page = next;
    }
  }

  function draw() {
    const c = view.context;
    view.clear();
    const { ranks, change } = rounds[steps.step];
    const at = places.map((p) => view.project([...p, 0]));
    for (const [a, b] of links) {
      const both = links.some(([x, y]) => x === b && y === a);
      const [dx, dy] = [at[b][0] - at[a][0], at[b][1] - at[a][1]];
      const length = Math.hypot(dx, dy) || 1;
      const [ux, uy] = [dx / length, dy / length];
      const side = both ? 5 : 0;
      const start = [at[a][0] + ux * size(ranks[a]) - uy * side, at[a][1] + uy * size(ranks[a]) + ux * side];
      const end = [at[b][0] - ux * (size(ranks[b]) + 3) - uy * side, at[b][1] - uy * (size(ranks[b]) + 3) + ux * side];
      const strong = a === picked || (a === Number(from.value) && b === Number(to.value));
      const share = ranks[a] / links.filter(([x]) => x === a).length;
      c.beginPath();
      c.moveTo(...start);
      c.lineTo(...end);
      c.strokeStyle = strong ? colors.ink : fade(colors.ink, 0.4);
      c.lineWidth = 1 + 22 * share;
      c.stroke();
      const head = 6 + 14 * share;
      c.beginPath();
      c.moveTo(end[0] + ux * 3, end[1] + uy * 3);
      c.lineTo(end[0] - ux * head - uy * head * 0.7, end[1] - uy * head + ux * head * 0.7);
      c.lineTo(end[0] - ux * head + uy * head * 0.7, end[1] - uy * head - ux * head * 0.7);
      c.fillStyle = strong ? colors.ink : colors.muted;
      c.fill();
    }
    at.forEach(([x, y], i) => {
      c.beginPath();
      c.arc(x, y, size(ranks[i]), 0, 7);
      c.fillStyle = colors.stage;
      c.fill();
      c.fillStyle = fade(colors.s1, 0.3 + Math.min(0.6, 1.6 * ranks[i]));
      c.fill();
      c.strokeStyle = i === picked ? colors.ink : colors.s1;
      c.lineWidth = i === picked ? 4 : 2;
      c.stroke();
      label(c, x, y + 4, `${(100 * ranks[i]).toFixed(0)}%`, { align: "center" });
      label(c, x, y + size(ranks[i]) + 16, NAMES[i], { align: "center", color: colors["ink-2"] });
    });
    const [p, q] = [at[surfer.from], at[surfer.to]];
    const t = Math.min(1, surfer.t);
    const [x, y] = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t - (surfer.jump ? 90 * t * (1 - t) : 0)];
    c.beginPath();
    c.arc(x, y - 0.5 * size(ranks[surfer.to]) * (t === 1 ? 1 : 0), 6, 0, 7);
    c.fillStyle = colors.s2;
    c.strokeStyle = colors.stage;
    c.lineWidth = 3;
    c.stroke();
    c.fill();

    // The rows are buttons, so replace them only if something changed.
    if (dirty) ranksChart.update(NAMES.map((name, i) => ({ name, value: ranks[i], color: "s1", active: i === Number(from.value) })));
    if (dirty || counted !== total) visitsChart.update(NAMES.map((name, i) => ({ name, value: total ? visits[i] / total : 0, color: "s2" })));
    counted = total;
    const known = links.some(([a, b]) => a === Number(from.value) && b === Number(to.value));
    swap.textContent = known ? "Remove this link" : "Add this link";
    swap.disabled = from.value === to.value;
    numbers.set({
      change: steps.step ? digits(change, 2) : "–",
      sum: ranks.reduce((a, b) => a + b, 0).toFixed(6),
      visits: total.toLocaleString("en-US"),
    });
    if (picked >= 0) say(`${NAMES[picked]} is selected. Click another page to add or remove the link to it.`);
    else if (steps.step === 0) say("At the start, all pages have the same rank.");
    else say(`Round ${steps.step}: each page gives its rank to the pages that it links to, in equal parts. Everyone gets a little for the jumps.`);
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      surfer.t += 3 * dt;
      // Between two moves that you see, the surfer makes more and more others, so that its shares
      // settle in a few seconds.
      if (surfer.t > 1.3 && total < MOST) surf(1 + Math.floor(total / 3));
      if (dirty || view.dirty || surfer.t < 1.3) draw();
      dirty = view.dirty = false;
    },
  };
}
