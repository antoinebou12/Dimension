// Maps on solid bodies. Each country has a place on the flat map and a place on the body.

import { add, cross, dot, mulAdd, normalize, scale } from "../../demos/js/math.js";

/** Size of the ball and of the flat map. */
const RADIUS = 2.05;
const FLAT = 2.3;

const mean = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
const distance = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]));

/** Keeps the part of a polygon with x · a + y · b ≤ c. Each corner knows what is behind the side that starts there. */
function cut(corners, [a, b], c, to) {
  const over = ({ at }) => at[0] * a + at[1] * b - c;
  return corners.flatMap((corner, i) => {
    const next = corners[(i + 1) % corners.length];
    const [p, q] = [over(corner), over(next)];
    const cross = () => mean(corner.at, next.at, p / (p - q));
    if (p <= 0) return q <= 0 ? [corner] : [corner, { at: cross(), to }];
    return q <= 0 ? [{ at: cross(), to: corner.to }] : [];
  });
}

/** Points along the border, not farther apart than `gap`. Countries that touch only at a point are not neighbors. */
function sampled(all, gap) {
  const corners = all.filter(({ at }, i) => distance(at, all[(i + 1) % all.length].at) > 1e-6);
  return corners.flatMap(({ at, to }, i) => {
    const next = corners[(i + 1) % corners.length].at;
    const n = Math.max(1, Math.ceil(distance(at, next) / gap));
    return Array.from({ length: n }, (_, k) => ({ at: mean(at, next, k / n), to, middle: k === n >> 1 }));
  });
}

/**
 * Countries around some directions, on a ball or as the faces of a solid body. Each place belongs to the
 * nearest direction. The flat map shows the ball as seen from `front`: the distance and direction from
 * there are right, and the edge of the map is one single point at the back.
 */
