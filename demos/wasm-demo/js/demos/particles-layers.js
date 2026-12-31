// Three cards of smoke and a ball, from the side and from the eye: what order, blending and soft edges do.

import { frameOf } from "../painters.js";
import { Pixels } from "../pixels.js";
import { caption, choice, controls, h, legend } from "../ui.js";
import { View, colors, draggable, fade, rgb } from "../view.js";

const SIZE = [264, 176];
const OPACITY = 0.75;
/** How wide the soft edge is, in meters. */
const SOFT = 0.55;
/** The first and the last place of a card. */
const [NEAR, FAR] = [2.2, 7.4];
const BALL = { at: 5.2, x: 0.35, y: -0.55, radius: 1 };
const BACK = [0.08, 0.09, 0.12];

export function mount(root) {
  const order = choice(root, "Order", [["far", "Far ones first"], ["near", "Near ones first"], ["pool", "As they come"]], "far", () => update());
  const split = h("div", { class: "pair" });
  root.append(split);
  const side = frameOf(split, "From the side", "An eye on the left, three upright cards, and a ball. Drag the cards.", SIZE);
  const front = frameOf(split, "What the eye sees", "The three cards and the ball on top of each other", SIZE);
  side.say("Drag the cards nearer or farther.");
  const steps = h("ol", { class: "layers", "aria-label": "The color in the middle after each card" });
  root.append(steps);
  legend(root, [["s2", "Card A"], ["s3", "Card B"], ["s1", "Card C"]]);
  const say = caption(root);
  const bar = controls(root);
  const add = bar.toggle("Glow: add the light", false, () => update());
  const soft = bar.toggle("Soft edges", true, () => update());
  const picture = new Pixels(...SIZE);
  const view = new View(side.canvas, { flat: true, target: [4.1, 0, 0], fit: [4.3, 2.3] });
  const cards = [{ name: "A", color: "s2", at: 3.1, x: -0.35, y: 0.3, radius: 1.05 }, { name: "B", color: "s3", at: 6.4, x: 0.15, y: 0.75, radius: 1.75 }, { name: "C", color: "s1", at: 4.9, x: 0.5, y: -0.25, radius: 1.25 }];
  let dirty = true;

  const sorted = () => {
    if (order.value === "pool") return cards;
    return [...cards].sort((a, b) => (order.value === "far" ? b.at - a.at : a.at - b.at));
  };

  /** The distance of the ball along the ray through a place of the picture, or infinity. */
  function ballAt(u, v) {
    const { at, x, y, radius } = BALL;
    const a = 1 + u * u + v * v;
    const b = at + u * x + v * y;
    const c = at * at + x * x + y * y - radius * radius;
    const root = b * b - a * c;
    return root < 0 ? Infinity : (b - Math.sqrt(root)) / a;
  }

  /** Puts the cards on a color, one after the other. `visit` gets each step. */
  function blend(u, v, list, visit) {
    const behind = ballAt(u, v);
    let color = BACK;
    if (behind < Infinity) {
      const light = 0.25 + 0.55 * Math.max(0, (v * behind - BALL.y) / BALL.radius);
      color = [light, light, light * 1.03];
    }
    for (const card of list) {
      const far = Math.hypot(u * card.at - card.x, v * card.at - card.y) / card.radius;
      const gap = behind - card.at;
      let solid = OPACITY * Math.max(0, 1 - far * far) ** 0.7;
      if (gap < 0) solid = 0;
      else if (soft.checked) solid *= Math.min(1, gap / SOFT);
      const own = rgb(colors[card.color]).map((c) => (c / 255) ** 2);
      color = color.map((c, k) => (add.checked ? c + solid * own[k] : (1 - solid) * c + solid * own[k]));
      visit?.(card, solid, color);
    }
    return color;
  }

  const shown = (color) => color.map((c) => 255 * Math.sqrt(Math.min(1, c)));

  function update() {
    dirty = true;
    const [w, height] = SIZE;
    const list = sorted();
    picture.paint((i) => shown(blend((((i % w) + 0.5) / w - 0.5) * 0.93, (0.5 - (Math.floor(i / w) + 0.5) / height) * 0.62, list)));
    const items = [];
    const swatch = (color) => h("i", { style: `background: rgb(${shown(color).map(Math.round).join(" ")})` });
    items.push(h("li", {}, swatch(ballAt(0, 0) < Infinity ? blend(0, 0, []) : BACK), "Ball"));
    blend(0, 0, list, (card, solid, color) => items.push(h("li", {}, swatch(color), `+ ${card.name}, ${Math.round(100 * solid)}%`)));
    steps.replaceChildren(...items);
    if (add.checked) say("A sum is the same in any order. So fire and sparks need no sorting, but they can never look dark.");
    else if (order.value === "far") say("Each card covers a part of what is already there. From far to near, that is what the eye expects.");
    else if (order.value === "near") say("Now the far cards cover the near ones, and the depth looks wrong. The three colors in the middle mix with other weights.");
    else say("The order of the pool is random. When particles move past each other, nothing changes, although it should. When the pool uses a place again, the color jumps.");
  }

  draggable(view, () => cards.map((card) => ({
    at: [card.at, card.y, 0],
    reach: 30,
    move: ([x]) => {
      card.at = Math.max(NEAR, Math.min(FAR, x));
      update();
    },
  })));

  function drawSide() {
    view.clear();
    const high = 0.31;
    view.polygon([[0, 0, 0], [8.6, 8.6 * high, 0], [8.6, -8.6 * high, 0]], { fill: fade(colors.muted, 0.1), stroke: fade(colors.muted, 0.4), width: 1 });
    view.line([0, 0, 0], [8.6, 0, 0], colors.muted, 1, { dash: [4, 5] });
    view.ball([BALL.at, BALL.y, 0], BALL.radius, colors.shape);
    view.dot([0, 0, 0], 7, colors.ink);
    view.text([0, 0, 0], "Eye", { dx: 4, dy: -14 });
    for (const { at, y, radius, color, name } of cards) {
      if (soft.checked) view.polygon([[at, y - radius, 0], [at, y + radius, 0], [at + SOFT, y + radius, 0], [at + SOFT, y - radius, 0]], { fill: fade(colors[color], 0.14), stroke: "transparent" });
      view.line([at, y - radius, 0], [at, y + radius, 0], colors[color], 4, { lift: 3 });
      view.dot([at, y, 0], 8, colors[color], { lift: 4 });
      view.text([at, y + radius, 0], name, { dx: 0, dy: -7, align: "center", lift: 5 });
    }
    view.flush();
  }

  update();
  return {
    redraw: () => update(),
    frame() {
      if (!dirty && !view.dirty && !front.view.dirty) return;
      dirty = view.dirty = front.view.dirty = false;
      drawSide();
      front.view.clear();
      const { x, y, scale } = picture.fit(front.view, { smooth: true });
      const c = front.view.context;
      const [mx, my] = [x + (SIZE[0] * scale) / 2, y + (SIZE[1] * scale) / 2];
      c.strokeStyle = "#ffffff";
      c.lineWidth = 1.5;
      c.beginPath();
      c.arc(mx, my, 6, 0, 7);
      c.stroke();
    },
  };
}
