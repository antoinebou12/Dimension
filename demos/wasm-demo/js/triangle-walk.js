// The walk of a triangle in a landscape, for the pages about the method of Nelder and Mead.

import { colors, fade } from "./view.js";
import { groups } from "./fields.js";

/** What a step does to the triangle, in the order of the binding. */
export const MOVES = ["mirror", "stretch", "half way", "inside", "shrink"];

/** Reads a `TriangleWalk` into triangles and steps. */
export function readWalk(walk) {
  const triangles = groups(walk.triangles(), 11).map((v) => ({ corners: [0, 3, 6].map((i) => v.slice(i, i + 3)), far: v[9], asked: v[10] }));
  const moves = groups(walk.moves(), 9).map(([mx, my, rx, ry, rh, sx, sy, sh, kind]) =>
    ({ middle: [mx, my], mirrored: [rx, ry, rh], second: Number.isNaN(sx) ? null : [sx, sy, sh], kind }));
  return { triangles, moves };
}

/** Distance from the lowest corner to the farthest one. */
export const sizeOf = ({ corners: [a, b, c] }) => Math.max(Math.hypot(b[0] - a[0], b[1] - a[1]), Math.hypot(c[0] - a[0], c[1] - a[1]));

const flat = ([x, y]) => [x, y, 0];

/** Draws all triangles until `now`, and what the next step tries. */
export function drawWalk(view, { triangles, moves }, now) {
  // Older triangles are fainter, but the first one stays visible.
  for (let i = Math.max(0, now - 40); i < now; i++) {
    const alpha = Math.max(0.12, 0.5 - 0.03 * (now - 1 - i));
    view.polygon(triangles[i].corners.map(flat), { stroke: fade(colors.ink, alpha), width: 1.2, lift: 1 });
  }
  const { corners } = triangles[now];
  view.polygon(corners.map(flat), { fill: fade(colors.s1, 0.3), stroke: colors.s1, width: 2.5, lift: 4 });
  const pixels = corners.map((c) => view.project(flat(c)));
  const small = Math.max(...pixels.map((p) => Math.hypot(p[0] - pixels[0][0], p[1] - pixels[0][1]))) < 45;
  const move = moves[now];
  if (move) {
    const worst = corners[2];
    const far = move.kind === 1 && move.second ? move.second : move.mirrored;
    view.line(flat(worst), flat(far), colors.muted, 1.5, { dash: [4, 5], lift: 5 });
    if (move.kind === 4) {
      const [low, ...rest] = corners;
      view.polygon([low, ...rest.map((c) => [(low[0] + c[0]) / 2, (low[1] + c[1]) / 2])].map(flat), { stroke: colors.s3, width: 2.5, lift: 6 });
    } else {
      const next = move.kind === 0 ? move.mirrored : move.second;
      view.polygon([corners[0], corners[1], next].map(flat), { fill: fade(colors.s3, 0.14), stroke: colors.s3, width: 2.5, lift: 6 });
    }
    const taken = move.kind === 0 ? move.mirrored : move.kind === 4 ? null : move.second;
    for (const tried of [move.mirrored, move.second]) {
      if (tried) view.dot(flat(tried), tried === taken ? 6 : 4.5, tried === taken ? colors.s3 : colors.muted, { lift: 7 });
    }
  }
  view.dot(flat(corners[0]), small ? 4 : 6, colors.s1, { lift: 8 });
  view.dot(flat(corners[1]), small ? 3 : 5, colors.s1, { lift: 8 });
  view.dot(flat(corners[2]), small ? 3.5 : 6, colors.s2, { lift: 8 });
  if (small) return;
  // Names on the outside of the triangle, but not on a place that was tried.
  const tried = move ? [move.mirrored, move.second].filter(Boolean).map((p) => view.project(flat(p))) : [];
  const middle = [0, 1].map((k) => pixels.reduce((sum, p) => sum + p[k] / 3, 0));
  ["lowest", "", "highest"].forEach((name, i) => {
    if (!name) return;
    const [x, y] = [pixels[i][0] - middle[0], pixels[i][1] - middle[1]];
    const size = Math.hypot(x, y) || 1;
    const covers = (sign) => tried.some((p) => Math.abs(p[1] - pixels[i][1]) < 22 && sign * (p[0] - pixels[i][0]) > -4 && sign * (p[0] - pixels[i][0]) < 70);
    const right = covers(1) ? false : covers(-1) || x >= 0;
    view.text(flat(corners[i]), name, { dx: right ? 10 : -10, dy: 5 + (10 * y) / size, align: right ? "left" : "right", color: i ? colors.s2 : colors.s1, lift: 20 });
  });
}
