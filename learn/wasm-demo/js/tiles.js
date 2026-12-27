// Draws the tiles for the page about wave function collapse. What a tile shows follows from the
// labels of its edges, so two tiles that fit always continue each other's picture.

/** Name on the page, and the number of levels for the landscapes. */
export const SETS = {
  roads: { name: "Roads" },
  rivers: { name: "Roads and rivers" },
  village: { name: "Village" },
  coast: { name: "Coast", levels: 2 },
  land: { name: "Land", levels: 5 },
};

const GRASS = "#8fbf6b";
const TUFT = "#76a856";
const ROAD = "#e9dfc6";
const ROAD_EDGE = "#b9a985";
const WATER = "#4d9fd6";
const WATER_EDGE = "#d9cf9d";
const [ROOF, ROOF_DARK, WALL] = ["#c8553d", "#a8412d", "#7a2f21"];
const PLANKS = "#a9814f";
/** Deep water, water, sand, grass and forest. The coast only uses the second and the fourth. */
const LEVELS = ["#2f7cb8", "#5fb0dd", "#ecdca2", "#93c36c", "#4f8a4a"];

/** The middle of each edge: right, below, left, above. */
const ENDS = [[1, 0.5], [0.5, 1], [0, 0.5], [0.5, 0]];

/** A road or river between the edges with this label. Bends are round, and the rest meets in the middle. */
function way(c, edges, label, width, color, more = 0) {
  const ends = ENDS.filter((_, side) => edges[side] === label);
  if (!ends.length) return;
  c.beginPath();
  if (ends.length === 2) {
    c.moveTo(...ends[0]);
    c.quadraticCurveTo(0.5, 0.5, ...ends[1]);
  } else {
    for (const end of ends) {
      c.moveTo(...end);
      c.lineTo(0.5, 0.5);
    }
  }
  c.lineCap = "butt";
  c.lineJoin = "round";
  c.strokeStyle = color;
  c.lineWidth = width + more;
  c.stroke();
  if (ends.length > 2) {
    c.beginPath();
    c.arc(0.5, 0.5, (width + more) / 2, 0, 7);
    c.fillStyle = color;
    c.fill();
  }
}

/** A quarter of a house from above. The labels 3 to 6 are the seams inside of the house. */
function house(c, edges) {
  const inside = edges.map((label) => label >= 3);
  const gap = 0.16;
  const [x1, y1] = [inside[0] ? 1 : 1 - gap, inside[1] ? 1 : 1 - gap];
  const [x0, y0] = [inside[2] ? 0 : gap, inside[3] ? 0 : gap];
  c.fillStyle = "#6f9c50";
  c.fillRect(x0, y0, x1 - x0 + (inside[0] ? 0 : 0.07), y1 - y0 + (inside[1] ? 0 : 0.07));
  // The ridge runs along the seam between the upper and the lower half.
  c.fillStyle = inside[1] ? ROOF : ROOF_DARK;
  c.fillRect(x0, y0, x1 - x0, y1 - y0);
  c.strokeStyle = WALL;
  c.lineWidth = 0.05;
  c.beginPath();
  const corners = [[x1, y0, x1, y1], [x0, y1, x1, y1], [x0, y0, x0, y1], [x0, y0, x1, y0]];
  corners.forEach(([ax, ay, bx, by], side) => {
    if (inside[side] && (side === 0 || side === 2)) return;
    c.moveTo(ax, ay);
    c.lineTo(bx, by);
  });
  c.stroke();
}

