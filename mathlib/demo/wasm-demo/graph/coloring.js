// Coloring of maps: country by country in a given order, or DSatur, which chooses the order itself.

import { colors, mix, rgb } from "../../demos/js/view.js";
import { caption, choice, controls, h, player, readouts } from "../../demos/js/ui.js";
import { Atlas } from "./atlas.js";
import { WORLDS, borders } from "./worlds.js";
import { LETTERS } from "./net.js";

const NAMES = `${LETTERS}QRSTUVWXYZ`;
const TONES = ["s1", "s2", "s3", "word-4", "word-5", "word-6", "ink-2", "muted"];
export const toneOf = (color) => `var(--${TONES[color % TONES.length]})`;
/** The same colors for a canvas. */
export function tonesNow() {
  const css = getComputedStyle(document.documentElement);
  return TONES.map((tone) => css.getPropertyValue(`--${tone}`).trim());
}
/** Color of text on a fill. */
export const inkOn = (hex) => {
  const [r, g, b] = rgb(hex);
  return 0.3 * r + 0.59 * g + 0.11 * b > 165 ? "#16181d" : "#ffffff";
};
const list = (words) => (words.length > 1 ? `${words.slice(0, -1).join(", ")} and ${words.at(-1)}` : String(words[0]));

export function mount(root, lib) {
  const how = choice(root, "Algorithm", [["order", "In order"], ["dsatur", "DSatur"]], "order", () => {
    play.restart();
    color();
  });
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const atlas = new Atlas(left, "Countries that get colors, flat or on a solid body. Click on a gray country to color it next.", "atlas-stage");
  const { view } = atlas;
  const say = caption(left);
  const play = player(left, { label: "Country", interval: 1, onChange: () => explain() });
  const palette = h("tbody");
  side.append(h("h3", {}, "Colors"), h("table", { class: "rows palette" }, palette));
  const out = readouts(side, { order: "In order", dsatur: "DSatur" });
  const row = controls(root);
  const which = row.select("Map", Object.entries(WORLDS).map(([id, { name }]) => [id, name]), "diamond", () => load());
  row.button("Shuffle the order", () => {
    order = shuffled(order.length);
    names = order.map((_, place) => place);
    order.forEach((id, place) => (names[id] = place));
    play.restart();
    color();
  });
  const graph = row.toggle("Show the graph", false, () => (view.dirty = true));

  let pairs = [];
  let order = [];
  /** The number of the letter of each country. */
  let names = [];
  let steps = [];

  const shuffled = (n) => {
    const all = Array.from({ length: n }, (_, i) => i);
    for (let i = n - 1; i > 0; i--) {
      const k = Math.floor(Math.random() * (i + 1));
      [all[i], all[k]] = [all[k], all[i]];
    }
    return all;
  };
  const name = (id) => NAMES[names[id]];

  function load() {
    const world = WORLDS[which.value];
    const map = world.make();
    atlas.load(map, world.look);
    pairs = borders(map.countries);
    order = [...(world.order ?? map.countries.map((_, i) => (i * 5 + 3) % map.countries.length))];
    names = [];
    order.forEach((id, place) => (names[id] = place));
    play.restart();
    color();
  }

  function run(dsatur) {
    const steps = new lib.WasmColoringSteps(new Uint32Array(pairs.flat()), new Uint32Array(order), dsatur);
    const [nodes, given] = [steps.nodes(), steps.colors()];
    const all = Array.from(nodes, (node, i) => ({ node, color: given[i], forbidden: Array.from(steps.forbidden(i)), seen: Array.from(steps.saturation(i)) }));
    steps.free();
    return all;
  }

  const used = (all) => 1 + Math.max(...all.map((step) => step.color));

  function color() {
    const both = { order: run(false), dsatur: run(true) };
    steps = both[how.value];
    out.set({ order: `${used(both.order)} colors`, dsatur: `${used(both.dsatur)} colors` });
    palette.replaceChildren(...Array.from({ length: Math.max(used(both.order), used(both.dsatur)) }, (_, i) => h("tr", {},
      h("td", {}, h("i", { class: "swatch", style: `background: ${toneOf(i)}` }, String(i + 1))), h("td"), h("td"))));
    play.setMax(steps.length);
    explain();
  }

  /** The color of each country after a step. */
  const given = () => new Map(steps.slice(0, play.step).map((step) => [step.node, step.color]));

  function explain() {
    if (!steps.length) return;
    view.dirty = true;
    const now = steps[play.step - 1];
    if (now) atlas.face(now.node);
    const have = given();
    [...palette.children].forEach((line, i) => {
      const users = [...have].filter(([, tone]) => tone === i).map(([id]) => name(id)).sort();
      const no = now?.forbidden.includes(i);
      line.className = no ? "no" : now?.color === i ? "yes" : "";
      line.children[1].textContent = users.join(" ");
      line.children[2].textContent = no ? `next to ${name(now.node)}` : now?.color === i ? "the first free one" : "";
    });
    if (!now) return say(how.value === "order" ? "No country has a color yet. They get one in the order of the alphabet." : "No country has a color yet. DSatur starts with the one that has the most neighbors.");
    const [me, blocked] = [name(now.node), now.forbidden.map((c) => c + 1)];
    const touches = blocked.length ? `touches color${blocked.length > 1 ? "s" : ""} ${list(blocked)}, so it gets color ${now.color + 1}` : `touches no color yet, so it gets color ${now.color + 1}`;
    const end = play.step === steps.length ? ` All done with ${used(steps)} colors.` : "";
    if (how.value === "order") return say(`${me} is next in the order. It ${touches}.${end}`);
    const most = now.seen[now.node];
    say(`${most ? `${me} sees ${most} color${most > 1 ? "s" : ""}, and no waiting country sees more. It` : me} ${touches}.${end}`);
  }

  function draw() {
    const tones = tonesNow();
    const have = given();
    const bare = mix(colors.stage, colors.ink, 0.12);
    const near = new Map(atlas.countries.map(({ id }) => [id, new Set()]));
    for (const [a, b] of pairs) {
      if (have.has(a)) near.get(b).add(have.get(a));
      if (have.has(b)) near.get(a).add(have.get(b));
    }
    atlas.draw({
      colorOf: (id) => (have.has(id) ? tones[have.get(id) % tones.length] : bare),
      marked: steps[play.step - 1]?.node ?? null,
      graph: graph.checked,
      labelOf(c, id, x, y, room) {
        const size = Math.max(11, Math.min(24, 0.62 * room));
        c.font = `700 ${size}px system-ui, sans-serif`;
        c.textAlign = "center";
        const fill = have.has(id) ? tones[have.get(id) % tones.length] : bare;
        if (graph.checked) {
          c.beginPath();
          c.arc(x, y, 0.78 * size, 0, 7);
          c.fillStyle = fill;
          c.fill();
          c.strokeStyle = colors.ink;
          c.lineWidth = 2;
          c.stroke();
        }
        c.fillStyle = inkOn(fill);
        c.fillText(name(id), x, y + 0.36 * size);
        if (have.has(id) || graph.checked) return;
        // The colors that this country can not have any more.
        const dots = [...near.get(id)].sort();
        const r = Math.max(2.5, 0.17 * size);
        dots.forEach((tone, i) => {
          c.beginPath();
          c.arc(x + (i - (dots.length - 1) / 2) * 2.6 * r, y + 0.82 * size, r, 0, 7);
          c.fillStyle = tones[tone % tones.length];
          c.fill();
        });
      },
    });
  }

  let from = null;
  const spot = (e) => {
    const box = view.canvas.getBoundingClientRect();
    return [e.clientX - box.left, e.clientY - box.top];
  };
  view.canvas.addEventListener("pointerdown", (e) => (from = spot(e)));
  view.canvas.addEventListener("pointerup", (e) => {
    const at = spot(e);
    if (!from || Math.hypot(at[0] - from[0], at[1] - from[1]) > 5) return;
    const id = atlas.under(...at);
    const done = steps.slice(0, play.step).map((step) => step.node);
    if (id === null || done.includes(id)) return;
    // The reader chooses the order now, and the ones that have a color keep it.
    how.value = "order";
    order = [...done, id, ...order.filter((other) => other !== id && !done.includes(other))];
    color();
    play.go(done.length + 1);
  });

  load();
  return {
    redraw: draw,
    frame(dt) {
      play.tick(dt);
      atlas.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
