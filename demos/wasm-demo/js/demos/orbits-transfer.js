// A ship flies from the orbit of the earth to another planet. It has to start on the right day.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";

const SPEED = 4.7405;
const UNIT = 149.6;
const DAYS = 365.25;
const ROUND = 2 * Math.PI;
const FRAMES = 150;
/** Name and distance from the sun. */
const GOALS = { venus: ["Venus", 0.723], mars: ["Mars", 1.524], jupiter: ["Jupiter", 5.203] };
/** The best day of the list, as a share of the time until the next one. */
const BEST = 0.6;

const pairs = (flat) => Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], 0]);
const circle = (r) => Array.from({ length: 181 }, (_, i) => [r * Math.cos((i * ROUND) / 180), r * Math.sin((i * ROUND) / 180), 0]);

export function mount(root, { OrbitLab, orbitTransfer }) {
  const goal = choice(root, "Goal", Object.entries(GOALS).map(([id, [name]]) => [id, name]), "mars", () => pick());
  const canvas = stage(root, "The orbits of the earth and of the goal around the sun, and the way of a ship between them", "tall");
  const steps = player(root, { label: "Percent of the flight", interval: 0.03, onChange: () => (dirty = true) });
  const say = caption(root);
  legend(root, [["bad", "The two pushes"], ["ink", "Way of the ship"]]);
  const numbers = readouts(root, { first: "First push", second: "Second push", time: "Flight", ahead: "The planet is ahead by", miss: "The ship misses it by", wait: "Good days come every" });
  const bar = controls(root);
  const day = bar.slider("Start on day", { min: 0, max: 780, value: 300 }, () => plan());
  bar.button("Best day", () => {
    day.input.value = Math.round(DAYS * BEST * wait);
    day.input.dispatchEvent(new Event("input"));
    steps.go(0);
    steps.play();
  });
  const view = new View(canvas, { flat: true });
  let [first, second, time, lead, wait] = [0, 0, 0, 0, 0];
  let far = 1;
  let ship = null;
  let earth = null;
  let planet = null;
  let way = [];
  let miss = 0;
  let dirty = true;

  /** A planet on a circle, at an angle. */
  const around = (r, angle) => {
    const speed = ROUND / Math.sqrt(r);
    return new OrbitLab(r * Math.cos(angle), r * Math.sin(angle), -speed * Math.sin(angle), speed * Math.cos(angle));
  };

  function pick() {
    [, far] = GOALS[goal.value];
    [first, second, time, lead, wait] = orbitTransfer(1, far);
    day.input.max = Math.round(DAYS * wait);
    day.input.value = Math.round(DAYS * wait * 0.35);
    day.input.dispatchEvent(new Event("input"));
    view.fit = [1.12 * Math.max(1, far), 1.12 * Math.max(1, far)];
    view.resize();
    steps.restart();
    plan();
  }

  function plan() {
    for (const lab of [ship, earth, planet]) lab?.free();
    const start = day.value / DAYS;
    const angle = ROUND * start;
    // An outer planet falls back day by day, and an inner one gets ahead.
    const ahead = lead - Math.sign(far - 1) * ROUND * (start / wait - BEST);
    const speed = ROUND + first;
    earth = around(1, angle);
    planet = around(far, angle + ahead);
    ship = new OrbitLab(Math.cos(angle), Math.sin(angle), -speed * Math.sin(angle), speed * Math.cos(angle));
    way = pairs(ship.way(0, time, FRAMES));
    const [a, b] = [ship.after(time), planet.after(time)];
    miss = Math.hypot(a[0] - b[0], a[1] - b[1]);
    const degrees = Math.round((((ahead + Math.PI) % ROUND) + ROUND) % ROUND * (180 / Math.PI) - 180);
    const push = (v) => `${v < 0 ? "−" : "+"}${digits(SPEED * Math.abs(v))} km/s`;
    numbers.set({
      first: push(first), second: push(second), time: time < 2 ? `${Math.round(DAYS * time)} days` : `${digits(time)} years`,
      ahead: `${String(degrees).replace("-", "−")}°`, miss: `${digits(UNIT * miss)} million km`, wait: `${Math.round(DAYS * wait)} days`,
    });
    steps.setMax(100);
    dirty = true;
  }

  function draw() {
    const share = steps.step / 100;
    const now = share * time;
    const name = GOALS[goal.value][0];
    const at = (lab, t) => [...lab.after(t).subarray(0, 2), 0];
    view.clear();
    view.path(circle(1), fade(colors.s1, 0.45), 1.5, { lift: -3 });
    view.path(circle(far), fade(colors.s3, 0.6), 1.5, { lift: -3 });
    view.path(way, fade(colors.ink, 0.5), 1.5, { dash: [4, 5], lift: -2 });
    view.path(way.slice(0, Math.max(2, Math.round(share * FRAMES) + 1)), colors.ink, 2.5, { lift: 1 });
    view.dot([0, 0, 0], 10, colors.s2, { lift: 1 });
    view.dot(at(planet, 0), 4, fade(colors.s3, 0.6), { ring: false, lift: 0 });
    const [home, there, here] = [at(earth, now), at(planet, now), at(ship, now)];
    view.dot(home, 7, colors.s1, { lift: 3 });
    view.text(home, "Earth", { color: colors.s1 });
    view.dot(there, 7, colors.s3, { lift: 3 });
    view.text(there, name, { color: colors.s3 });
    view.dot(here, 4.5, colors.ink, { lift: 4 });
    // The two pushes, along the way of the ship.
    for (const [t, push] of [[0, first], [time, second]]) {
      const [x, y, vx, vy] = ship.after(t);
      const size = (0.35 * push * Math.max(1, far)) / Math.hypot(vx, vy);
      if (share >= t / time) view.arrow([x, y, 0], [size * vx, size * vy, 0], colors.bad, 3, 5);
    }
    view.flush();
    const close = UNIT * miss < 5;
    say(!steps.step ? `A push of ${digits(SPEED * Math.abs(first))} km/s turns the circle of the earth into an ellipse that just touches the orbit of ${name}.`
      : share < 1 ? "The engine is off. The ship only falls around the sun, like a planet of its own."
        : close ? `${name} is there at the same time. A second push, and the ship flies along with it.`
          : `The ship is in the right orbit, but ${name} is not there. Try another day.`);
  }

  pick();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
