// What the 2D and the 3D demo of the bouncy floor share: the balls, their controls and the plot of heights.

import { View, colors, fade, mix } from "./view.js";
import { Plot, label } from "./plot.js";
import { iconButton } from "./icons.js";
import { caption, controls, digits, h, readouts, stage } from "./ui.js";
import { groups } from "./fields.js";
import { sides } from "./sides.js";

const FLOORS = [["hill", "Bouncy middle"], ["zones", "Four zones"], ["checker", "Checker"], ["slope", "Slope"]];
/** Seconds that a picture stays when all balls rest. */
const PAUSE = 1.5;
const TRAIL = 45;
/** Seconds that a ring on the floor shows a hit. */
const RIPPLE = 0.7;

/** Color of a coefficient of restitution: orange is dull, and blue is bouncy. */
export const bounciness = (e) => (e < 0.5 ? mix(colors.s2, colors.shape, 2 * e) : mix(colors.shape, colors.s1, 2 * e - 1));

/** The picture on the left with the colors of the floor below it, and a place for the rest on the right. */
export function layout(root) {
  const [left, right] = sides(root);
  const scale = () => left.append(h("div", { class: "heat-scale" }, "dull, e = 0",
    h("i", { style: "background: linear-gradient(to right, var(--s2), var(--shape), var(--s1))" }), "bouncy, e = 1"));
  return { left, right, scale };
}

const meters = (x) => `${x.toFixed(2)} m`;

export class Bounces {
  /** `drop(room, height, sideways)` puts the first balls into a room. */
  constructor(root, { BounceRoom, bounceStopsAfter }, { size, cells, floor, height, chosen, drop }) {
    Object.assign(this, { height, drop, chosen, stopsAfter: bounceStopsAfter, waited: 0 });
    this.room = new BounceRoom(...size, ...cells, floor);
    const bar = controls(root);
    this.floor = bar.select("Floor", FLOORS, floor, () => {
      this.room.lay(this.floor.value);
      this.start();
    });
    this.fall = bar.slider("Height of the fall", { min: 0.4, max: height, step: 0.1, value: height, format: (v) => `${v.toFixed(1)} m` }, () => this.start());
    this.sideways = bar.slider("Speed to the side", { min: 0, max: 1.5, step: 0.1, value: 0, format: (v) => `${v.toFixed(1)} m/s` }, () => this.start());
    this.brush = bar.slider("Paint with e", { min: 0, max: 1, step: 0.05, value: 0.95, format: (v) => v.toFixed(2) });
    const buttons = controls(root);
    iconButton(buttons, "again", "Drop again", () => this.start());
    iconButton(buttons, "fill", "Paint the whole floor", () => {
      this.room.fill(this.brush.value);
      this.start();
    });
    this.buttons = buttons;
    this.numbers = readouts(root, { hits: "Hits", restitution: "Last e", reach: "Comes up to", share: "Energy left", all: "Of all balls" });
    const chart = stage(root, "Height of the chosen ball over time, the height that it can still reach, and the energy of all balls", "low");
    this.plot = new View(chart, { flat: true });
    this.say = caption(root);
  }

  start() {
    this.room.clear();
    this.drop(this.room, this.fall.value, this.sideways.value);
    this.full = this.room.energy;
    this.heights = [];
    this.energies = [];
    this.trails = [];
    this.waited = 0;
    this.read();
    this.chosen = Math.min(this.chosen, this.balls.length - 1);
  }

  /** Lets one more ball fall and chooses it. */
  add(x, z, height) {
    this.room.add(x, z, height, this.sideways.value, 0);
    this.full += 9.81 * height + 0.5 * this.sideways.value ** 2;
    this.read();
    this.choose(this.balls.length - 1);
  }

  choose(i) {
    if (i !== this.chosen) this.heights = [];
    this.chosen = i;
  }

  read() {
    this.balls = groups(this.room.balls(), 5).map(([x, y, z, reach, rests], i) => {
      const hits = groups(this.room.hits(i), 5);
      return { at: [x, y, z], reach, rests: rests > 0, hits, tops: groups(this.room.tops(i), 3), e: hits.at(-1)?.[3] ?? this.room.at(x, z) };
    });
    this.balls.forEach(({ at, rests }, i) => {
      const trail = (this.trails[i] ??= []);
      trail.push(at);
      if (trail.length > TRAIL || rests) trail.shift();
    });
  }

