// The easy way: from the pose of the plate to the lengths of its legs.

import { HOME, SIZES, STROKE, VIEW, drawPlatform, endsOf } from "../six-legs.js";
import { caption, controls, h, stage } from "../ui.js";
import { View, colors } from "../view.js";

const DEG = 180 / Math.PI;
const RIDE = [[0.12, 0.9, 0], [0.12, 0.7, 1], [0.07, 1.6, 2], [0.16, 1.1, 0.5], [0.16, 0.8, 1.7], [0.22, 0.5, 0.2]];

export function mount(root, { SixLegs }) {
  const side = root.appendChild(h("div", { class: "main-side" }));
  const left = side.appendChild(h("div"));
  const right = side.appendChild(h("div"));
  const view = new View(stage(left, "A plate on six legs that get longer and shorter", "tall"), VIEW);
  right.append(h("p", { class: "units" }, "Length of each leg"));
  const bars = right.appendChild(h("div", { class: "joint-bars legs" }));
  const legs = Array.from({ length: 6 }, (_, i) => {
    const fill = h("i");
    const text = h("output", { "data-value": `leg-${i + 1}` });
    bars.append(h("div", {}, h("span", {}, String(i + 1)), h("b", {}, fill), text));
    return { fill, text };
  });
  const say = caption(right);
  const bar = controls(root);
  const ride = bar.toggle("Ride along", !matchMedia("(prefers-reduced-motion: reduce)").matches, () => (dirty = true));
  const sliders = [["x", 0.4], ["y", 0.4], ["z", 0.35], ["Roll", 40], ["Pitch", 40], ["Yaw", 70]].map(([name, size], i) => bar.slider(name, {
    min: i === 2 ? 0.6 : -size, max: i === 2 ? 1.3 : size, step: i < 3 ? 0.01 : 1, value: i === 2 ? HOME[2] : 0,
    format: (v) => (i < 3 ? `${v.toFixed(2)} m` : `${Math.round(v)}°`),
  }, () => {
    ride.checked = false;
    dirty = true;
  }));
  bar.button("Back to the middle", () => {
    ride.checked = false;
    sliders.forEach((slider, i) => (slider.value = HOME[i]));
    dirty = true;
  });

  const robot = new SixLegs(...SIZES);
  const ends = endsOf(robot);
  let clock = 0;
  let dirty = true;

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (ride.checked) {
        clock += dt;
        RIDE.forEach(([size, speed, from], i) => (sliders[i].value = HOME[i] + (i < 3 ? 1 : DEG) * size * Math.sin(speed * clock + from) * Math.min(1, clock)));
        dirty = true;
      }
      if (!dirty && !view.dirty) return;
      const pose = sliders.map((slider, i) => slider.value / (i < 3 ? 1 : DEG));
      const lengths = [...robot.lengths(pose)];
      const wrong = lengths.map((l) => l < STROKE[0] || l > STROKE[1]);
      view.clear();
      view.floor(1.5, 0.25, -0.03);
      drawPlatform(view, ends, [...robot.pose(pose)], { colorOf: (i) => (wrong[i] ? colors.bad : colors.s1) });
      view.flush();
      legs.forEach(({ fill, text }, i) => {
        const share = (lengths[i] - STROKE[0]) / (STROKE[1] - STROKE[0]);
        fill.style.width = `${100 * Math.max(0, Math.min(1, share))}%`;
        fill.style.background = wrong[i] ? "var(--bad)" : "";
        text.textContent = `${lengths[i].toFixed(3)} m`;
      });
      const bad = wrong.flatMap((is, i) => (is ? [i + 1] : []));
      const how = [...new Set(bad.map((i) => (lengths[i - 1] < STROKE[0] ? "shorter" : "longer")))].join(" or ");
      say(bad.length
        ? `${bad.length > 1 ? "Legs" : "Leg"} ${bad.join(", ")} would have to be ${how} than possible. This pose is out of reach.`
        : "Each length is the distance between two points. So each motor knows its answer at once, without the other five.");
      dirty = view.dirty = false;
    },
  };
}