function ball({ seeds, front, faces, rings, gap }) {
  const middle = normalize(front);
  const right = normalize(cross([0, 1, 0], middle));
  const up = cross(middle, right);
  const angle = (p) => Math.acos(Math.max(-1, Math.min(1, dot(p, middle))));
  const turn = (p) => Math.atan2(dot(p, up), dot(p, right));
  const flat = (away, around) => [Math.cos(around), Math.sin(around)].map((v) => (FLAT * away * v) / Math.PI);
  const toward = (away, around) => add(scale(middle, Math.cos(away)), scale(add(scale(right, Math.cos(around)), scale(up, Math.sin(around))), Math.sin(away)));
  const nearest = (p) => seeds.reduce((best, s, i) => (dot(p, s) > dot(p, seeds[best]) ? i : best), 0);
  const back = nearest(scale(middle, -1));

  return seeds.map((seed, id) => {
    const e1 = normalize(cross(Math.abs(seed[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], seed));
    const e2 = cross(seed, e1);
    let corners = [[-9, -9], [9, -9], [9, 9], [-9, 9]].map((at) => ({ at, to: -1 }));
    seeds.forEach((other, to) => {
      if (to !== id) corners = cut(corners, [dot(e1, other), dot(e2, other)], 1 - dot(seed, other), to);
    });
    const border = sampled(corners, gap).map(({ at, ...rest }) => ({ ...rest, at: normalize(add(seed, add(scale(e1, at[0]), scale(e2, at[1])))) }));
    const solid = (p) => {
      if (!faces) return { point: scale(p, RADIUS), normal: p };
      return { point: scale(p, (0.64 * RADIUS) / dot(p, seed)), normal: seed };
    };
    // The country at the back is a ring on the flat map, and the edge of the map is its middle.
    const at = id !== back
      ? (i, t) => {
        const p = normalize(mean(seed, border[i].at, t));
        return { ...solid(p), flat: flat(angle(p), turn(p)) };
      }
      : (i, t) => {
        const around = turn(border[i].at);
        const away = Math.PI + (angle(border[i].at) - Math.PI) * t;
        return { ...solid(toward(away, around)), flat: flat(away, around) };
      };
    let label = { ...solid(seed), flat: flat(angle(seed), turn(seed)) };
    if (id === back) {
      const wide = border.reduce((best, b, i) => (angle(b.at) < angle(border[best].at) ? i : best), 0);
      label = { ...label, flat: at(wide, 0.42).flat };
    }
    return { id, at, border, rings, label, ring: id === back ? FLAT : 0, convex: true, even: faces };
  });
}

/** Seven hexagons that cover a donut. Each one has a border with all others. */
function donut() {
  const [thick, wide] = [0.82, 1.6];
  // The first two of three directions to neighbors, on the flat map and as parts of a turn on the donut.
  const flat = ([i, j]) => [1.42 * (i - j / 2), 1.42 * j * Math.sqrt(0.75)];
  const turns = ([i, j]) => [(i + 2 * j) / 7, (2 * i - 3 * j) / 7];
  const number = ([i, j]) => (((i + 2 * j) % 7) + 7) % 7;
  const around = [[1, 0], [1, 1], [0, 1], [-1, 0], [-1, -1], [0, -1]];
  const solid = (place) => {
    const [a, b] = turns(place).map((v) => 2 * Math.PI * v);
    const out = [Math.sin(a), 0, Math.cos(a)];
    const normal = add(scale(out, Math.cos(b)), [0, Math.sin(b), 0]);
    return { point: mulAdd(scale(out, wide), normal, thick), normal };
  };
  const corners = around.map((d, i) => ({ d, at: mean([0, 0], add2(around.at(i - 1), d), 1 / 3) }));
  const countries = [[0, 0], ...around].map((home) => {
    const border = sampled(corners.map(({ d, at }) => ({ at: add2(home, at), to: number(add2(home, d)) })), 0.09);
    const at = (i, t) => {
      const place = mean(home, border[i].at, t);
      return { ...solid(place), flat: flat(place) };
    };
    return { id: number(home), at, border, rings: 6, label: { ...solid(home), flat: flat(home) }, ring: 0 };
  });
  const copies = [[1, 3], [3, 2], [2, -1], [-1, -3], [-3, -2], [-2, 1]].map(flat);
  return { countries: countries.sort((a, b) => a.id - b.id), copies };
}
const add2 = (a, b) => [a[0] + b[0], a[1] + b[1]];

/** Directions that are spread over the ball, a little out of order. */
function spread(n) {
  const random = (i) => Math.abs(Math.sin(78.233 * (i + 1)) * 43758.5453) % 1;
  return Array.from({ length: n }, (_, i) => {
    const y = 1 - (2 * i + 1) / n;
    const turn = 2.399963 * i + 0.9 * random(i);
    const r = Math.sqrt(1 - y * y);
    return normalize([r * Math.cos(turn), y + 0.24 * (random(i + n) - 0.5), r * Math.sin(turn)]);
  });
}

/** All pairs of countries with a common border. */
export function borders(countries) {
  const pairs = new Map();
  for (const { id, border } of countries) for (const { to } of border) if (id < to) pairs.set(`${id} ${to}`, [id, to]);
  return [...pairs.values()];
}

const corner = (i) => normalize([i & 1 ? 1 : -1, i & 2 ? 1 : -1, i & 4 ? 1 : -1]);

/** The maps, with the order in which the greedy coloring starts, and the first look at the body. */
export const WORLDS = {
  diamond: {
    name: "Diamond",
    order: [7, 0, 6, 1, 5, 2, 3, 4],
    look: [0.45, 0.36],
    make: () => ({ countries: ball({ seeds: Array.from({ length: 8 }, (_, i) => corner(i)), front: [1, 1, 1], faces: true, rings: 1, gap: 0.12 }), copies: [] }),
  },
  globe: {
    name: "Globe",
    order: null,
    look: [0.3, 0.3],
    make: () => ({ countries: ball({ seeds: spread(22), front: [0.4, 0.35, 1], faces: false, rings: 4, gap: 0.07 }), copies: [] }),
  },
  donut: { name: "Donut", order: [0, 1, 2, 3, 4, 5, 6], look: [0.3, 0.85], make: donut },
};