function drawLabels(c, edges) {
  c.fillStyle = GRASS;
  c.fillRect(-0.01, -0.01, 1.02, 1.02);
  if (edges.every((label) => label === 0)) {
    c.strokeStyle = TUFT;
    c.lineWidth = 0.05;
    c.lineCap = "round";
    c.beginPath();
    for (const [x, y] of [[0.3, 0.35], [0.68, 0.62], [0.36, 0.78]]) {
      c.moveTo(x - 0.07, y - 0.1);
      c.lineTo(x, y);
      c.lineTo(x + 0.07, y - 0.1);
    }
    c.stroke();
  }
  way(c, edges, 2, 0.34, WATER_EDGE, 0.1);
  way(c, edges, 2, 0.34, WATER);
  const bridge = edges.includes(1) && edges.includes(2);
  way(c, edges, 1, 0.24, bridge ? PLANKS : ROAD_EDGE, 0.08);
  way(c, edges, 1, 0.24, ROAD);
  if (edges.some((label) => label >= 3)) house(c, edges);
}

/** The levels of the corners: top left, top right, bottom left, bottom right. */
export function corners(edges, levels) {
  const pair = (label) => [Math.floor(label / levels), label % levels];
  return [...pair(edges[3]), ...pair(edges[1])];
}

/** Colors by the height between the corners, so that the borders of the levels are smooth. */
function drawLand(c, edges, levels, pixels) {
  const [a, b, d, e] = corners(edges, levels);
  const image = c.createImageData(pixels, pixels);
  const shown = levels === 2 ? [1, 3] : [0, 1, 2, 3, 4];
  const colors = shown.map((k) => [1, 3, 5].map((i) => parseInt(LEVELS[k].slice(i, i + 2), 16)));
  const sand = [1, 3, 5].map((i) => parseInt(LEVELS[2].slice(i, i + 2), 16));
  for (let i = 0; i < pixels * pixels; i++) {
    const [x, y] = [((i % pixels) + 0.5) / pixels, (Math.floor(i / pixels) + 0.5) / pixels];
    const height = (a * (1 - x) + b * x) * (1 - y) + (d * (1 - x) + e * x) * y;
    // The coast has a thin beach between its two levels.
    const beach = levels === 2 && Math.abs(height - 0.5) < 0.09;
    image.data.set(beach ? sand : colors[Math.min(levels - 1, Math.floor(height + 0.5))], 4 * i);
    image.data[4 * i + 3] = 255;
  }
  c.putImageData(image, 0, 0);
}

/** All tiles of a set as pictures. */
export class TileSheet {
  constructor(tileEdges, set, pixels = 48) {
    const flat = Array.from(tileEdges(set));
    this.levels = SETS[set].levels;
    this.edges = Array.from({ length: flat.length / 4 }, (_, i) => flat.slice(4 * i, 4 * i + 4));
    this.pictures = this.edges.map((edges) => {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = pixels;
      const c = canvas.getContext("2d");
      if (this.levels) {
        drawLand(c, edges, this.levels, pixels);
      } else {
        c.scale(pixels, pixels);
        drawLabels(c, edges);
      }
      return canvas;
    });
  }

  draw(c, tile, x, y, size) {
    c.imageSmoothingEnabled = true;
    c.drawImage(this.pictures[tile], x, y, size, size);
  }

  /** What a tile shows, in words. */
  describe(tile) {
    const edges = this.edges[tile];
    if (this.levels) {
      const names = corners(edges, this.levels).map((level) => (level ? "land" : "water"));
      const places = ["top left", "top right", "bottom left", "bottom right"];
      const land = places.filter((_, i) => names[i] === "land");
      if (land.length === 4) return "only land";
      return land.length ? `land ${land.join(", ")}` : "only water";
    }
    if (edges.some((label) => label >= 3)) {
      return `house, ${edges[1] >= 3 ? "upper" : "lower"} ${edges[0] >= 3 ? "left" : "right"} part`;
    }
    const sides = ["right", "below", "left", "above"];
    const list = (label, name) => {
      const at = sides.filter((_, side) => edges[side] === label);
      return at.length ? [`${name} ${at.join(", ")}`] : [];
    };
    return [...list(1, "road"), ...list(2, "river")].join(", ") || "only grass";
  }
}
