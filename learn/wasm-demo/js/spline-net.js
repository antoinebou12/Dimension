// Nets of control points, for the page about B-spline surfaces.

/** Splits a list or a typed array into groups of `size`. */
export const groups = (flat, size) =>
  Array.from({ length: Math.floor(flat.length / size) }, (_, i) => Array.from(flat.slice(size * i, size * (i + 1))));

/** The lines of a net with so many columns, first along the rows and then along the columns. */
export function netLines(points, columns) {
  const places = points.map((p) => p.slice(0, 3));
  const rows = groups(places, columns);
  return [...rows, ...rows[0].map((_, i) => rows.map((row) => row[i]))];
}
