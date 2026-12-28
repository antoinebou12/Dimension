// A shader to edit. It runs in Rust, so that every line can show what it computed.

import { View, colors } from "../view.js";
import { Pixels } from "../pixels.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { pointer } from "../flat.js";
import { editor, meaning, nameOf, shade } from "../shader-lab.js";
import { GraphicsCard } from "../graphics-card.js";

const [WIDTH, HEIGHT] = [240, 150];
/** A slow shader is drawn less often, so that the page stays quick. */
const SHARE_OF_TIME = 0.4;

const EXAMPLES = [
  ["sun", "Sun"], ["place", "Place as color"], ["curve", "A curve"], ["shapes", "Distances"], ["flower", "Flower"],
  ["turn", "Turning"], ["tiles", "Tiles"], ["chance", "Chance"], ["cells", "Cells"], ["clouds", "Clouds"],
  ["fbm-warp", "Domain warp"], ["ridged-noise", "Ridged noise"], ["caustics", "Caustics"], ["voronoi-edges", "Voronoi edges"],
];

export function mount(root, { PixelShader, shaderExample }) {
  const pick = choice(root, "Example", EXAMPLES, "sun", (name) => open(name));
  const lab = h("div", { class: "shader-lab" });
  const [left, right] = [h("div"), h("div")];
  lab.append(left, right);
  root.append(lab);
  const code = editor(root, { label: "Text of the shader", onEdit: () => compile(), onPick: (n) => look(n === line ? 0 : n) });
  const canvas = stage(left, "The picture that the shader paints, with a marked pixel", "photo paint");
  const say = caption(right);
  const numbers = readouts(right, { pixel: "Marked pixel", work: "Operations for each pixel", all: "Operations for the picture", ms: "Time in Rust" });
  const bar = controls(right);
  const run = bar.button("Stop the time", () => {
    running = !running;
    run.textContent = running ? "Stop the time" : "Let the time run";
  });
  bar.button("Back to the final color", () => look(0));
  const onCard = bar.toggle("Paint on the graphics card", false, () => (dirty = true));

  const view = new View(canvas, { flat: true });
  const pixels = new Pixels(WIDTH, HEIGHT);
  let shader = null;
  let card = null;
  let cardText = "";
  let line = 0;
  let time = 0;
  let running = true;
  let wait = 0;
  let cost = 0;
  let mouse = [WIDTH / 2, HEIGHT / 2];
  let marked = [150, 96];
  let dirty = true;

  function open(name) {
    code.text = shaderExample(name);
    time = 0;
    line = 0;
    code.pick(0);
    compile();
  }

  function compile() {
    try {
      const next = new PixelShader(code.text, WIDTH, HEIGHT);
      shader?.free();
      shader = next;
      code.fail(0);
      root.removeAttribute("data-problem");
      cost = 0;
      dirty = true;
    } catch (error) {
      report(error);
    }
  }

  /** The last picture stays while the text has a mistake. */
  function report(error) {
    const message = String(error);
    code.fail(Number(/^Line (\d+)/.exec(message)?.[1] ?? 0));
    root.dataset.problem = "yes";
    say(message);
    dirty = false;
  }

  function look(n) {
    line = n;
    code.pick(n);
    dirty = true;
  }

  function spot(event) {
    const [x, y] = pointer(view, event);
    return [
      Math.min(WIDTH - 1, Math.max(0, Math.floor((x / view.width) * WIDTH))),
      Math.min(HEIGHT - 1, Math.max(0, Math.floor((1 - y / view.height) * HEIGHT))),
    ];
  }
  canvas.addEventListener("pointermove", (event) => {
    const [x, y] = spot(event);
    mouse = [x + 0.5, y + 0.5];
    if (event.buttons) marked = [x, y];
    if (event.buttons || /u_mouse/.test(code.text)) dirty = true;
  });
  canvas.addEventListener("pointerdown", (event) => {
    marked = spot(event);
    dirty = true;
  });

  function paint() {
    const start = performance.now();
    shader.set(time, ...mouse);
    let picture;
    if (line) {
      const values = shader.layer(line);
      const { kind } = shader;
      picture = shade(kind, values, WIDTH);
      const steps = shader.trace(...marked);
      const name = nameOf(steps, line);
      if (kind === "void") say(`Line ${line} has no value of its own. Click the number of another line.`);
      else say(`Line ${line}${name && name !== "if" && name !== "return" ? `, ${name}` : ""}: ${meaning(kind)}`);
      code.show(steps);
      steps.free();
    } else {
      picture = shader.paint();
      const steps = shader.trace(...marked);
      code.show(steps);
      steps.free();
      say("The numbers beside the text belong to the marked pixel. Click a line number to see the picture of that line, or click another pixel.");
    }
    cost = (performance.now() - start) / 1000;
    pixels.rgba(picture);
    numbers.set({
      pixel: `${marked[0]}, ${marked[1]}`,
      work: shader.work,
      all: `${digits((shader.work * WIDTH * HEIGHT) / 1e6, 2)} million`,
      ms: `${digits(1000 * cost, 2)} ms`,
    });
  }

  /** The picture of the graphics card has as many pixels as the screen shows. */
  function byCard() {
    card ??= new GraphicsCard();
    if (cardText !== code.text) {
      card.load(code.text);
      cardText = code.text;
    }
    const [w, hh] = [canvas.width, canvas.height];
    return card.draw(w, hh, time, [(mouse[0] / WIDTH) * w, (mouse[1] / HEIGHT) * hh]);
  }

  function draw() {
    view.clear();
    const c = view.context;
    pixels.draw(c, 0, 0, view.width, view.height);
    if (onCard.checked && !line) {
      try {
        c.drawImage(byCard(), 0, 0, view.width, view.height);
      } catch (error) {
        onCard.checked = false;
        say(`The graphics card does not help here: ${error.message}`);
      }
    }
    const [w, hh] = [view.width / WIDTH, view.height / HEIGHT];
    const [x, y] = [(marked[0] + 0.5) * w, view.height - (marked[1] + 0.5) * hh];
    for (const [color, width] of [["#fff", 4], [colors.s2, 2]]) {
      c.strokeStyle = color;
      c.lineWidth = width;
      c.strokeRect(x - 6, y - 6, 12, 12);
    }
  }

  open("sun");
  return {
    frame(dt) {
      if (root.dataset.problem) return;
      const moves = running && /u_time/.test(code.text);
      if (moves) time += dt;
      wait += dt;
      if (!dirty && !view.dirty && !(moves && wait * SHARE_OF_TIME >= cost)) return;
      wait = 0;
      dirty = view.dirty = false;
      try {
        paint();
      } catch (error) {
        return report(error);
      }
      draw();
    },
    redraw: () => (dirty = true),
  };
}
