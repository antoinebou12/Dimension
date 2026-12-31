// The same falling pile three times. In each round, one worker for each contact corrects its push.

import { colors, fade, mix } from "../view.js";
import { head, letters, setHeight, sheet, stroke } from "../flat.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, player, readouts } from "../ui.js";

const WAYS = [["full", "All at once, full push", "Full"], ["shares", "All at once, each a share", "Shares"], ["colors", "One color after the other", "Colors"]];
const TONES = ["muted", "s2", "s1"];
const ROUNDS = 16;

export function mount(root, { BallPile }) {
  const view = sheet(root, "Three piles of balls, with an arrow for the speed that each ball still has");
  const steps = player(root, { label: "Round", interval: 0.7, onChange: () => (view.dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { contacts: "Contacts", tones: "Colors", full: "Speed left, full push", shares: "Speed left, shares", colors: "Speed left, colors" });
  const bar = controls(root);
  const rows = bar.slider("Balls at the bottom", { min: 2, max: 8, value: 5 }, () => solve());
  const chart = lineChart(root, { title: "Mean speed that is left, where 1 is a free fall", x: "Round", y: "Speed", log: true, height: 230 });
  let piles = [];

  function solve() {
    piles = WAYS.map(([way]) => {
      const pile = new BallPile(rows.value, way);
      const [places, tones, count] = [pile.places(), pile.colorOf(), pile.colors];
      const rounds = [];
      for (let i = 0; i <= ROUNDS; i++) {
        rounds.push({ speeds: pile.speeds(), contacts: pile.contacts(), error: pile.error });
        pile.round();
      }
      pile.free();
      return { places, tones, count, rounds };
    });
    numbers.set({ contacts: piles[0].tones.length, tones: piles[2].count });
    chart.update({ series: piles.map(({ rounds }, i) => ({ name: WAYS[i][2], color: TONES[i], points: rounds.map(({ error }, k) => [k, error]) })) });
    steps.setMax(ROUNDS);
    view.dirty = true;
  }

  function draw() {
    const { step } = steps;
    const c = view.context;
    const each = view.width / piles.length;
    const n = rows.value;
    const unit = Math.min((each - 22) / (2 * n), 26);
    const ground = (2 + 1.74 * (n - 1)) * unit + 46;
    const tones = [colors.s1, colors.s2, colors.s3, mix(colors.s1, colors.s2, 0.5), colors.muted, mix(colors.s1, colors.s3, 0.5), colors.ink];
    setHeight(view, ground + 1.5 * unit);
    view.clear();
    piles.forEach((pile, k) => {
      const middle = (k + 0.5) * each;
      const { places } = pile;
      const { speeds, contacts } = pile.rounds[step];
      const at = (i) => [middle + unit * places[2 * i], ground - unit * places[2 * i + 1]];
      letters(c, WAYS[k][each < 200 ? 2 : 1], middle, 14);
      const [left, right] = [middle - n * unit, middle + n * unit];
      stroke(c, [[left, ground - 1.6 * unit], [left, ground], [right, ground], [right, ground - 1.6 * unit]], colors.muted, 2);
      for (let i = 0; i < places.length / 2; i++) {
        c.beginPath();
        c.arc(...at(i), unit - 0.6, 0, 2 * Math.PI);
        c.fillStyle = fade(colors.muted, 0.14);
        c.fill();
        c.strokeStyle = fade(colors.muted, 0.7);
        c.lineWidth = 1;
        c.stroke();
      }
      // The harder the push, the thicker the line across the contact.
      pile.tones.forEach((tone, j) => {
        const [ball, x, y, push] = contacts.subarray(4 * j, 4 * j + 4);
        const [px, py] = at(ball);
        const touch = [px - unit * x, py + unit * y];
        const half = 0.36 * unit;
        stroke(c, [[touch[0] - half * y, touch[1] - half * x], [touch[0] + half * y, touch[1] + half * x]], k === 2 ? tones[tone % tones.length] : colors.ink, Math.min(1 + 1.1 * push, 0.4 * unit));
      });
      c.save();
      c.beginPath();
      c.rect(k * each, 24, each, ground + 1.5 * unit - 24);
      c.clip();
      for (let i = 0; i < places.length / 2; i++) {
        const [x, y] = [speeds[2 * i], speeds[2 * i + 1]];
        if (!(Math.hypot(x, y) > 0.03)) continue;
        const [px, py] = at(i);
        const end = [px + 1.3 * unit * x, py - 1.3 * unit * y];
        stroke(c, [[px, py], end], colors.bad, 2);
        head(c, [px, py], end, colors.bad, 7);
      }
      c.restore();
    });
    numbers.set(Object.fromEntries(piles.map(({ rounds }, k) => [WAYS[k][0], `${digits(100 * rounds[step].error, 2)} %`])));
    const apart = piles[0].rounds[ROUNDS].error > 1;
    say(step === 0 ? "All balls have just begun to fall. The red arrows are their speeds. Each line is a contact with a worker of its own, who wants to stop them."
      : step < 4 ? "On the left, up to six workers stop the same ball, and nobody knows about the others. Together they push too hard, and in the next round they take back too much."
        : step < ROUNDS ? `${apart ? "The errors on the left grow and grow." : "In such a small pile, all of them find the pushes."} The shares are safe, but slow. With colors, each color already sees what the ones before it did.`
          : `${apart ? "On the left, the pile flies apart." : "In such a small pile, even full pushes end well."} The shares have stopped a part of the fall. With colors, the pile is nearly at rest.`);
  }

  solve();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
