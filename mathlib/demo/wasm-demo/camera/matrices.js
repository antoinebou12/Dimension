// The two matrices of the camera with a name for each row, and one corner on its way through them.

import { colors } from "../../demos/js/view.js";
import { choice, h } from "../../demos/js/ui.js";
import { CORNERS, camera, num, project } from "./scene.js";

const minus = (v) => (Math.abs(v) < 5e-4 ? 0 : v).toFixed(2).replace("-", "−");
const ROWS = {
  view: [
    ["right", "The first three numbers are the direction to the right of the camera."],
    ["up", "The direction up in the picture."],
    ["back", "The direction against the view. The camera looks at −z."],
    ["", "Always 0, 0, 0, 1. It carries the 1 of the point along."],
  ],
  lens: [
    ["zoom x", "1 / (aspect × tan(field of view / 2)). A larger number is a longer lens."],
    ["zoom y", "1 / tan(field of view / 2)"],
    ["depth", "Two numbers from near and far. They bring the near plane to −1 and the far plane to 1."],
    ["w = distance", "Takes −z, the distance along the view. The division by it makes far things small."],
  ],
  orthographic: [
    ["zoom x", "2 / width of the picture. A larger number is a smaller part of the world."],
    ["zoom y", "2 / height of the picture"],
    ["depth", "Two numbers from near and far. They bring the near plane to −1 and the far plane to 1."],
    ["w = 1", "Always 0, 0, 0, 1. The distance does not count, and the division by w changes nothing."],
  ],
};

export function mount(root, lib) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  /** A matrix as a table. The cells of `live` columns change with the camera. */
  const table = (title, key) => {
    const box = h("div");
    pair.append(box);
    const cells = [];
    const names = [];
    const body = ROWS[key].map((_, i) => {
      const row = Array.from({ length: 4 }, () => h("td"));
      cells.push(row);
      names.push(h("th", { scope: "row" }));
      return h("tr", { "data-row": i }, names[i], ...row);
    });
    const notes = h("dl", { class: "row-notes" });
    box.append(h("h3", {}, title), h("div", { class: "system" }, h("table", { class: "camera-matrix" }, h("tbody", {}, ...body))), notes);
    let shown = null;
    /** Writes the names of the rows, and what they mean. */
    const explain = (kind) => {
      if (kind === shown) return;
      shown = kind;
      ROWS[kind].forEach(([name], i) => (names[i].textContent = name));
      notes.replaceChildren(...ROWS[kind].flatMap(([name, text]) => [h("dt", {}, name || "last row"), h("dd", {}, text)]));
    };
    explain(key);
    return { cells, explain };
  };
  const view = table("V moves the world in front of the camera", "view");
  const lens = table("P is the lens", "lens");
  pair.children[0].append(h("p", { class: "note" }, "The last column says where the middle of the world is, seen from the camera."));

  root.append(h("h3", { class: "way-title" }, "One corner on its way"));
  const which = choice(root, "Corner of the box", CORNERS.map(({ name }) => [name, `Corner ${name}`]), "A", () => (dirty = true));
  const way = h("ol", { class: "way" });
  root.append(way);
  const steps = [
    ["World", "where it stands"],
    ["Camera", "V times the corner"],
    ["Before the division", "P times that, with w"],
    ["In the cube", "divided by w"],
    ["In the picture", "in percent from the upper left"],
  ].map(([name, how]) => {
    const value = h("output");
    way.append(h("li", {}, h("b", {}, name), h("span", {}, how), value));
    return value;
  });
  let dirty = true;
  camera.follow(() => (dirty = true));

  function draw() {
    const now = camera.look(lib);
    lens.explain(camera.lens > 0.5 ? "orthographic" : "lens");
    for (const [{ cells }, matrix] of [[view, now.view], [lens, now.projection]]) {
      cells.forEach((row, i) => row.forEach((cell, j) => {
        const v = matrix.get(i, j);
        cell.textContent = minus(v);
        cell.classList.toggle("zero", Math.abs(v) < 5e-4);
      }));
    }
    const { at } = CORNERS.find((c) => c.name === which.value);
    const seen = Array.from(now.view.mulVectorF32(Float32Array.of(...at, 1)));
    const clip = Array.from(now.projection.mulVectorF32(Float32Array.from(seen)));
    const [x, y, z] = project(lib, now.both, [at])[0];
    const list = (values) => values.map(minus).join(", ");
    steps[0].textContent = list(at);
    steps[1].textContent = list(seen.slice(0, 3));
    steps[2].textContent = `${list(clip.slice(0, 3))}, w = ${minus(clip[3])}`;
    steps[3].textContent = clip[3] > 0 ? list([x, y, z]) : "behind the camera";
    const inside = lib.isInView(now.both, ...at);
    steps[4].textContent = inside ? `${Math.round(50 * (x + 1))}% right, ${Math.round(50 * (1 - y))}% down` : "outside of the picture";
    steps[4].style.color = inside ? "" : colors.bad;
    root.dataset.near = num(camera.near);
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty) draw();
      dirty = false;
    },
  };
}
