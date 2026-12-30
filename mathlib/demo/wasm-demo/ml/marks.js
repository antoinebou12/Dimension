// Marks for points: filled, hollow, crosses, and the area that a group of circles covers.

import { colors } from "../../demos/js/view.js";

/** A dot with a ring in the color of the background, or an empty one. */
export function spot(view, place, color, { radius = 5, hollow = false, chosen = false, lift = 20 } = {}) {
  const [x, y, z] = view.project(place);
  const draw = () => view.push(z + lift, (c) => {
    const circle = (r, fill) => {
      c.beginPath();
      c.arc(x, y, r, 0, 7);
      c.fillStyle = fill;
      c.fill();
    };
    if (chosen) circle(radius + 4.5, colors.ink);
    circle(radius + (chosen ? 2.5 : 1.5), colors.stage);
    circle(radius, color);
    if (hollow) circle(radius - 2.2, colors.stage);
  });
  // On a landscape, things behind a hill are faint.
  if (view.dim) view.dim(place, draw);
  else draw();
}

export function cross(view, place, color, { size = 4, lift = 20 } = {}) {
  const [x, y, z] = view.project(place);
  view.push(z + lift, (c) => {
    c.beginPath();
    c.moveTo(x - size, y - size);
    c.lineTo(x + size, y + size);
    c.moveTo(x - size, y + size);
    c.lineTo(x + size, y - size);
    c.lineCap = "round";
    for (const [style, width] of [[colors.stage, 5.5], [color, 2]]) {
      c.strokeStyle = style;
      c.lineWidth = width;
      c.stroke();
    }
  });
}

/** For each `[color, middles]`, the area that the circles around all middles cover together. */
export function fields(view, groups, radius, { alpha = 0.17, lift = -100 } = {}) {
  view.push(lift, (c) => {
    const sheet = (view.sheetCanvas ??= document.createElement("canvas"));
    const ratio = view.canvas.width / view.width;
    [sheet.width, sheet.height] = [view.canvas.width, view.canvas.height];
    const s = sheet.getContext("2d");
    s.scale(ratio, ratio);
    for (const [color, middles] of groups) {
      s.clearRect(0, 0, view.width, view.height);
      s.fillStyle = color;
      s.beginPath();
      for (const p of middles) {
        const [x, y, , k] = view.project([...p, 0]);
        s.moveTo(x + radius * k, y);
        s.arc(x, y, radius * k, 0, 2 * Math.PI);
      }
      s.fill();
      c.globalAlpha = alpha;
      c.drawImage(sheet, 0, 0, view.width, view.height);
      c.globalAlpha = 1;
    }
  });
}
