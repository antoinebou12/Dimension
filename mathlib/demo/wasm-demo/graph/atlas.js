// Draws a map of countries flat, on a solid body, or between both.

import { View, colors, fade, mix } from "../../demos/js/view.js";
import { dot, normalize, sub } from "../../demos/js/math.js";
import { choice, h, stage } from "../../demos/js/ui.js";

const SECONDS = 0.9;
/** The light comes from the upper left, behind the eye. */
const LIGHT = normalize([-0.35, 0.6, 0.75]);

export class Atlas {
  constructor(root, label, className) {
    const box = h("div", { class: "ground" });
    root.append(box);
    this.view = new View(stage(box, label, className), { fit: [2.75, 2.45], orbit: true });
    this.view.canvas.classList.add("grab");
    choice(box, "How to look at it", [["2d", "2D"], ["3d", "3D"]], "3d", (id) => {
      this.goal = id === "3d" ? 1 : 0;
      this.view.canvas.classList.toggle("grab", id === "3d");
    });
    Object.assign(this, { part: 1, goal: 1, countries: [] });
    const { view } = this;
    const turn = view.turn.bind(view);
    view.turn = (yaw, pitch) => {
      this.aim = null;
      if (this.goal) turn(yaw, pitch);
    };
  }

  /** Shows another map. */
  load({ countries, copies }, [yaw, pitch]) {
    Object.assign(this.view, { yaw, pitch, dirty: true });
    this.aim = null;
    this.copies = copies;
    this.countries = countries.map((country) => {
      const { at, border, rings, id } = country;
      const lines = Array.from({ length: rings + 1 }, (_, k) => border.map((_, i) => at(i, k / rings)));
      const patches = lines.slice(1).flatMap((outer, k) => outer.map((_, i) => {
        const j = (i + 1) % outer.length;
        const spots = [lines[k][i], outer[i], outer[j], lines[k][j]];
        return { id, spots, normal: normalize(spots.reduce((sum, { normal }) => sum.map((v, a) => v + normal[a]), [0, 0, 0])) };
      }));
      // The half of each road to a neighbor that is in this country.
      const roads = border.flatMap(({ middle }, i) => (middle ? [Array.from({ length: 9 }, (_, k) => at(i, k / 8))] : []));
      return { ...country, edge: lines.at(-1), patches, roads };
    });
  }

  /** Turns the body until a country is in front, a little from the side. */
  face(id) {
    const { label: { normal }, convex } = this.countries[id];
    const { yaw, pitch } = this.view;
    const off = Math.atan2(normal[0], normal[2]) - 0.45 - yaw;
    this.aim = [yaw + Math.atan2(Math.sin(off), Math.cos(off)), convex ? 0.15 + 0.7 * Math.asin(normal[1]) : pitch];
  }

  tick(dt) {
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (this.aim) {
      const { view, aim: [yaw, pitch] } = this;
      const by = still ? 1 : Math.min(1, 5 * dt);
      const off = [yaw - view.yaw, pitch - view.pitch];
      view.yaw += by * off[0];
      view.pitch += by * off[1];
      if (Math.hypot(...off) < 0.005) this.aim = null;
      if (this.part) view.dirty = true;
    }
    if (this.part === this.goal) return;
    const by = still ? 1 : dt / SECONDS;
    this.part = this.goal > this.part ? Math.min(1, this.part + by) : Math.max(0, this.part - by);
    this.view.dirty = true;
  }

  /** How far the picture is from flat (0) to solid (1). */
  get bent() {
    return this.part * this.part * (3 - 2 * this.part);
  }

  /** Pixel and depth of a place. */
  pixel({ flat, point }, shift = [0, 0]) {
    const { view, bent } = this;
    const [x, y] = [view.width / 2 + (flat[0] + shift[0]) * view.scale, view.height / 2 - (flat[1] + shift[1]) * view.scale];
    if (!bent) return [x, y, 0];
    const [a, b, depth] = view.project(point);
    return [x + (a - x) * bent, y + (b - y) * bent, depth * bent];
  }

  /** Whether a place faces the eye. `least` = 1 is straight. */
  seen({ point, normal }, least = 0) {
    return this.bent < 0.5 || dot(normal, normalize(sub(this.eye, point))) > least;
  }

