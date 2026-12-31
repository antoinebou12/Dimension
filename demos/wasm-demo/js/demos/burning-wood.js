// Wood on a grate that you can light, cover and put out.

import { View, colors } from "../view.js";
import { Stopwatch, caption, choice, controls, h, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";
import { icon } from "../icons.js";

const [COLUMNS, ROWS, CELL] = [208, 112, 0.006];
const [WIDE, HIGH] = [COLUMNS * CELL, ROWS * CELL];
const GRATE = 0.06;
const FRAME = 1 / 60;
/** So long the burner stands below the wood by itself, in seconds. */
const BURNER = 5;
/** Kelvins at 0 °C. */
const ZERO = 273.15;

/** Round logs in columns with gaps between them, so that air gets through. */
function pile(rows, columns, radius, gap) {
  return Array.from({ length: rows * columns }, (_, i) => {
    const x = WIDE / 2 + ((i % columns) - (columns - 1) / 2) * (2 * radius + gap);
    const y = GRATE + radius * (2 * Math.floor(i / columns) + 1);
    return [x, y, x, y, 2 * radius];
  });
}
const SCENES = {
  pile: { name: "Pile", logs: pile(3, 5, 0.032, 0.022) },
  one: { name: "One log", logs: pile(1, 1, 0.05, 0) },
  boards: { name: "Boards", logs: [-2, -1, 0, 1, 2].map((k) => [WIDE / 2 + 0.05 * (k + 0.5), GRATE + 0.01, WIDE / 2 + 0.05 * (k + 0.5), GRATE + 0.3, 0.02]) },
};
const TOOLS = { torch: "Burner", water: "Water" };

export function mount(root, { FireLab }) {
  const pick = choice(root, "Wood", Object.entries(SCENES).map(([id, { name }]) => [id, name]), "pile", () => restart());
  const ground = h("div", { class: "ground" });
  root.append(ground);
  const canvas = stage(ground, "Logs on an iron grate at night. Hold the pointer on them to heat them with a burner, or to pour water.", "paint");
  canvas.style.aspectRatio = `${COLUMNS} / ${ROWS}`;
  canvas.style.height = "auto";
  const face = (id) => h("span", { title: TOOLS[id], role: "img", "aria-label": TOOLS[id] }, icon(id));
  const tool = choice(ground, "What the pointer does", Object.keys(TOOLS).map((id) => [id, face(id)]), "torch");
  const say = caption(root);
  const bar = controls(root);
  const water = bar.slider("Water in the wood", { min: 0, max: 100, step: 5, value: 10, format: (v) => `${v} %` }, () => restart());
  const pace = bar.slider("The wood lives faster", { min: 10, max: 150, step: 10, value: 60, format: (v) => `${v}×` }, () => setOptions());
  const wind = bar.slider("Wind", { min: 0, max: 1, step: 0.1, value: 0, format: (v) => `${v.toFixed(1)} m/s` }, () => setOptions());
  const glass = bar.toggle("Glass box", false, () => lab.cover(glass.checked));
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { left: "Wood that is left", power: "Heat of the flames", hottest: "Hottest wood", minutes: "Time for the wood", time: "Computing time for a picture" });

  const view = new View(canvas, { flat: true, target: [WIDE / 2, HIGH / 2, 0], fit: [WIDE / 2, HIGH / 2] });
  const pixels = new Pixels(2 * COLUMNS, 2 * ROWS);
  const watch = new Stopwatch();
  let lab, start, clock, minutes, pointer, wet, most;

  function setOptions() {
    lab.setOptions(pace.value, wind.value);
  }

  function restart() {
    lab?.free();
    lab = new FireLab(COLUMNS, ROWS, CELL, GRATE);
    for (const log of SCENES[pick.value].logs) lab.add(...log, water.value / 100);
    glass.checked = false;
    setOptions();
    [start] = lab.numbers();
    [clock, minutes, pointer, wet, most] = [0, 0, null, false, 0];
  }

  const place = (e) => (pointer = view.unproject(e).slice(0, 2));
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    place(e);
  });
  canvas.addEventListener("pointermove", (e) => pointer && place(e));
  for (const name of ["pointerup", "pointercancel"]) canvas.addEventListener(name, () => (pointer = null));

  function step() {
    if (clock < BURNER) lab.torch(WIDE / 2, GRATE / 2 + CELL, 0.03);
    if (pointer && tool.value === "torch") lab.torch(...pointer, 0.03);
    if (pointer && tool.value === "water") {
      lab.pour(...pointer, 0.06, 6);
      wet = true;
    }
    lab.step(FRAME);
    clock += FRAME;
    minutes += (FRAME * pace.value) / 60;
  }

  function explain(power, hottest) {
    const burns = power > 1200;
    if (clock < BURNER) return "The burner heats the wood. At 100 °C its water boils away. At about 300 °C the wood falls apart into gas and char, and the gas begins to burn.";
    if (glass.checked) return power > 6000 ? "No fresh air comes in. Used air and smoke collect at the top, and the fire takes the oxygen that is left." : "There is too little oxygen for a hot flame, so the fire is almost out. Take the glass away, and the gas that has collected burns again.";
    if (burns && pick.value === "one") return "Now the log is alone. It sends more heat into the night than its flames give back, so they get smaller.";
    if (burns) return "Nobody holds the burner any more. The logs heat each other, new gas comes out, and its flames heat the next log. The black char at the surface glows.";
    if (wet) return "The water takes the heat away and turns to steam. Now the wood is too cold to give off gas.";
    if (water.value > 40) return "The water in the wood eats up the heat of the burner. Its steam thins the gas, and the flames die. That is why firewood has to dry for a year or two.";
    if (pick.value === "one") return "One log alone goes out. It sends more heat into the night than its small flames give back. It needs a second log that looks at it.";
    return hottest > 700 ? "The flames are gone, and the char still glows. It burns without a flame, because it gives off no gas." : "The fire is out. There is not enough heat between the logs that are left.";
  }

  function draw() {
    const [left, power, hottest] = lab.numbers();
    most = Math.max(most, power);
    view.clear();
    const picture = lab.picture(pixels.width, pixels.height);
    view.push(-1, (c) => pixels.rgba(picture).draw(c, 0, 0, view.width, view.height, { smooth: true }));
    const floor = CELL;
    const iron = "#4a4d55";
    const [a, b] = [WIDE / 2 - 0.2, WIDE / 2 + 0.2];
    view.line([a, GRATE + floor - 0.003, 0], [b, GRATE + floor - 0.003, 0], iron, 4, { lift: 1 });
    for (const x of [a + 0.02, b - 0.02]) view.line([x, floor, 0], [x, GRATE + floor, 0], iron, 4, { lift: 1 });
    if (glass.checked) {
      const [x0, x1, top] = lab.glass();
      view.polygon([[x0, floor, 0], [x0, top, 0], [x1, top, 0], [x1, floor, 0]], { stroke: "#a9c7e8", width: 3, lift: 2 });
    }
    if (pointer) view.dot([...pointer, 0], 5, tool.value === "torch" ? colors.s2 : colors.s1, { lift: 3 });
    view.flush();
    numbers.set({
      left: `${Math.round((100 * left) / start)} %`,
      power: `${(power / 1000).toFixed(1)} kW`,
      hottest: `${Math.round(hottest - ZERO)} °C`,
      minutes: `${minutes.toFixed(0)} min`,
      time: `${watch.value.toFixed(1)} ms`,
    });
    say(explain(power, hottest));
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      watch.run(() => {
        for (let k = dt > 1.5 * FRAME ? 2 : 1; k > 0; k--) step();
        draw();
      });
    },
  };
}
