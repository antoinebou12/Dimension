// Line icons for buttons. The words stay as the accessible name and the tooltip.

const SVG = "http://www.w3.org/2000/svg";
/** Lines on a grid of 20 × 20. */
const LINES = {
  again: "M4.2 11a6 6 0 1 0 1.4-5.1M5 2.6v3.6h3.6",
  back: "M13 4.5 6.5 10l6.5 5.5zM4.5 4.5v11",
  ball: "M10 4a6 6 0 1 0 .1 0M4.5 17.5h11",
  bend: "M4 3v6a3 3 0 0 0 3 3h9M12.8 8.8 16 12l-3.2 3.2",
  both: "M4 14c2-7 10-7 12 0M13 13.4l3 .8.8-3M3 6h11",
  check: "M4 10.5 8.5 15 16 5.5",
  dice: "M4.5 3.5h11a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1zM7 7v.1M13 7v.1M10 10v.1M7 13v.1M13 13v.1",
  drop: "M10 2v7M6.8 6.2 10 9.4l3.2-3.2M4 12.5h12v5H4z",
  exercise: "M2 10h2M16 10h2M4 6.5v7M7 4.5v11M13 4.5v11M16 6.5v7M7 10h6",
  fill: "M4.5 9.5 10 4l6 6-5.5 5.5a1.5 1.5 0 0 1-2 0l-4-4a1.5 1.5 0 0 1 0-2zM8.5 5.5 6.5 3M17.3 13.5c-1.7 2.3-1.7 3.5 0 3.5s1.7-1.2 0-3.5",
  finger: "M8 11.5V4.7a1.5 1.5 0 0 1 3 0V9l3.8 1a2 2 0 0 1 1.5 2.3l-.5 3a2 2 0 0 1-2 1.7H9.7a2 2 0 0 1-1.6-.8L4.6 12c.9-1.1 2.2-.9 3.4.6",
  flat: "M2.5 15h15M4 8.5h12M7 5.5l-3 3 3 3M13 5.5l3 3-3 3",
  hit: "M10 2v8M6.5 7 10 10.5 13.5 7M3 14.5h14M6 17.5h8",
  listen: "M3 8v4h3l4 3.5v-11L6 8zM12.8 7.5a3.6 3.6 0 0 1 0 5M15 5.3a6.8 6.8 0 0 1 0 9.4",
  next: "M7 4.5 13.5 10 7 15.5zM15.5 4.5v11",
  paint: "M16.5 3.5c-4 1.5-7 4.5-8.5 7.5l1.5 1.5c3-1.5 6-4.5 7-9M7.5 11.5c-2.5 0-3 2-3 3.5-.5 1-1.5 1.5-2 1.5 3 1 7 0 6.5-3.5",
  pause: "M7 4.5v11M13 4.5v11",
  play: "M6.5 4 15 10l-8.5 6z",
  pour: "M10 2v.1M10 5v.1M10 8v.1M2.5 17 10 11l7.5 6z",
  rake: "M3 6h14M4.5 6v8M10 6v8M15.5 6v8M10 6V2.5",
  shake: "M7 6v8M13 6v8M10 4v12M4 8.5v3M16 8.5v3",
  throw: "M13 7a4 4 0 1 0 0 .1M2 17l4.5-4.5M2 11l2.5-2.5M8 18l2.5-2.5",
  turn: "M10 4c4.5 0 8 2 8 4.5S14.5 13 10 13s-8-2-8-4.5c0-1.5 1.2-2.7 3-3.5M7.5 10.5 10 13l-2.5 2.5",
  undo: "M7.5 3.5 4 7l3.5 3.5M4 7h8a4.5 4.5 0 0 1 0 9H7",
  twist: "M3 7c3-4 11-4 14 0M17 3v4h-4M17 13c-3 4-11 4-14 0M3 17v-4h4",
  wheel: "M10 3a7 7 0 1 0 .1 0M10 8.3a1.7 1.7 0 1 0 .1 0M10 3v5.3M10 11.7V17M3 10h5.3M11.7 10H17",
};

export function icon(name) {
  const svg = document.createElementNS(SVG, "svg");
  for (const [key, value] of Object.entries({ viewBox: "0 0 20 20", width: 20, height: 20, fill: "none", stroke: "currentColor", "stroke-width": 1.8, "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" })) svg.setAttribute(key, value);
  svg.style.display = "block";
  svg.append(document.createElementNS(SVG, "path"));
  svg.firstChild.setAttribute("d", LINES[name]);
  return svg;
}

/** A button with an icon in a row of `controls`. */
export function iconButton(bar, name, label, onClick) {
  const button = bar.button(icon(name), onClick);
  button.title = label;
  button.setAttribute("aria-label", label);
  return button;
}
