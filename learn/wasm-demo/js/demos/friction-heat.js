// The table below two pucks that turn in place. Friction makes it warm, below the face or below the rim.

import { View, colors } from "../view.js";
import { Plot, label } from "../plot.js";
import { caption, choice, controls, h, legend, stage } from "../ui.js";
import { film } from "../film.js";
import { glow, groups } from "../fields.js";
import { Pixels } from "../pixels.js";

/** Radians per second at the start, and seconds of the film. Both pucks rest long before its end. */
const START = 30;
const SECONDS = 8;
/** A moment at which both pucks rest, for people who want no motion. */
const STILL = 3;
/** Degrees at the bright end of the colors, the same for both tables. */
const WARM = 8;
const TABLES = [
  { id: "face", name: "Face", row: "Below the face", color: "s1" },
  { id: "rim", name: "Rim", row: "Below the rim", color: "s2" },
];

export function mount(root, { FrictionHeat, frictionSpin }) {
  const kind = choice(root, "Heat", [["stays", "Heat stays where it is"], ["spreads", "Heat spreads"]], "stays", () => {
    build();
    time.goOn();
  });
  const tables = stage(root, "The table below both pucks from above. The brighter, the warmer", "wide");
  root.append(h("p", { class: "heat-scale" }, "As before", h("i"), `${WARM} °C warmer and more`));
  const chart = stage(root, "How much warmer the table is along a line through the middle of each puck", "low");
  legend(root, [["s1", "Below the face"], ["s2", "Below the rim"]]);
  const say = caption(root);
  const bar = controls(root);
  const time = film(bar, { seconds: SECONDS, still: STILL });
  const friction = bar.slider("Friction μ", { min: 0.05, max: 0.4, step: 0.01, value: 0.1, format: (v) => v.toFixed(2) }, () => {
    build();
    time.again();
  });

  const cells = TABLES.map(({ id }) => ["lost", "heat", "hottest"].map((name) => h("td", { "data-value": `${id}-${name}` }, "–")));
  root.append(h("table", { class: "shares" },
    h("thead", {}, h("tr", {}, ...["", "Lost by the puck", "Heat in the table", "Hottest place"].map((name) => h("th", { scope: "col" }, name)))),
    h("tbody", {}, ...TABLES.map(({ row }, i) => h("tr", {}, h("th", { scope: "row" }, row), ...cells[i])))));

  const view = new View(tables, { flat: true });
  const plot = new View(chart, { flat: true });
  let heat = null;
  let pixels = [];

  function build() {
    heat?.free();
    heat = new FrictionHeat(friction.value, START, kind.value === "spreads");
    pixels = pixels.length ? pixels : TABLES.map(() => new Pixels(heat.side, heat.side));
  }

  function write(pucks) {
    const hottest = TABLES.map((_, i) => heat.hottest(i));
    pucks.forEach(({ lost }, i) => {
      [`${lost.toFixed(2)} J`, `${heat.energy(i).toFixed(2)} J`, `+${hottest[i].toFixed(1)} °C`].forEach((text, k) => {
        if (cells[i][k].textContent !== text) cells[i][k].textContent = text;
      });
    });
    const turning = pucks.some(({ speed }) => speed);
    const energy = `${pucks[0].lost.toFixed(2)} J`;
    say(kind.value === "stays"
      ? turning
        ? "Each place keeps the heat that friction brings. The outer parts of the face slide faster than the inner ones, so the table gets warmer there. The rim puts everything on one thin line."
        : `Both pucks rest, and both have lost the same ${energy}. Below the face, the hottest place is ${hottest[0].toFixed(1)} °C warmer than before, and below the rim ${hottest[1].toFixed(1)} °C.`
      : turning
        ? "Friction brings heat, and at the same time it flows from hot places to cold ones. So the line below the rim gets wide, and not as hot."
        : `Both pucks rest, but the heat goes on to spread. The hottest places cool down, while each table keeps its ${energy}.`);
  }

  function drawTables(pucks) {
    view.clear();
    const c = view.context;
    const [gap, under] = [12, 24];
    const size = Math.min(view.height - gap - under, (view.width - 3 * gap) / 2);
    const top = (view.height - size - under + gap) / 2;
    const colorTable = glow();
    TABLES.forEach(({ name }, i) => {
      const left = view.width / 2 + (i ? gap / 2 : -gap / 2 - size);
      pixels[i].rgba(heat.picture(i, WARM, colorTable)).draw(c, left, top, size, size, { smooth: true });
      const [x, y] = [left + size / 2, top + size / 2];
      const radius = (heat.radius / heat.width) * size;
      const { angle } = pucks[i];
      c.strokeStyle = "rgba(255, 255, 255, 0.75)";
      c.lineCap = "round";
      c.lineWidth = 1;
      c.beginPath();
      c.arc(x, y, radius + 3, 0, 7);
      c.stroke();
      c.lineWidth = 2.5;
      c.beginPath();
      c.moveTo(x, y);
      c.lineTo(x + 0.88 * radius * Math.cos(angle), y - 0.88 * radius * Math.sin(angle));
      c.stroke();
      label(c, x, top + size + 17, name, { align: "center" });
    });
  }

  function drawChart() {
    plot.clear();
    const half = 50 * heat.width;
    const most = kind.value === "stays" ? 60 : 20;
    const axes = new Plot(plot, { x: [-half, half], y: [0, most], box: [44, 26, -16, -38] });
    axes.axes({ x: "Centimeters from the middle", y: "Warmer by, in °C" });
    axes.clip(() =>
      TABLES.forEach(({ color }, i) => {
        const cut = heat.cut(i);
        axes.line(Array.from(cut, (rise, k) => [((k + 0.5) / cut.length - 0.5) * 2 * half, rise]), colors[color], 2.5);
      }));
  }

  build();
  let dirty = true;
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      // `tick` comes first, because it also moves the time.
      if (time.tick(dt) || dirty || view.dirty || plot.dirty) {
        const now = heat.go(time.time);
        // Face and rim of the three pucks of the demo before, at the moment of the table.
        const pucks = groups(frictionSpin(friction.value, START, now), 5).slice(1).map(([angle, speed, lost]) => ({ angle, speed, lost }));
        write(pucks);
        drawTables(pucks);
        drawChart();
      }
      dirty = view.dirty = plot.dirty = false;
    },
  };
}
