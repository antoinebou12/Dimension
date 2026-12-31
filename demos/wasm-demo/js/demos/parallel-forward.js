// The hard way: from six lengths back to the pose of the plate, and to all the other poses.

import { HOME, SIZES, STROKE, VIEW, drawPlatform, endsOf } from "../six-legs.js";
import { groups } from "../fields.js";
import { poseList } from "../robot.js";
import { caption, controls, digits, h, player, stage } from "../ui.js";
import { View, colors } from "../view.js";

const TRIES = 1200;
/** Milliseconds of work per frame. */
const BUDGET = 6;

export function mount(root, { SixLegs }) {
  const robot = new SixLegs(...SIZES);
  const ends = endsOf(robot);
  const bar = controls(root);
  bar.row.classList.add("joint-sliders");
  const first = [...robot.lengths([0.14, -0.1, 0.98, 0.18, -0.15, 0.25])];
  const sliders = first.map((length, i) => bar.slider(`Leg ${i + 1}`, { min: STROKE[0], max: STROKE[1], step: 0.001, value: length, format: (v) => `${v.toFixed(3)} m` }, () => solve(false)));
  const side = root.appendChild(h("div", { class: "main-side" }));
  const left = side.appendChild(h("div"));
  const right = side.appendChild(h("div"));
  const view = new View(stage(left, "The plate moves from a first guess to a pose that fits the lengths", "tall"), VIEW);
  const steps = player(left, { label: "Round", interval: 0.9, onChange: () => (dirty = true) });
  const say = caption(left);
  const start = controls(right);
  const guess = start.select("First guess", [["home", "In the middle"], ["turned", "Turned by 100°"], ["below", "Below the ground"]], "home", () => solve(true));
  const table = h("tbody");
  right.append(h("table", { class: "compare" }, h("thead", {}, h("tr", {}, h("th", {}, "Round"), h("th", { scope: "col" }, "Largest error of a leg"))), table));

  const search = root.appendChild(h("div"));
  const row = controls(search);
  const button = row.button("Find all poses for these lengths", () => {
    robot.startSearch(lengths());
    [tries, gallery.length] = [0, 0];
    grid.replaceChildren();
    searching = true;
  });
  const status = caption(search);
  const grid = search.appendChild(h("div", { class: "pose-grid" }));

  const gallery = [];
  let tries = 0;
  let searching = false;
  let rounds = [];
  let picked = null;
  let dirty = true;

  const lengths = () => sliders.map((slider) => slider.value);
  const GUESSES = { home: HOME, turned: [0, 0, 0.95, 0, 0, 1.75], below: [0, 0, -0.95, 0, 0, 0] };

  /** Newton's method from the first guess. With `play`, its rounds are shown one by one. */
  function solve(play) {
    rounds = groups(robot.walk(GUESSES[guess.value], lengths()), 13);
    picked = null;
    table.replaceChildren(...rounds.map((round, i) => h("tr", {}, h("th", { scope: "row" }, i ? String(i) : "Guess"), h("td", {}, round[12] < 1e-12 ? "0" : `${digits(round[12], 2)} m`))));
    if (searching || gallery.length) {
      searching = false;
      gallery.length = 0;
      grid.replaceChildren();
      status("The lengths are new. Search again.");
    }
    if (play) {
      steps.restart();
      steps.setMax(rounds.length - 1);
    } else {
      steps.setMax(rounds.length - 1);
      steps.go(rounds.length - 1);
    }
    dirty = true;
  }

  function add(pose) {
    const canvas = h("canvas", { class: "stage mini", role: "img", "aria-label": `Pose ${gallery.length + 1}` });
    const button = h("button", { type: "button", onclick: () => {
      picked = pose;
      grid.querySelectorAll("button").forEach((other) => other.setAttribute("aria-pressed", other === button));
      dirty = true;
    }, "aria-pressed": "false" }, canvas, h("span", {}, pose[2] > 0 ? "above the ground" : "below the ground"));
    grid.append(button);
    const small = new View(canvas, { ...VIEW, target: [0, 0.45 * Math.sign(pose[2] || 1), 0], fit: [0.95, 0.85], orbit: false });
    gallery.push({ small, pose });
  }

  function look() {
    const end = performance.now() + BUDGET;
    while (performance.now() < end && tries < TRIES) tries = robot.searchMore(4);
    const found = poseList(robot.found());
    for (const pose of found.slice(gallery.length)) add(pose);
    searching = tries < TRIES;
    status(searching
      ? `${tries} random first guesses, ${found.length} different poses.`
      : `${found.length} different poses fit the same six lengths. Each one below the ground is the mirror image of one above it. To get from one to another, the legs would have to change their lengths on the way. Pick one to see it large.`);
  }

  function draw() {
    const { step } = steps;
    const now = picked ?? rounds[step].slice(0, 12);
    view.target = [0, now[2] < 0 ? -0.35 : 0.5, 0];
    view.clear();
    view.floor(1.5, 0.25, -0.03);
    const wanted = lengths();
    const fits = picked || rounds[step][12] < 1e-3;
    if (!picked && step > 0) drawPlatform(view, ends, rounds[step - 1].slice(0, 12), { alpha: 0.18, frame: false });
    drawPlatform(view, ends, now, { colorOf: () => (fits ? colors.s1 : colors.s2) });
    view.flush();
    [...table.children].forEach((line, i) => (i === step && !picked ? line.setAttribute("aria-current", "true") : line.removeAttribute("aria-current")));
    const error = rounds[step][12];
    const last = step === rounds.length - 1;
    if (picked) say("This pose has the same six lengths as all the others.");
    else if (step === 0) say(`The lengths are given, and the pose is not. The program starts with a guess. Here a leg is wrong by up to ${digits(100 * error, 2)} cm.`);
    else if (last && error < 1e-9) say("All legs fit. In each round, the number of correct digits about doubles.");
    else if (last) say("It got stuck: no small step makes the legs fit better from here. Either no pose has these lengths, or this guess leads nowhere. Try others.");
    else say(`Round ${step}: pretend that the lengths change along straight lines, solve six equations for the move of the plate, and go there. ${fits ? "The error is too small to see now." : "The orange legs are not right yet."}`);
  }

  solve(true);
  status("");
  button.title = "Newton's method from many random guesses";
  return {
    redraw() {
      dirty = true;
      for (const { small } of gallery) small.dirty = true;
    },
    frame(dt) {
      steps.tick(dt);
      if (searching) look();
      for (const { small, pose } of gallery) {
        if (!small.dirty) continue;
        small.clear();
        drawPlatform(small, ends, pose, { simple: true });
        small.flush();
        small.dirty = false;
      }
      if (!dirty && !view.dirty) return;
      draw();
      dirty = view.dirty = false;
    },
  };
}