  /** The last hits of all balls: place, coefficient, and age from 0 to 1. */
  ripples() {
    return this.balls.flatMap(({ hits }) => {
      const [time, x, z, e, height] = hits.at(-1) ?? [-1];
      const age = (this.room.time - time) / RIPPLE;
      return time >= 0 && age < 1 && height > 0.01 ? [{ x, z, e, age }] : [];
    });
  }

  frame(dt) {
    const { room } = this;
    room.step(Math.min(dt, 1 / 30));
    this.read();
    this.energies.push([room.time, (this.fall.value * room.energy) / this.full]);
    const ball = this.balls[this.chosen];
    if (ball) this.heights.push([room.time, ball.at[1] - room.radius]);
    if (this.balls.every((b) => b.rests)) this.waited += dt;
    if (this.waited > PAUSE) this.start();
    this.tell();
    this.draw();
  }

  tell() {
    const ball = this.balls[this.chosen];
    if (!ball) return;
    const { hits, tops } = ball;
    const first = tops[0][1] - this.room.radius;
    const last = hits.at(-1);
    this.numbers.set({
      hits: hits.length,
      restitution: last ? last[3].toFixed(2) : "–",
      reach: meters(ball.reach),
      share: `${digits((100 * ball.reach) / first, 2)} %`,
      all: `${digits((100 * this.room.energy) / this.full, 2)} %`,
    });
    if (!last) {
      this.say(`The black ring marks the chosen ball. It falls from ${meters(first)} on a place with e = ${ball.e.toFixed(2)}, so it should come back up to ${ball.e.toFixed(2)}² × ${meters(first)} = ${meters(ball.e ** 2 * first)}.`);
    } else if (ball.rests) {
      this.say(`After ${hits.length} hits and ${last[0].toFixed(1)} s, all energy of the chosen ball is gone. Click on another ball to follow it.`);
    } else {
      const before = hits.length > 1 ? hits.at(-2)[4] : first;
      const even = hits.every((hit) => hit[3] === last[3]);
      const rest = even && last[3] < 0.995 ? ` If the floor stays the same, it stops ${this.stopsAfter(first, last[3]).toFixed(1)} s after the start.` : "";
      this.say(`Hit ${hits.length}: ${last[3].toFixed(2)}² × ${meters(before)} = ${meters(last[4])}.${rest}`);
    }
  }

  draw() {
    const { plot, balls, heights, chosen, room } = this;
    plot.clear();
    const end = Math.max(3, room.time);
    const high = Math.max(this.fall.value, ...balls.map((b) => b.tops[0][1] - room.radius));
    const axes = new Plot(plot, { x: [0, end], y: [0, 1.06 * high], box: [38, 28, -12, -38] });
    axes.axes({ x: "Time in seconds", y: "Height in meters" });
    const ball = balls[chosen];
    if (!ball) return;
    const stairs = [[0, ball.tops[0][1] - room.radius]];
    for (const [time, , , , height] of ball.hits) stairs.push([time, stairs.at(-1)[1]], [time, height]);
    stairs.push([room.time, stairs.at(-1)[1]]);
    axes.clip(() => {
      // The hits lie between two pictures, so they come from the list of all hits.
      const since = heights[0]?.[0] ?? 0;
      const way = [...heights, ...ball.hits.filter((hit) => hit[0] >= since).map((hit) => [hit[0], 0])].sort((a, b) => a[0] - b[0]);
      axes.line(way, colors.muted, 1.5);
      axes.line(this.energies, fade(colors.s3, 0.8), 2);
      axes.line(stairs, colors.ink, 2.5);
      if (heights.length) axes.dot(heights.at(-1), 5, bounciness(ball.e));
    });
    const c = plot.context;
    label(c, axes.right, axes.top - 2, "Energy of the chosen ball", { align: "right", color: colors.ink });
    label(c, axes.right, axes.top + 14, "Energy of all balls", { align: "right", color: colors.s3 });
  }
}
