// A wooded mountain that burns. You can light it, cut trees down and pour water from the air.

import { Stopwatch, caption, choice, controls, h, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";
import { icon, iconButton } from "../icons.js";

const [TREES, HEIGHT, CELL] = [200, 300, 5];
const [WIDTH, ROWS] = [288, 168];
/** So many seconds of the fire pass in one second, and so many for the smoke. */
const [FASTER, SMOKE] = [60, 7];
const STEP = 2;
const TOOLS = { turn: "Turn the view", torch: "Set fire", water: "Pour water", axe: "Cut trees down" };
const HINTS = {
  turn: "Drag to turn the view.",
  torch: "Click into the wood to light it.",
  water: "Drag over the flames, as a plane that drops water.",
  axe: "Drag to cut a lane into the wood. Do it before the fire comes.",
};
const MIDDLE = (TREES * CELL) / 2;

export function mount(root, { WildfireLab }) {
  const mode = choice(root, "View", [["map", "2D map"], ["mountain", "3D mountain"]], "map", changeView);
  const ground = h("div", { class: "ground" });
  root.append(ground);
  const canvas = stage(ground, "A mountain with a forest at dusk. A fire runs up its slope, with smoke above it.", "grab");

  canvas.style.height = "auto";
  const face = (id) => h("span", { title: TOOLS[id], role: "img", "aria-label": TOOLS[id] }, icon(id));
  const tool = choice(ground, "What the pointer does", Object.keys(TOOLS).map((id) => [id, face(id)]), "torch", changeTool);
  const turnButton = ground.querySelector(".example-selector button");

  function changeTool() {
    canvas.classList.toggle("grab", tool.value === "turn");
    canvas.classList.toggle("paint", tool.value !== "turn");
  }

  function changeView() {
    const flat = mode.value === "map";
    turnButton.hidden = flat;
    tool.value = flat ? "torch" : "turn";
    changeTool();
    canvas.style.aspectRatio = flat ? "1" : WIDTH + " / " + ROWS;
    canvas.style.maxWidth = flat ? "min(100%, 540px)" : "";
    canvas.style.marginInline = "auto";
    canvas.setAttribute("aria-label", flat ? "Forest fire map. Choose a tool and drag across the trees." : "Forest fire on a mountain. Drag to orbit.");
    last = before = null;
    dirty = true;
    draw();
  }
  const say = caption(root);
  const bar = controls(root);
  const speed = bar.slider("Wind", { min: 0, max: 15, step: 1, value: 4, format: (v) => `${v} m/s` }, () => setWeather());
  const angle = bar.slider("Wind blows toward", { min: 0, max: 345, step: 15, value: 45, format: (v) => `${v}°` }, () => setWeather());
  const water = bar.slider("Water in the trees", { min: 10, max: 160, step: 10, value: 40, format: (v) => `${v} %` }, () => restart());
  const sparks = bar.toggle("Flying sparks", true, () => setWeather());
  iconButton(bar, "dice", "Another mountain", () => {
    seed++;
    restart();
  });
  iconButton(bar, "again", "Start again", () => restart());
  const numbers = readouts(root, { burnt: "Burned", fires: "Trees on fire", power: "Heat of the flames", minutes: "Time", time: "Computing time for a picture" });
  const context = canvas.getContext("2d");
  const map = new Pixels(TREES, TREES);
  const pixels = new Pixels(WIDTH, ROWS);
  const watch = new Stopwatch();
  let [seed, turn, tilt, away] = [3, 0.7, 0.52, 880];
  let lab, clock, wait, last, before, dirty;

  function setWeather() {
    const way = (angle.value * Math.PI) / 180;
    lab.setWeather(speed.value * Math.sin(way), speed.value * Math.cos(way), sparks.checked ? 1 : 0);
  }

  function restart() {
    lab?.free();
    lab = new WildfireLab(TREES, HEIGHT, water.value / 100, seed, WIDTH, ROWS);
    lab.setCamera(turn, tilt, away);
    setWeather();
    // The first tree in front of the mountain, on the side that looks at the camera.
    for (let far = 300; far > 60 && !lab.numbers()[0]; far -= 30) {
      lab.light(MIDDLE - far * Math.sin(turn + 0.35), MIDDLE - far * Math.cos(turn + 0.35), 16);
    }
    [clock, wait, last, before] = [0, 0, null, null];
    dirty = true;
  }

  const pixel = (e) => {
    const box = canvas.getBoundingClientRect();
    return [((e.clientX - box.left) / box.width) * WIDTH, ((e.clientY - box.top) / box.height) * ROWS];
  };
  function use(e) {
    const [u, v] = pixel(e);
    const place = mode.value === "map" ? [u / WIDTH * TREES * CELL, v / ROWS * TREES * CELL] : lab.pick(u, v);
    if (!place.length) return;
    if (tool.value === "torch") lab.light(...place, 11);
    // A fast pointer leaves gaps, so the way from the last place is filled.
    const from = last ?? place;
    const steps = Math.ceil(Math.hypot(place[0] - from[0], place[1] - from[1]) / 8) || 1;
    for (let k = 1; k <= steps; k++) {
      const [x, z] = [0, 1].map((i) => from[i] + ((place[i] - from[i]) * k) / steps);
      if (tool.value === "axe") lab.clear(x, z, 13);
      if (tool.value === "water") lab.pour(x, z, 24, 1.5);
    }
    last = place;
    dirty = true;
  }
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    before = [e.clientX, e.clientY];
    if (tool.value !== "turn") use(e);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!before) return;
    if (tool.value !== "turn") return use(e);
    turn += (e.clientX - before[0]) * 0.006;
    tilt = Math.max(0.2, Math.min(0.85, tilt + (e.clientY - before[1]) * 0.004));
    before = [e.clientX, e.clientY];
    lab.setCamera(turn, tilt, away);
  });
  for (const name of ["pointerup", "pointercancel"]) canvas.addEventListener(name, () => ([before, last] = [null, null]));
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const move = { ArrowLeft: [-0.1, 0], ArrowRight: [0.1, 0], ArrowUp: [0, 0.06], ArrowDown: [0, -0.06] }[e.key];
    if (!move || mode.value === "map") return;
    e.preventDefault();
    [turn, tilt] = [turn + move[0], Math.max(0.2, Math.min(0.85, tilt + move[1]))];
    lab.setCamera(turn, tilt, away);
  });

  function explain(fires, burnt) {
    if (tool.value !== "turn") return HINTS[tool.value];
    if (!fires) return burnt > 1 ? "The fire is out. It found only bare ground, wet trees or a slope down. Take the flame and light another place." : "The trees are too wet. Boiling their water away takes more heat than their neighbors give.";
    if (clock < 400) return "The fire runs uphill first. Its flames lean toward the slope and touch the next trees, so these dry and catch fire sooner.";
    return "The edge burns for about a minute, and then moves on. Behind it, only black trunks are left. Now and then, a spark flies with the wind and starts a new fire.";
  }

  function draw() {
    const [fires, burnt, power, wood] = lab.numbers();
    const [width, height] = [canvas.clientWidth, canvas.clientHeight];
    const ratio = Math.min(devicePixelRatio || 1, 2);
    if (canvas.width !== Math.round(width * ratio) || canvas.height !== Math.round(height * ratio)) {
      canvas.width = Math.round(width * ratio);
      canvas.height = Math.round(height * ratio);
    }
    const flat = mode.value === "map";
    const picture = flat ? map.rgba(lab.map()) : pixels.rgba(lab.picture(clock / FASTER));
    picture.draw(context, 0, 0, canvas.width, canvas.height, { smooth: !flat });
    numbers.set({
      burnt: `${burnt.toFixed(1)} of ${wood.toFixed(0)} ha`, fires: String(fires), power: `${(power / 1e6).toFixed(0)} MW`,
      minutes: `${Math.round(clock / 60)} min`, time: `${watch.value.toFixed(1)} ms`,
    });
    say(explain(fires, burnt));
    dirty = false;
  }

  restart();
  changeView();
  return {
    redraw: draw,
    frame(dt) {
      watch.run(() => {
        const time = Math.min(dt, 0.05);
        wait += time * FASTER;
        let stepped = false;
        for (; wait >= STEP; wait -= STEP) {
          lab.step(STEP);
          stepped = true;
        }
        clock += time * FASTER;
        lab.drift(time * SMOKE);
        // On the map, the fire only changes when a step ran or a tool touched it.
        if (mode.value === "map" && !stepped && !dirty) return;
        draw();
      });
    },
  };
}
