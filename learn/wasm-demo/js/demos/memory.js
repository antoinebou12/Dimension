// Press two buttons at random, and the computer guesses the next press from the last ones.

import { View, colors, fade } from "../view.js";
import { Plot, label } from "../plot.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const NAMES = ["Left", "Right"];
const LONGEST = 5;
const SHOWN = 40;
const percent = (x) => (Number.isFinite(x) ? `${Math.round(100 * x)}%` : "–");

export function mount(root, { GuessGame }) {
  const who = choice(root, "Who presses", [["you", "You"], ["coin", "A fair coin"], ["nervous", "Someone nervous"]], "nervous", () => restart());
  const presses = h("div", { class: "controls" },
    h("button", { type: "button", onclick: () => own(0) }, "◀ Left"),
    h("button", { type: "button", onclick: () => own(1) }, "Right ▶"));
  root.append(presses);
  const view = new View(stage(root, "The last presses, colored by whether the guess was right, and below them the share of right guesses"), { flat: true });
  const say = caption(root);
  const table = h("table", { class: "shares" });
  root.append(table);
  const row = controls(root);
  row.button("Start again", () => restart());
  const out = readouts(root, { count: "Presses", right: "Guessed right", memory: "The next guess looks back", p: "Chance that a coin looks like this" });

  let game = null;
  let last = [];
  let shares = [];
  let [count, right, choiceBefore, wait] = [0, 0, 0, 0];

  function restart() {
    game?.free();
    game = new GuessGame(LONGEST);
    [last, shares] = [[], []];
    [count, right, choiceBefore, wait] = [0, 0, 0, 0];
    show();
  }

  function press(button) {
    const hit = game.press(button);
    count++;
    right += Number(hit);
    choiceBefore = button;
    last.push([button, hit]);
    if (last.length > SHOWN) last.shift();
    shares.push([count, right / count]);
  }

  function own(button) {
    if (who.value !== "you") {
      who.value = "you";
      restart();
    }
    press(button);
    show();
  }

  function show() {
    view.dirty = true;
    const p = game.pValue();
    const back = game.memory();
    out.set({
      count,
      right: count ? percent(right / count) : "–",
      memory: count ? `${back} ${back === 1 ? "press" : "presses"}` : "–",
      p: count < 20 ? "needs 20 presses" : p < 0.0001 ? "less than 0.01%" : `${(100 * p).toFixed(p < 0.01 ? 2 : 1)}%`,
    });
    const reach = 1.96 * 0.5 / Math.sqrt(Math.max(1, count));
    if (who.value === "you" && count < 20) say("Press the buttons, or the arrow keys, as randomly as you can. The computer has already made its guess before you press.");
    else if (count < 30) say("The computer counts what comes after each press, and guesses the most frequent one.");
    else if (right / count > 0.5 + reach) say(`${percent(right / count)} is more than luck can explain. ${who.value === "you" ? "Most people change sides too often, because long runs do not feel random." : "This person changes sides in 7 of 10 cases, and the table shows it."}`);
    else if (who.value === "coin") say("A coin has no memory. Whatever the computer tries, half of its guesses are right, and the line stays in the gray band.");
    else say("So far, this could be luck: the line is still in the gray band.");

    const counts = game.counts();
    const ends = game.shares();
    table.replaceChildren(
      h("thead", {}, h("tr", {}, h("th", {}, "After"), ...NAMES.map((name) => h("th", { scope: "col" }, `came ${name.toLowerCase()}`)), h("th", {}, "Share of right"), h("th", {}, "True chance, with 95% confidence"))),
      h("tbody", {}, ...NAMES.map((name, i) => h("tr", {},
        h("th", { scope: "row" }, name),
        h("td", { "data-value": `left-${i}` }, String(counts[2 * i])),
        h("td", { "data-value": `right-${i}` }, String(counts[2 * i + 1])),
        h("td", {}, percent(ends[3 * i + 1])),
        h("td", {}, Number.isFinite(ends[3 * i]) ? `${percent(ends[3 * i])} to ${percent(ends[3 * i + 2])}` : "–")))));
  }

  function draw() {
    view.clear();
    const { context: c, width } = view;
    const size = Math.min(26, (width - 40) / SHOWN);
    label(c, 14, 20, "Last presses", { color: colors.muted, light: true });
    last.forEach(([button, hit], i) => {
      const [x, y] = [20 + i * size, button ? 58 : 36];
      c.fillStyle = hit ? colors.s1 : fade(colors.s2, 0.85);
      c.beginPath();
      c.arc(x + size / 2, y, Math.max(3, 0.36 * size), 0, 7);
      c.fill();
    });
    c.fillStyle = colors.s1;
    label(c, width - 14, 20, "guessed right", { align: "right", color: colors.s1 });
    label(c, width - 116, 20, "wrong", { align: "right", color: colors.s2 });

    const most = Math.max(60, count);
    const plot = new Plot(view, { x: [1, most], y: [0, 1], box: [46, 100, -14, -38] });
    plot.axes({ x: "Presses", y: "Share of right guesses", ys: [0, 0.25, 0.5, 0.75, 1], formatY: percent });
    plot.clip(() => {
      const luck = Array.from({ length: 100 }, (_, i) => 1 + ((most - 1) * i) / 99).map((n) => [n, Math.max(0, 0.5 - 0.98 / Math.sqrt(n)), Math.min(1, 0.5 + 0.98 / Math.sqrt(n))]);
      plot.band(luck, fade(colors.muted, 0.2));
      plot.line([[1, 0.5], [most, 0.5]], colors.muted, 1, [5, 5]);
      const every = Math.ceil(shares.length / 600);
      plot.line(shares.filter((_, i) => i % every === 0 || i === shares.length - 1), colors.s1, 2.5);
    });
    plot.label(plot.right - 6, plot.py(0.5) - 8, "luck", { align: "right", color: colors.muted, light: true });
    view.flush();
  }

  root.addEventListener("keydown", (e) => {
    const button = { ArrowLeft: 0, ArrowRight: 1 }[e.key];
    if (button === undefined || e.target.tagName === "INPUT") return;
    e.preventDefault();
    own(button);
  });

  restart();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (who.value !== "you" && count < 1000) {
        wait += dt;
        let fresh = false;
        while (wait > 0.03) {
          wait -= 0.03;
          const change = who.value === "coin" ? 0.5 : 0.7;
          press(Math.random() < change ? 1 - choiceBefore : choiceBefore);
          fresh = true;
        }
        if (fresh) show();
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
