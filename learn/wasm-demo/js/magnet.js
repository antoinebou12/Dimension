// How a magnet looks from above: a rod with round ends, a red north half and a blue south half.

import { colors } from "./view.js";

/**
 * Draws a magnet on a flat `View`.
 *
 * @param turn direction of the north pole in radians, counted from x to y
 * @param half distance from the middle to the start of the round end, 0 for a round magnet
 */
export function drawMagnet(view, [x, y], turn, radius, half, { held = false } = {}) {
  const [px, py, , k] = view.project([x, y, 0]);
  const [r, end] = [radius * k, (half + radius) * k];
  view.push(0, (c) => {
    c.save();
    c.translate(px, py);
    c.rotate(-turn);
    c.beginPath();
    c.roundRect(-end, -r, 2 * end, 2 * r, r);
    c.save();
    c.clip();
    c.fillStyle = colors.high;
    c.fillRect(-end, -r, end, 2 * r);
    c.fillStyle = colors.low;
    c.fillRect(0, -r, end, 2 * r);
    c.restore();
    c.strokeStyle = held ? colors.ink : colors.stage;
    c.lineWidth = held ? 2.5 : 1;
    c.stroke();
    if (r > 5) {
      c.font = `600 ${Math.min(13, 1.5 * r)}px system-ui, sans-serif`;
      c.fillStyle = "#ffffff";
      c.textAlign = "center";
      c.textBaseline = "middle";
      for (const [at, name] of [[0.55 * end, "N"], [-0.55 * end, "S"]]) {
        c.save();
        c.translate(at, 0);
        c.rotate(turn);
        if (half) c.fillText(name, 0, 1);
        c.restore();
      }
      c.textBaseline = "alphabetic";
    }
    c.restore();
  });
}
