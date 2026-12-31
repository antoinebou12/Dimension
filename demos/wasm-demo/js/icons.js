// Line icons for buttons. The words stay as the accessible name and the tooltip.

const SVG = "http://www.w3.org/2000/svg";
/** Lines on a grid of 20 × 20. */
const LINES = {
  join: "M9 13.7a4.8 4.8 0 1 1 2-9M11 4.7a4.8 4.8 0 1 1-2 9",
  overlap: "M10 4.9a6 6 0 0 1 0 10.2 6 6 0 0 1 0-10.2M8.6 4.4a5.6 5.6 0 1 0 0 11.2M11.4 4.4a5.6 5.6 0 1 1 0 11.2",
  repeat: "M3 4h3.4v3.4H3zM8.3 4h3.4v3.4H8.3zM13.6 4H17v3.4h-3.4zM3 12.6h3.4V16H3zM8.3 12.6h3.4V16H8.3zM13.6 12.6H17V16h-3.4z",
  shell: "M10 3a7 7 0 1 0 .1 0M10 7a3 3 0 1 0 .1 0",
  subtract: "M11.5 4.2a6 6 0 1 0 4.3 8.2 5 5 0 0 1-4.3-8.2z",
  add: "M10 4v12M4 10h12",
  boot: "M4.5 2.5h5.2v7.2c0 1.3 1 1.8 2.7 2.2 2.6.6 3.6 1.4 3.6 3.1v2H4.5zM4.5 14.6h11.4M4.5 5.2h5.2",
  bezier: "M4 15C5 2 15 18 16 5M4 15v.1M16 5v.1",
  axe: "M3.5 17 12 7.6M8.6 5.4c2.2-2.6 5.4-3.2 8-2.2.6 3-.4 6.2-3.2 8z",
  torch: "M10.4 2.4c.6 3.2 4.6 4.8 4.6 9.2a5 5 0 0 1-10 0c0-2 .9-3.4 2.2-4.6.2 1.5.8 2.3 1.7 2.7-.4-2.9.1-5.5 1.5-7.3zM8.2 14.2a1.9 1.9 0 0 0 3.6 0c0-1.3-1-1.9-1.7-3-.8 1.1-1.9 1.7-1.9 3z",
  box: "M10 2.8 16.3 6.3v7.4L10 17.2l-6.3-3.5V6.3zM3.7 6.3 10 9.8l6.3-3.5M10 9.8v7.4",
  capsule: "M10 2.5a3.8 3.8 0 0 1 3.8 3.8v7.4a3.8 3.8 0 0 1-7.6 0V6.3A3.8 3.8 0 0 1 10 2.5zM6.2 7c0 1 1.7 1.8 3.8 1.8S13.8 8 13.8 7",
  cone: "M10 2.8 4 14.2c0 1.5 2.7 2.7 6 2.7s6-1.2 6-2.7zM4 14.2c0-1.4 2.7-2.6 6-2.6s6 1.2 6 2.6",
  corners: "M10 2.3a.7.7 0 1 0 .1 0M16.3 5.6a.7.7 0 1 0 .1 0M3.7 5.6a.7.7 0 1 0 .1 0M10 9.1a.7.7 0 1 0 .1 0M16.3 13a.7.7 0 1 0 .1 0M3.7 13a.7.7 0 1 0 .1 0M10 16.3a.7.7 0 1 0 .1 0",
  cylinder: "M4.5 5.5C4.5 4 7 2.9 10 2.9s5.5 1.1 5.5 2.6S13 8.1 10 8.1 4.5 7 4.5 5.5zM4.5 5.5v9c0 1.5 2.5 2.6 5.5 2.6s5.5-1.1 5.5-2.6v-9",
  directions: "M3 15c3.5-4.5 10.5-4.5 14 0M10 11.4V3.5M7.8 5.7 10 3.5l2.2 2.2M5.6 12.6 3 7.5M14.4 12.6 17 7.5",
  folder: "M2.8 5h5l1.6 2h7.8v9H2.8zM10 9v4.6M7.7 11.3h4.6",
  hermite: "M4 14C5 4 15 4 16 14M4 14l1-5M16 14l-1-5M4 14v.1M16 14v.1",
  hills: "M2 16l5.4-8.6 3.4 5.2 2-2.8L18 16zM14.3 4a1.6 1.6 0 1 0 .1 0",
  home: "M3 9.7 10 3.5l7 6.2M5.2 8v8.3h9.6V8M8.3 16v-4.4h3.4V16",
  jelly: "M4.6 7.2C4.6 5 6.6 4 10 4s5.4 1 5.4 3.2l1 7c.3 1.9-.9 2.5-2.7 2.1-2.4-.5-5-.5-7.4 0-1.8.4-3-.2-2.7-2.1zM7.8 9v.1M12.2 9v.1M8.2 12.2c1 .8 2.6.8 3.6 0",
  lamp: "M7.6 13.6a5.4 5.4 0 1 1 4.8 0v1.2H7.6zM8.2 17.4h3.6",
  limits: "M10 17 3.5 5.6M10 17l6.5-11.4M3.5 5.6C3.5 4.2 6.4 3 10 3s6.5 1.2 6.5 2.6S13.6 8.2 10 8.2 3.5 7 3.5 5.6z",
  line: "M4 15.5 16 4.5M4 15.5v.1M16 4.5v.1",
  move: "M10 2.5v15M2.5 10h15M7.8 4.7 10 2.5l2.2 2.2M7.8 15.3l2.2 2.2 2.2-2.2M4.7 7.8 2.5 10l2.2 2.2M15.3 7.8l2.2 2.2-2.2 2.2",
  pawn: "M10 2.8a2.7 2.7 0 1 0 .1 0M7 8.3h6M8.4 8.3c0 3.7-1.3 5.2-2.9 6.7h9c-1.6-1.5-2.9-3-2.9-6.7M4.5 17.3h11",
  resize: "M11 3.5h5.5V9M16.5 3.5 10.2 9.8M3.5 9.5h7v7h-7z",
  ring: "M10 5.3c4 0 7.2 2.1 7.2 4.7S14 14.7 10 14.7 2.8 12.6 2.8 10 6 5.3 10 5.3zM10 8.5c1.7 0 3 .6 3 1.4s-1.3 1.4-3 1.4-3-.6-3-1.4 1.3-1.4 3-1.4z",
  rounded: "M6.8 3.5h6.4a3.3 3.3 0 0 1 3.3 3.3v6.4a3.3 3.3 0 0 1-3.3 3.3H6.8a3.3 3.3 0 0 1-3.3-3.3V6.8a3.3 3.3 0 0 1 3.3-3.3z",
  shine: "M10 3.3a6.7 6.7 0 1 0 .1 0M6.3 8.8c.5-1.5 1.4-2.4 2.9-2.9",
  sphere: "M10 3.3a6.7 6.7 0 1 0 .1 0M3.3 10c0 1.5 3 2.6 6.7 2.6s6.7-1.1 6.7-2.6",
  spline: "M3 13.5c2.4-7 4.7-6.4 7-3.5s4.6 3.5 7-3.5M3 6.5v.1M17 13.5v.1",
  sunset: "M5.2 12a4.8 4.8 0 0 1 9.6 0M2 12h16M5 15.6h10M10 3v1.8M3.8 5.8l1.3 1.3M16.2 5.8l-1.3 1.3",
  target: "M10 4.6a5.4 5.4 0 1 0 .1 0M10 2v4.5M10 13.5V18M2 10h4.5M13.5 10H18",
  tetrahedron: "M10 3 3.3 14l7.4 3 6-5zM10 3l.7 14",
  trash: "M4 5.5h12M8 5.5V3.4h4v2.1M5.6 5.5l.8 11.1h7.2l.8-11.1M8.6 8.6v5M11.4 8.6v5",
  triangles: "M10 2.8 17.3 16H2.7zM6.4 9.4h7.2L10 16z",
  vase: "M7.4 2.6h5.2M8.2 2.6c0 3-3.7 4.4-3.7 8.3 0 3 1.6 5.2 3 6.6h5c1.4-1.4 3-3.6 3-6.6 0-3.9-3.7-5.3-3.7-8.3",
  water: "M10 2.6c3.3 4.1 5 6.5 5 9a5 5 0 0 1-10 0c0-2.5 1.7-4.9 5-9zM7.6 12.2a2.5 2.5 0 0 0 2.2 2.2",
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
  "arrow-down": "M10 4v12M5.5 11.5 10 16l4.5-4.5",
  "arrow-left": "M16 10H4M8.5 5.5 4 10l4.5 4.5",
  "arrow-right": "M4 10h12M11.5 5.5 16 10l-4.5 4.5",
  "arrow-up": "M10 16V4M5.5 8.5 10 4l4.5 4.5",
  brake: "M6.5 3h7l3.5 3.5v7L13.5 17h-7L3 13.5v-7zM7 10h6",
  leap: "M4 16.5h12M10 13V4M6 8l4-4 4 4",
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

/** Gives every button with `data-tool="name"` its icon. Its text stays as the name and the tooltip. */
export function drawIcons(root = document) {
  for (const button of root.querySelectorAll("[data-tool]")) {
    const label = button.textContent.trim();
    button.title = label;
    button.setAttribute("aria-label", label);
    button.replaceChildren(icon(button.dataset.tool));
  }
}

/** A button with an icon in a row of `controls`. */
export function iconButton(bar, name, label, onClick) {
  const button = bar.button(icon(name), onClick);
  button.title = label;
  button.setAttribute("aria-label", label);
  return button;
}
