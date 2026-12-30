// Layers of noise, each finer and weaker than the one before, and the land that they add up to.

import { View, colors, diverging, fade, rgb } from "../../demos/js/view.js";
import { landColor } from "../../demos/js/land.js";
import { Pixels } from "../../demos/js/pixels.js";
import { caption, controls, digits, h, player, stage } from "../../demos/js/ui.js";
import { Field } from "./field.js";

const MOST = 8;
const STEEP = 0.95;
const START = [9, 20];
const TILE = [96, 60];

export function mount(root, lib) {
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const view = new Field(left, "Land that is a sum of noise", { steep: STEEP, fine: 40, pitch: 0.62 });
  const say = caption(left);
  const steps = player(left, { label: "Layers", interval: 1.5, onChange: (step) => {
    from = Math.abs(step - shown) > 1 ? step : shown;
    part = from === step ? 1 : 0;
    shown = step;
    explain();
  } });
  side.append(h("h3", {}, "The layers"));
  const list = h("div", { class: "layer-tiles" });
  side.append(list);
  const tiles = Array.from({ length: MOST }, (_, k) => {
    const [button, name] = [h("button", { type: "button", onclick: () => steps.go(k + 1) }), h("span")];
    const tile = new View(stage(button, `Layer ${k + 1} alone`, "layer-tile"), { flat: true });
    button.append(name);
    list.append(button);
    return { button, name, tile };
  });

  const row = controls(root);
  const count = row.slider("Octaves", { min: 1, max: MOST, value: 6 }, () => {
    version++;
    steps.setMax(count.value, count.value);
  });
  const lacunarity = row.slider("Lacunarity", { min: 1.4, max: 3, step: 0.01, value: 2, format: (v) => `× ${v.toFixed(2)} finer` }, () => change());
  const gain = row.slider("Gain", { min: 0.2, max: 0.9, step: 0.05, value: 0.5, format: (v) => `× ${v.toFixed(2)} as strong` }, () => change());
  const dots = row.toggle("Corners of the first grid", false, () => (view.dirty = true));
  row.button("Another place", () => {
    view.go([view.corner[0] + 11, view.corner[1] + 6]);
    change();
  });

  /** The layers glide from `from` to `shown`, and `part` is how far they are. */
  let [from, shown, part] = [0, 0, 1];
  let version = 0;

  const settings = () => [count.value, lacunarity.value, gain.value];
  const picture = (first, last) => (...where) => lib.fbmPicture(...where, first, last, ...settings());

  function change() {
    version++;
    explain();
  }

  function explain() {
    const [many, finer, weaker] = settings();
    view.dirty = true;
    tiles.forEach(({ button, name, tile }, k) => {
      button.hidden = k >= many;
      name.textContent = `Fine × ${digits(finer ** k, 3)}, strong × ${digits(weaker ** k, 2)}`;
      button.classList.toggle("later", k >= shown);
      tile.dirty = true;
    });
    const twice = finer === 2 && shown > 1;
    say([
      "Still flat. Now add one layer of noise after the other.",
      "The first layer alone: round hills, all of about the same size. No mountain looks like this.",
      `The second layer is ${digits(finer)} times as fine and ${digits(weaker)} times as strong. It puts smaller hills on the large ones.`,
      "And again. The large shapes stay, because each new layer is weaker.",
    ][Math.min(shown, 3)] + (shown === many && many > 3 ? ` After ${many} layers, there is something to see at every size.${twice ? " Show the corners of the first grid: all layers are 0 there, because each grid is exactly twice as fine." : ""}` : ""));
  }

  const land = () => Uint8Array.from(Array.from({ length: 256 }, (_, i) => landColor(0.34 + 0.66 * (i / 255))).flat());

  function drawTiles() {
    const table = Uint8Array.from(Array.from({ length: 256 }, (_, i) => rgb(diverging((i / 127.5 - 1)))).flat());
    const [left0, bottom] = view.land;
    const area = new Float64Array([left0, bottom, left0 + 3.2, bottom + 2]);
    tiles.slice(0, count.value).forEach(({ tile }, k) => {
      const values = picture(k, k + 1)(area, ...TILE);
      // Weak layers get a bit more color, so that they can still be seen.
      const strength = 3.4 * gain.value ** (-k / 2);
      const pixels = new Pixels(...TILE).paint((i) => {
        const at = 3 * Math.max(0, Math.min(255, Math.round(127.5 + 127.5 * strength * values[i])));
        return table.subarray(at, at + 3);
      });
      tile.clear();
      pixels.draw(tile.context, 0, 0, tile.width, tile.height, { smooth: true });
      tile.dirty = false;
    });
  }

  function draw() {
    const last = from + (shown - from) * part;
    view.clear();
    view.hills([version, last.toFixed(3)].join(), picture(0, last), land());
    if (dots.checked) {
      view.grid(fade("#000000", 0.35), 1);
      for (const [x, y] of view.corners) view.dot([x, y, 0], 5, colors.s2, { lift: 5 });
    }
    view.flush();
  }

  view.go(START);
  steps.setMax(count.value);
  return {
    redraw() {
      draw();
      drawTiles();
    },
    frame(dt) {
      steps.tick(dt);
      if (part < 1) {
        part = Math.min(1, part + dt / 0.6);
        view.dirty = true;
      }
      if (view.dirty) draw();
      if (tiles.some(({ tile }, k) => tile.dirty && k < count.value)) drawTiles();
      view.dirty = false;
    },
  };
}