  /** Paints all countries. `colorOf(id)` gives the colors, `labelOf(id)` draws at a pixel, and `marked` gets a thick border. */
  draw({ colorOf, labelOf, marked = null, graph = false }) {
    const { view, bent } = this;
    view.clear();
    this.eye = view.fromView([0, 0, view.far]);
    const paint = this.countries.map(({ id }) => colorOf(id));
    for (const country of this.countries) (bent ? this.solid : this.sheet).call(this, country, paint[country.id]);
    const line = mix(colors.ink, colors.stage, 0.1);
    for (const { id, edge, roads, label, convex } of this.countries) {
      // On a donut, a nearer part can cover lines and letters. Elsewhere, what faces the eye is free.
      const lift = convex || !bent ? 100 : 0;
      this.path([...edge, edge[0]], id === marked ? colors.ink : line, id === marked ? 5 : 1.5, lift + (id === marked ? 0.06 : 0.02));
      if (graph) for (const road of roads) this.path(road, colors.ink, 2.5, lift + 0.08);
      if (!this.seen(label, 0.3)) continue;
      const [x, y, depth] = this.pixel(label);
      view.push(depth + 2 * lift + 0.15, (c) => labelOf(c, id, x, y, this.size(id)));
    }
    view.flush();
  }

  /** Space for a label in pixels, about. */
  size(id) {
    const { edge, label, ring } = this.countries[id];
    const place = bentOr(this.bent, label);
    if (ring && this.bent < 0.5) return 0.3 * this.view.scale;
    return this.view.scale * Math.min(...edge.map((e) => Math.hypot(...bentOr(this.bent, e).map((v, i) => v - place[i]))));
  }

  path(spots, color, width, lift) {
    for (let i = 1; i < spots.length; i++) {
      const [a, b] = [spots[i - 1], spots[i]];
      if (!this.seen(a) && !this.seen(b)) continue;
      const [p, q] = [this.pixel(a), this.pixel(b)];
      this.view.push((p[2] + q[2]) / 2 + lift, (c) => {
        c.beginPath();
        c.moveTo(p[0], p[1]);
        c.lineTo(q[0], q[1]);
        c.strokeStyle = color;
        c.lineWidth = width;
        c.lineCap = "round";
        c.stroke();
      });
    }
  }

  /** A country on the flat map, and copies of it if the map goes on at the other side. */
  sheet({ edge, ring }, color) {
    const { view } = this;
    for (const [i, shift] of [[0, 0], ...this.copies].entries()) {
      const points = edge.map((spot) => this.pixel(spot, shift));
      view.push(i ? 0 : 1, (c) => {
        c.beginPath();
        for (const [x, y] of points) c.lineTo(x, y);
        c.closePath();
        if (ring) {
          c.moveTo(view.width / 2 + ring * view.scale, view.height / 2);
          c.arc(view.width / 2, view.height / 2, ring * view.scale, 0, 2 * Math.PI);
        }
        c.fillStyle = i ? fade(color, 0.22) : color;
        c.fill("evenodd");
        c.strokeStyle = i ? colors.stage : ring ? color : fade(colors.ink, 0.4);
        c.lineWidth = i ? 2 : 1;
        c.stroke();
      });
    }
  }

  solid({ patches, edge, even, label }, color) {
    const { view, part, bent } = this;
    const faces = part === 1 && even ? [{ spots: edge, normal: label.normal }] : patches;
    for (const { spots, normal } of faces) {
      if (part === 1 && !spots.some((spot) => this.seen({ ...spot, normal }))) continue;
      const pixels = spots.map((spot) => this.pixel(spot));
      const lit = dot(view.toView(normal), LIGHT);
      const shade = lit > 0 ? mix(color, "#ffffff", 0.2 * lit * bent) : mix(color, "#000000", -0.35 * lit * bent);
      const fill = mix(shade, "#000000", 0.16 * bent * (1 - Math.max(0, lit)));
      view.push(pixels.reduce((sum, p) => sum + p[2], 0) / pixels.length, (c) => {
        c.beginPath();
        for (const [x, y] of pixels) c.lineTo(x, y);
        c.closePath();
        c.fillStyle = c.strokeStyle = fill;
        c.lineWidth = 0.8;
        c.fill();
        c.stroke();
      });
    }
  }

  /** The country at a pixel, or null. */
  under(x, y) {
    const c = this.view.context;
    const hit = (pixels) => {
      c.beginPath();
      for (const [a, b] of pixels) c.lineTo(a, b);
      c.closePath();
      const ratio = this.view.canvas.width / this.view.width;
      return c.isPointInPath(x * ratio, y * ratio);
    };
    let best = null;
    for (const { id, patches } of this.countries) {
      for (const { spots, normal } of patches) {
        if (!spots.some((spot) => this.seen({ ...spot, normal }))) continue;
        const pixels = spots.map((spot) => this.pixel(spot));
        const depth = pixels[0][2];
        if ((!best || depth > best.depth) && hit(pixels)) best = { id, depth };
      }
    }
    return best && best.id;
  }
}

const bentOr = (bent, { flat, point }) => (bent < 0.5 ? flat : point);
