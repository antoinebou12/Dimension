// What the pages about lightning share: how a bolt looks.

/** Numbers of each piece: place, the piece before it, and how many pieces it feeds. */
const SIZE = 5;

/**
 * Draws a bolt. `flat` has the pieces from Rust, `place(x, y, z)` gives a point for the view, and `flash`
 * goes from 1 at the hit to 0. `way` are the pieces that carry the current.
 */
export function drawBolt(view, flat, place, { flash = 0, way = [], faint = 1 } = {}) {
  const count = flat.length / SIZE;
  const points = Array.from({ length: count }, (_, i) => view.project(place(flat[SIZE * i], flat[SIZE * i + 1], flat[SIZE * i + 2])));
  const thin = [new Path2D(), new Path2D(), new Path2D()];
  for (let i = 1; i < count; i++) {
    const feeds = flat[SIZE * i + 4];
    const [a, b] = [points[flat[SIZE * i + 3]], points[i]];
    const path = thin[feeds > 60 ? 2 : feeds > 8 ? 1 : 0];
    path.moveTo(a[0], a[1]);
    path.lineTo(b[0], b[1]);
  }
  view.push(0, (c) => {
    c.save();
    c.lineCap = c.lineJoin = "round";
    c.globalCompositeOperation = "lighter";
    thin.forEach((path, k) => {
      for (const [wide, alpha] of [[7, 0.07], [1, 0.5 + 0.2 * k]]) {
        c.strokeStyle = `rgba(150, 165, 255, ${alpha * faint})`;
        c.lineWidth = wide * (0.8 + 0.5 * k);
        c.stroke(path);
      }
    });
    if (flash > 0.01 && way.length) {
      const main = new Path2D();
      way.forEach((i, k) => (k ? main.lineTo(points[i][0], points[i][1]) : main.moveTo(points[i][0], points[i][1])));
      for (const [wide, color, alpha] of [[26, "130, 140, 255", 0.12], [11, "170, 180, 255", 0.3], [3.4, "255, 255, 255", 1]]) {
        c.strokeStyle = `rgba(${color}, ${alpha * flash})`;
        c.lineWidth = wide;
        c.stroke(main);
      }
    }
    c.restore();
  });
}

/** The night sky behind everything, brighter during a flash. */
export function drawNight(view, flash = 0) {
  view.push(-1e6, (c) => {
    const sky = c.createLinearGradient(0, 0, 0, view.height);
    const tone = (r, g, b) => `rgb(${r + 40 * flash}, ${g + 42 * flash}, ${b + 70 * flash})`;
    sky.addColorStop(0, tone(24, 26, 44));
    sky.addColorStop(0.25, tone(13, 15, 30));
    sky.addColorStop(1, tone(19, 23, 40));
    c.fillStyle = sky;
    c.fillRect(0, 0, view.width, view.height);
  });
}
