// A small landscape of triangles, drawn in one picture with what lies on it.

import { colors, mix } from "./view.js";
import { cross, normalize, sub } from "./math.js";

export class Hills {
  /** `heightOf(x, z)` gives the height in meters around the middle. */
  constructor(columns, rows, spacing, heightOf) {
    Object.assign(this, { columns, rows, spacing });
    const [wide, deep] = [(columns - 1) * spacing, (rows - 1) * spacing];
    this.points = Array.from({ length: columns * rows }, (_, k) => {
      const [x, z] = [(k % columns) * spacing - wide / 2, Math.floor(k / columns) * spacing - deep / 2];
      return [x, heightOf(x, z), z];
    });
    this.triangles = [];
    for (let j = 0; j + 1 < rows; j++) {
      for (let i = 0; i + 1 < columns; i++) {
        const a = j * columns + i;
        this.triangles.push([a, a + columns, a + 1], [a + 1, a + columns, a + columns + 1]);
      }
    }
    this.normals = this.triangles.map((t) => {
      const [a, b, c] = t.map((k) => this.points[k]);
      return normalize(cross(sub(b, a), sub(c, a)));
    });
  }

  /** Makes it solid ground, and returns the number of the body. */
  addTo(world) {
    const heights = Float32Array.from(this.points, (p) => p[1]);
    return world.addTerrain([0, 0, 0], [this.columns, this.rows], [this.spacing, this.spacing], heights);
  }

  /** The number of the first of the two triangles in a cell. */
  first(i, j) {
    return 2 * (j * (this.columns - 1) + i);
  }

  /** `colorOf(triangle, height, steepness)` gives the color of each triangle. */
  draw(view, colorOf) {
    this.triangles.forEach((t, k) => {
      const corners = t.map((i) => this.points[i]);
      const own = colorOf(k, (corners[0][1] + corners[1][1] + corners[2][1]) / 3, 1 - this.normals[k][1]);
      const fill = view.shade(own, this.normals[k]);
      view.polygon(corners, { fill, stroke: mix(fill, colors.stage, 0.12), width: 0.6, cull: true, lift: -0.5 * this.spacing });
    });
  }
}
