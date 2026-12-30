// What coloring is good for: courses that share a student can not be at the same time.

import { View, colors, fade } from "../../demos/js/view.js";
import { caption, h, stage } from "../../demos/js/ui.js";
import { toneOf, tonesNow } from "./coloring.js";
import { disc, stroke } from "./net.js";

const COURSES = ["Art", "Biology", "Chess", "Drama", "English", "French", "Guitar"];
const STUDENTS = [["Ada", [0, 1, 4]], ["Ben", [1, 2]], ["Cleo", [2, 3, 5]], ["Dev", [3, 4]], ["Eva", [0, 5, 6]], ["Finn", [4, 6]]];
/** The courses stand on a circle. */
const spot = (i) => [1.9 * Math.sin((2 * Math.PI * i) / COURSES.length), 1.2 * Math.cos((2 * Math.PI * i) / COURSES.length), 0];

export function mount(root, lib) {
  const takes = STUDENTS.map(([, courses]) => COURSES.map((_, i) => courses.includes(i)));
  const cells = [];
  const table = h("table", { class: "rows wishes" },
    h("thead", {}, h("tr", {}, h("th", {}, "Student"), ...COURSES.map((course) => h("th", { scope: "col" }, h("span", {}, course))))),
    h("tbody", {}, ...STUDENTS.map(([name], s) => h("tr", {}, h("th", { scope: "row" }, name), ...COURSES.map((course, i) => {
      const box = h("input", { type: "checkbox", "aria-label": `${name} takes ${course}`, onchange: () => {
        takes[s][i] = box.checked;
        plan();
      } });
      box.checked = takes[s][i];
      const cell = h("td", {}, box);
      cells.push([cell, i]);
      return cell;
    })))));
  const picture = h("div");
  const slots = h("div", { class: "slots" });
  root.append(h("div", { class: "main-side" }, h("div", { class: "wide-scroll" }, table), picture), slots);
  const say = caption(root);
  const view = new View(stage(picture, "The courses as a graph. A line connects two courses that somebody takes both.", "low"), { flat: true, fit: [2.75, 1.65], orbit: false });
  let [pairs, given] = [[], []];

  function plan() {
    // Two courses are neighbors if somebody takes both.
    pairs = COURSES.flatMap((_, a) => COURSES.flatMap((_, b) => (a < b && takes.some((row) => row[a] && row[b]) ? [[a, b]] : [])));
    const steps = new lib.WasmColoringSteps(new Uint32Array(pairs.flat()), new Uint32Array(COURSES.map((_, i) => i)), true);
    const tones = steps.colors();
    given = [];
    steps.nodes().forEach((course, i) => (given[course] = tones[i]));
    steps.free();
    view.dirty = true;
    const count = 1 + Math.max(...given);
    cells.forEach(([cell, course]) => cell.style.setProperty("--tone", toneOf(given[course])));
    slots.replaceChildren(...Array.from({ length: count }, (_, slot) => h("div", { style: `--tone: ${toneOf(slot)}` },
      h("b", {}, `${9 + slot}:00`), ...COURSES.filter((_, i) => given[i] === slot).map((course) => h("span", {}, course)))));
    const most = Math.max(...takes.map((row) => row.filter(Boolean).length));
    const busy = STUDENTS.find((_, s) => takes[s].filter(Boolean).length === most)[0];
    if (most < 2) return say("One hour is enough, because nobody takes two courses.");
    say(count <= most
      ? `${count} hours. Fewer are not possible, because ${busy} takes ${most} courses.`
      : `${count} hours. ${busy} takes ${most} courses, so at least ${most} are needed. This alone does not tell if ${most} are enough.`);
  }

  function draw() {
    view.clear();
    const tones = tonesNow();
    for (const [a, b] of pairs) stroke(view, [view.project(spot(a)), view.project(spot(b))], fade(colors.ink, 0.4), 2);
    COURSES.forEach((course, i) => {
      const at = view.project(spot(i));
      disc(view, at, course[0], tones[given[i]], { radius: 14 });
      const low = spot(i)[1] < 0.4;
      view.push(70, (c) => {
        c.font = "600 12px system-ui, sans-serif";
        c.textAlign = "center";
        c.lineWidth = 4;
        c.strokeStyle = colors.stage;
        c.fillStyle = colors["ink-2"];
        const y = at[1] + (low ? 29 : -21);
        c.strokeText(course, at[0], y);
        c.fillText(course, at[0], y);
      });
    });
    view.flush();
  }

  plan();
  return {
    redraw: draw,
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
