// Tiny mirrors from close, and the light that they reflect together from far away.

import { View, colors, draggable, fade } from "../view.js";
import { controls, h, legend, readouts, stage } from "../ui.js";

const MIRRORS = 44;
const RAYS = 26;
const ANGLES = 721;
const degrees = (v) => `${Math.round(v)}°`;

export function mount(root, { RoughProfile, reflectionLobe, reflectedTotal }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div"), h("div")];
  pair.append(left, right);
  left.append(h("h3", {}, "From close: a chain of tiny mirrors"));
  const close = new View(stage(left, "A cut through a rough surface, with rays of light that bounce from mirror to mirror"), {
    flat: true, target: [0, 0.42, 0], fit: [1.02, 0.78],
  });
  right.append(h("h3", {}, "From far: how bright it looks"));
  const far = new View(stage(right, "The surface as a flat line, with a curve that shows how bright it looks from each direction"), {
    flat: true, target: [0, 0.5, 0], fit: [1.12, 0.66],
  });
  legend(root, [["s1", "Light that hits one mirror"], ["s2", "Light that hits a second mirror"], ["s3", "Brightness from each direction, by the formula"]]);
  const numbers = readouts(root, {
    back: "Light that comes back, by the formula", again: "Rays that hit a second mirror", mirror: "Direction of a perfect mirror", best: "Brightest direction",
  });
  const bar = controls(root);
  const roughness = bar.slider("Roughness", { min: 0.1, max: 1, step: 0.05, value: 0.6, format: (v) => v.toFixed(2) }, () => build());
  const angle = bar.slider("Angle of the light", { min: 0, max: 80, value: 40, format: degrees }, () => (dirty = true));

  let profile = null;
  let corners = [];
  let dirty = true;

  function build() {
    profile?.free();
    profile = new RoughProfile(roughness.value, MIRRORS);
    const flat = profile.corners();
    corners = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], 0]);
    dirty = true;
  }

  const light = () => (-angle.value * Math.PI) / 180;
  for (const [view, reach] of [[close, 1.12], [far, 1.05]]) {
    draggable(view, () => [{
      at: [reach * Math.sin(light()), reach * Math.cos(light()), 0],
      reach: 60,
      move([x, y]) {
        angle.value = Math.max(0, Math.min(80, (Math.atan2(-x, Math.max(y, 0.01)) * 180) / Math.PI));
        dirty = true;
      },
    }]);
  }

  function drawClose() {
    close.clear();
    let again = 0;
    let hits = 0;
    for (let i = 0; i < RAYS; i++) {
      const flat = profile.follow(light(), -0.96 + (1.92 * (i + 0.5)) / RAYS);
      const points = Array.from({ length: flat.length / 2 }, (_, k) => [flat[2 * k], flat[2 * k + 1], 0]);
      const count = points.length - 2;
      if (count === 0) continue;
      hits += 1;
      again += count > 1 ? 1 : 0;
      const color = count > 1 ? colors.s2 : colors.s1;
      points.slice(1, -1).forEach((p, k, all) => k && close.line(all[k - 1], p, color, 2, { lift: 2 }));
      const [last, out] = points.slice(-2);
      close.line(points[0], points[1], fade(color, 0.35), 1.2, { lift: 1 });
      close.arrow(last, out.map((v, k) => 0.42 * (v - last[k])), color, 1.8, 2);
    }
    close.polygon([...corners, [1, -1, 0], [-1, -1, 0]], { fill: colors.shape, lift: 3 });
    close.path(corners, colors.ink, 2.5, { lift: 4 });
    const at = [1.12 * Math.sin(light()), 1.12 * Math.cos(light()), 0];
    close.dot(at, 9, colors.ink, { lift: 5 });
    close.flush();
    numbers.set({ again: `${again} of ${hits}` });
  }

  function drawFar() {
    const lobe = reflectionLobe(light(), roughness.value, ANGLES);
    let best = 0;
    lobe.forEach((v, i) => v > lobe[best] && (best = i));
    const to = (i) => (i / (ANGLES - 1) - 0.5) * Math.PI;
    far.clear();
    far.polygon([[-1.1, 0, 0], [1.1, 0, 0], [1.1, -0.5, 0], [-1.1, -0.5, 0]], { fill: colors.shape, lift: -3 });
    far.line([-1.1, 0, 0], [1.1, 0, 0], colors.ink, 2.5, { lift: 3 });
    far.line([0, 0, 0], [0, 1.05, 0], colors.line, 1.5, { dash: [4, 5], lift: -2 });
    const curve = Array.from(lobe, (v, i) => {
      const size = v / lobe[best];
      return [size * Math.sin(to(i)), size * Math.cos(to(i)), 0];
    });
    far.polygon(curve, { fill: fade(colors.s3, 0.3), stroke: colors.s3, width: 2.5, lift: 0 });
    const mirror = -light();
    far.line([0, 0, 0], [1.08 * Math.sin(mirror), 1.08 * Math.cos(mirror), 0], colors.ink, 1.5, { dash: [6, 5], lift: 1 });
    const at = [1.05 * Math.sin(light()), 1.05 * Math.cos(light()), 0];
    far.arrow(at, at.map((v) => -0.94 * v), colors.s1, 3, 2);
    far.dot(at, 9, colors.ink, { lift: 5 });
    far.flush();
    numbers.set({
      back: `${Math.round(100 * reflectedTotal(light(), roughness.value))}%`,
      mirror: degrees(angle.value),
      best: degrees((to(best) * 180) / Math.PI),
    });
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (!dirty && !close.dirty && !far.dirty) return;
      drawClose();
      drawFar();
      dirty = close.dirty = far.dirty = false;
    },
  };
}
