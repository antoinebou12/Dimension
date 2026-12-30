// The four projections next to the unwrapped map, all for the same model.

import { MAPS, MODELS, drawMap, modelOptions, paintOf, times, unpackAtlas } from "../atlas.js";
import { sheet } from "../flat.js";
import { percent } from "../mesh.js";
import { Textured, checker } from "../textured.js";
import { caption, choice, controls, h, stage } from "../ui.js";
import { View, colors } from "../view.js";

const ORDER = ["planar", "box", "cylinder", "sphere", "unwrap"];

export function mount(root, { UvAtlas }) {
  const model = choice(root, "Model", modelOptions, "duck", () => build());
  const row = h("div", { class: "quad" });
  root.append(row);
  const drawer = new Textured();
  const picture = checker();
  const cells = ORDER.map((kind) => {
    const name = MAPS.find(([id]) => id === kind)[1];
    const cell = h("div", {}, h("h3", {}, name));
    row.append(cell);
    const view = new View(stage(cell, `${name}: the model`, "small grab"), { target: [0, 0.32, 0], fit: [1.75, 1.3], yaw: 0.45, pitch: 0.25 });
    const map = sheet(cell, `${name}: the flat map`, "square");
    map.canvas.style.marginTop = "0.5rem";
    const note = h("p", { class: "units", "data-value": kind });
    cell.append(note);
    const layers = { skin: drawer.layer(), lines: drawer.layer() };
    layers.skin.picture(picture);
    return { kind, view, map, note, ...layers };
  });
  const say = caption(root);
  const bar = controls(root);
  const paint = bar.select("Colors", [["board", "Checkerboard"], ["angles", "Bent angles"], ["sizes", "Too large or small"]], "board", () => color());

  function build() {
    const { target, fit } = MODELS[model.value];
    for (const cell of cells) {
      cell.atlas = unpackAtlas(new UvAtlas(model.value, cell.kind, 57));
      cell.skin.set(cell.atlas.positions, cell.atlas.uvs, cell.atlas.triangles);
      cell.lines.edges(cell.atlas.positions, cell.atlas.uvs, cell.atlas.borders);
      Object.assign(cell.view, { target, fit });
      cell.view.resize();
      const { angles, twice } = cell.atlas.numbers;
      cell.note.textContent = `Angles ${times(angles)}, used twice ${percent(twice)}`;
    }
    const best = cells.slice(0, 4).reduce((a, b) => (b.atlas.numbers.angles < a.atlas.numbers.angles ? b : a));
    const own = cells.at(-1).atlas.numbers;
    say(`The best projection for the angles is “${best.note.parentElement.firstChild.textContent}” with ${times(best.atlas.numbers.angles)}. The unwrapped map has ${times(own.angles)}, and no place of its picture is used twice. It pays with ${own.charts} charts.`);
    color();
  }

  function color() {
    for (const cell of cells) {
      cell.skin.tint(paintOf(cell.atlas, paint.value));
      cell.view.dirty = cell.map.dirty = true;
    }
  }

  build();
  return {
    redraw: color,
    frame() {
      // All models turn together.
      const turned = cells.find(({ view }) => view.yaw !== view.oldYaw || view.pitch !== view.oldPitch);
      if (turned) {
        const { yaw, pitch } = turned.view;
        for (const { view } of cells) Object.assign(view, { yaw, pitch, oldYaw: yaw, oldPitch: pitch, dirty: true });
      }
      for (const { view, map, atlas, skin, lines } of cells) {
        if (view.dirty) {
          view.dirty = false;
          view.clear();
          drawer.draw(view, [{ layer: skin }, { layer: lines, lift: 0.002, color: colors.ink, width: 1.25 }]);
          view.flush();
        }
        if (map.dirty) {
          map.dirty = false;
          drawMap(map, atlas, { paint: paintOf(atlas, paint.value), picture, edges: false, margin: 6 });
        }
      }
    },
  };
}
