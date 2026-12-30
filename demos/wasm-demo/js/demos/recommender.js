// A table of ratings with guesses for its empty cells, and the cells that each guess comes from.

import { barChart } from "../chart.js";
import { FOOD, PEOPLE, STARS, TAGS } from "../food.js";
import { fixed, formula, fraction, live, onDrag, readable } from "../language.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";
import { View, colors, sequential } from "../view.js";

export function mount(root, { Recommender }) {
  const tool = new Recommender(FOOD.length, STARS.flat(), Float64Array.from(TAGS.flat()));
  const stars = STARS.map((row) => [...row]);
  const method = choice(root, "Method", [["people", "Similar people"], ["things", "Similar ratings"], ["tags", "Same tags"]], "people", () => update());
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const canvas = stage(left, "A table with a row for each food and a column for each person. Filled cells are ratings, and the numbers in empty cells are guesses", "tall");
  const view = new View(canvas, { flat: true });
  legend(left, [["s1", "Rating"], ["s2", "Guess for an empty cell"], ["s3", "Used for the chosen guess"]]);
  const guesses = barChart(right, { title: "What to offer this person", format: (v) => v.toFixed(1), onSelect: (i) => pick(person, offers[i][0]) });
  const alike = barChart(right, { title: "How alike", format: (v) => fixed(v) });
  const say = caption(root);
  const bar = controls(root);
  const names = (list) => list.map((name, i) => [String(i), name]);
  const who = bar.select("Person", names(PEOPLE), "0", (v) => pick(Number(v), thing));
  const what = bar.select("Food", names(FOOD), "3", (v) => pick(person, Number(v)));
  const given = bar.slider("Stars in this cell", { min: 0, max: 5, value: 0, format: (v) => v || "empty" }, (v) => {
    stars[person][thing] = v;
    tool.set(person, thing, v);
    update();
  });
  const count = bar.slider("Most neighbors", { min: 1, max: 7, value: 3 }, () => update());
  const numbers = readouts(root, { guess: "Guess", real: "Real rating", average: "Average of this person", best: "Best offer" });
  const [s, d] = ["<var>s</var>", "<var>d</var>"];
  const show = formula(root, `guess = <var>m</var> + ${fraction(`${s}<sub>1</sub> · ${d}<sub>1</sub> + ${s}<sub>2</sub> · ${d}<sub>2</sub> + …`, `${s}<sub>1</sub> + ${s}<sub>2</sub> + …`)}`, [
    ["<var>m</var>", "average of the stars of this person"],
    [s, "how alike the neighbor is"],
    [d, "stars in the cell of the neighbor, minus the average of the person who gave them"],
  ]);

  let [person, thing] = [0, 3];
  let offers = [];
  let guess = { stars: 0, average: 0, neighbors: [] };
  let dirty = true;

  const byPeople = () => method.value === "people";

  function read(p, t) {
    const [value, average, ...rest] = tool.guess(p, t, method.value, count.value);
    const neighbors = Array.from({ length: rest.length / 3 }, (_, i) => ({ index: rest[3 * i], similarity: rest[3 * i + 1], above: rest[3 * i + 2] }));
    return { stars: value, average, neighbors };
  }

  function pick(p, t) {
    [person, thing] = [p, t];
    update();
  }

  function update() {
    [who.value, what.value, given.value] = [String(person), String(thing), stars[person][thing]];
    guess = read(person, thing);
    const flat = tool.recommend(person, method.value, count.value);
    offers = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1]]);
    guesses.update(offers.map(([t, value]) => ({ name: FOOD[t], value, color: "s2", active: t === thing })), { max: 5 });
    const [list, own] = byPeople() ? [PEOPLE, person] : [FOOD, thing];
    const used = new Set(guess.neighbors.map((n) => n.index));
    const similar = [...tool.alike(own, method.value)].map((value, i) => ({ name: list[i], value, i })).filter((row) => row.i !== own);
    similar.sort((a, b) => b.value - a.value);
    alike.update(similar.slice(0, 7).map(({ name, value, i }) => ({ name, value, color: used.has(i) ? "s3" : "shape" })), { max: 1 });
    const real = stars[person][thing];
    numbers.set({
      guess: guess.stars.toFixed(1), real: real || "empty", average: guess.average.toFixed(1), best: offers.length ? FOOD[offers[0][0]] : "everything is rated",
    });
    const terms = guess.neighbors.map((n) => `${fixed(n.similarity)} · ${n.above < 0 ? `(${fixed(n.above)})` : fixed(n.above)}`);
    const sum = guess.neighbors.map((n) => fixed(n.similarity));
    show(terms.length
      ? `guess = ${fixed(guess.average)} + ${fraction(terms.join(" + "), sum.join(" + "))} = ${live(fixed(guess.stars), "s2")}`
      : `No neighbor is alike, so the guess is the average ${live(fixed(guess.average), "s2")}.`);
    say(sentence(real));
    dirty = true;
  }

  function sentence(real) {
    const [name, food] = [PEOPLE[person], FOOD[thing]];
    const hidden = real ? ` The real rating is ${real}, and the guess did not see it.` : "";
    if (!guess.neighbors.length) return `Nobody can help with a guess about ${food} for ${name}.${method.value === "tags" ? "" : " The tags would still help."}${hidden}`;
    const list = guess.neighbors.map((n) => (byPeople() ? PEOPLE : FOOD)[n.index]);
    const all = list.length > 1 ? `${list.slice(0, -1).join(", ")} and ${list.at(-1)}` : list[0];
    const why = {
      people: `${all} rated ${food}, and their taste is like the one of ${name}.`,
      things: `${name} rated ${all}. The others rate this like ${food}.`,
      tags: `${name} rated ${all}, which has tags like ${food}.`,
    }[method.value];
    return `${why} The guess is ${guess.stars.toFixed(1)} stars.${hidden}`;
  }

  function places() {
    const label = view.width < 480 ? 88 : 118;
    return { x0: label, top: 30, wide: (view.width - label - 8) / PEOPLE.length, high: (view.height - 38) / FOOD.length, small: view.width < 480 };
  }

  function draw() {
    const { context: c } = view;
    const { x0, top, wide, high, small } = places();
    view.clear();
    const text = (content, x, y, { color = colors.ink, align = "center", size = small ? 11 : 13 } = {}) => {
      c.font = `600 ${size}px system-ui, sans-serif`;
      c.textAlign = align;
      c.textBaseline = "middle";
      c.fillStyle = color;
      c.fillText(content, x, y);
      c.textBaseline = "alphabetic";
    };
    const frame = (x, y, color, width, dash = []) => {
      c.beginPath();
      c.roundRect(x, y, wide - 4, high - 4, 4);
      c.strokeStyle = color;
      c.lineWidth = width;
      c.setLineDash(dash);
      c.stroke();
      c.setLineDash([]);
    };
    PEOPLE.forEach((name, p) => text(name, x0 + (p + 0.5) * wide, 17, { color: p === person ? colors.ink : colors.muted }));
    FOOD.forEach((name, t) => text(name, x0 - 7, top + (t + 0.5) * high, { align: "right", color: t === thing ? colors.ink : colors.muted }));
    const used = new Map(guess.neighbors.map((n) => [n.index, n.similarity]));
    for (let p = 0; p < PEOPLE.length; p++) {
      for (let t = 0; t < FOOD.length; t++) {
        const [x, y] = [x0 + p * wide + 2, top + t * high + 2];
        const middle = [x + wide / 2 - 2, y + high / 2 - 1.5];
        const value = stars[p][t];
        if (value) {
          const fill = sequential(value / 5);
          c.beginPath();
          c.roundRect(x, y, wide - 4, high - 4, 4);
          c.fillStyle = fill;
          c.fill();
          text(value, ...middle, { color: readable(fill), size: 13 });
        } else {
          frame(x, y, p === person ? colors.s2 : colors.line, 1, [3, 3]);
          if (p === person) text(read(p, t).stars.toFixed(1), ...middle, { color: colors.s2, size: 12 });
        }
        const similarity = byPeople() ? t === thing && used.get(p) : p === person && used.get(t);
        if (p === person && t === thing) frame(x, y, colors.s2, 3);
        else if (similarity) frame(x, y, colors.s3, 2 + 2 * similarity);
      }
    }
  }

  onDrag(canvas, (x, y, first) => {
    if (!first) return true;
    const { x0, top, wide, high } = places();
    const [p, t] = [Math.floor((x - x0) / wide), Math.floor((y - top) / high)];
    if (p < 0 || p >= PEOPLE.length || t < 0 || t >= FOOD.length) return false;
    pick(p, t);
    return true;
  });

  update();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
