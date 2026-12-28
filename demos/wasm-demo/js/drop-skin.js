// Many small balls in one mesh, which `Solids` draws in one go.

const GOLDEN = (1 + Math.sqrt(5)) / 2;
/** The corners and triangles of an icosahedron, which looks round enough for a few pixels. */
const CORNERS = [
  [-1, GOLDEN, 0], [1, GOLDEN, 0], [-1, -GOLDEN, 0], [1, -GOLDEN, 0],
  [0, -1, GOLDEN], [0, 1, GOLDEN], [0, -1, -GOLDEN], [0, 1, -GOLDEN],
  [GOLDEN, 0, -1], [GOLDEN, 0, 1], [-GOLDEN, 0, -1], [-GOLDEN, 0, 1],
].map((p) => p.map((x) => x / Math.hypot(1, GOLDEN)));
const TRIANGLES = [
  0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8,
  3, 9, 4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1,
];
const SIZE = 7 * TRIANGLES.length;

/** Drops of the same size. Their number may change in every picture. */
export class DropSkin {
  constructor(radius) {
    this.radius = radius;
    this.lines = new Float32Array(0);
    this.store = new Float32Array(0);
    this.move(new Float32Array(0));
  }

  /** Takes over the places of all drops, three numbers for each. */
  move(places) {
    const count = places.length / 3;
    if (this.store.length < count * SIZE) this.grow(2 * count);
    const { store } = this;
    for (let i = 0; i < count; i++) {
      const [x, y, z] = [places[3 * i], places[3 * i + 1], places[3 * i + 2]];
      for (let k = 0; k < TRIANGLES.length; k++) {
        const to = i * SIZE + 7 * k;
        const corner = CORNERS[TRIANGLES[k]];
        store[to] = x + this.radius * corner[0];
        store[to + 1] = y + this.radius * corner[1];
        store[to + 2] = z + this.radius * corner[2];
      }
    }
    this.places = places;
    this.faces = store.subarray(0, count * SIZE);
    this.moved = true;
  }

  /** The normals stay the same, so they are written only once. */
  grow(count) {
    this.store = new Float32Array(count * SIZE);
    for (let i = 0; i < count; i++) {
      TRIANGLES.forEach((v, k) => this.store.set(CORNERS[v], i * SIZE + 7 * k + 3));
    }
  }

  // Only needed without WebGL.
  get cuts() {
    return [];
  }

  get triangles() {
    return Array.from({ length: this.places.length / 3 }, (_, i) => TRIANGLES.map((v) => v + 12 * i)).flat();
  }

  get points() {
    const all = Array.from({ length: this.places.length / 3 }, (_, i) => this.places.subarray(3 * i, 3 * i + 3));
    return all.flatMap((p) => CORNERS.map((c) => c.map((x, k) => p[k] + this.radius * x)));
  }
}
