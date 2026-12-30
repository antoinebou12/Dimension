// Line and bar charts as SVG, with tooltips, a legend and the numbers as a table.

import { h, digits } from "./ui.js";

const SVG = "http://www.w3.org/2000/svg";
const MARGIN = { top: 14, right: 84, bottom: 40, left: 58 };

function s(tag, attributes, ...children) {
  const el = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(attributes)) el.setAttribute(name, value);
  el.append(...children);
  return el;
}

function ticks(lo, hi, count) {
  const raw = (hi - lo) / count;
  const base = 10 ** Math.floor(Math.log10(raw || 1));
  const step = [1, 2, 5, 10].map((m) => m * base).find((v) => v >= raw) ?? base;
  const out = [];
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + 1e-9 * step; v += step) out.push(Number(v.toFixed(12)));
  return out;
}

const power = (e) => {
  if (e >= -3 && e <= 3) return String(Number((10 ** e).toFixed(4)));
  return `10${[...String(e)].map((c) => (c === "-" ? "⁻" : "⁰¹²³⁴⁵⁶⁷⁸⁹"[c])).join("")}`;
};

/**
 * Line chart. `update({ series, marker })` redraws it; a series is
 * `{ name, color, points: [[x, y], …], quiet }`, where `quiet` series are drawn in gray.
 */
export function lineChart(root, { title, x, y, log = false, format = digits, height = 250 }) {
  const svg = s("svg", { role: "img", "aria-label": title });
  const tip = h("div", { class: "tip", hidden: true });
  const keys = h("ul", { class: "legend" });
  const table = h("table");
  root.append(
    h("figure", { class: "chart" },
      h("figcaption", {}, title),
      keys,
      h("div", { class: "plot" }, svg, tip),
      h("details", {}, h("summary", {}, "Show the numbers"), h("div", { class: "scroll" }, table))),
  );
  let state = { series: [] };
  let frame = null;

  function draw() {
    const { series, marker } = state;
    const width = svg.clientWidth || 520;
    svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
    svg.style.height = `${height}px`;
    svg.replaceChildren();
    const all = series.flatMap((line) => line.points).filter((p) => Number.isFinite(p[1]) && (!log || p[1] > 0));
    if (!all.length) return;
    const [x0, x1] = [Math.min(...all.map((p) => p[0])), Math.max(...all.map((p) => p[0]))];
    let [y0, y1] = [Math.min(...all.map((p) => p[1])), Math.max(...all.map((p) => p[1]))];
    if (log) {
      y0 = Math.floor(Math.log10(Math.max(y0, y1 * 1e-7)));
      y1 = Math.ceil(Math.log10(y1) - 1e-6);
      if (y0 >= y1) y0 = y1 - 1;
    } else {
      y0 = Math.min(0, y0);
      y1 = y1 > y0 ? y0 + (y1 - y0) * 1.08 : y0 + 1;
    }
    const px = (v) => MARGIN.left + ((v - x0) / (x1 - x0 || 1)) * (width - MARGIN.left - MARGIN.right);
    const py = (v) => {
      const t = ((log ? Math.log10(Math.max(v, 10 ** y0)) : v) - y0) / (y1 - y0);
      return height - MARGIN.bottom - t * (height - MARGIN.top - MARGIN.bottom);
    };
    const every = Math.max(1, Math.ceil((y1 - y0) / 6));
    const rows = log
      ? Array.from({ length: y1 - y0 + 1 }, (_, i) => y0 + i).filter((e) => (e - y0) % every === 0).map((e) => [10 ** e, power(e)])
      : ticks(y0, y1, 4).map((v) => [v, format(v)]);
    for (const [v, text] of rows) {
      svg.append(
        s("line", { class: "grid", x1: MARGIN.left, x2: width - MARGIN.right, y1: py(v), y2: py(v) }),
        s("text", { class: "tick", x: MARGIN.left - 8, y: py(v) + 4, "text-anchor": "end" }, text));
    }
    for (const v of ticks(x0, x1, Math.min(8, width / 80)))
      svg.append(s("text", { class: "tick", x: px(v), y: height - MARGIN.bottom + 18, "text-anchor": "middle" }, digits(v)));
    svg.append(
      s("text", { class: "axis", x: (MARGIN.left + width - MARGIN.right) / 2, y: height - 4, "text-anchor": "middle" }, x),
      s("text", { class: "axis", x: 12, y: 0, transform: `translate(0 ${height / 2}) rotate(-90 12 0)`, "text-anchor": "middle" }, y));
    if (marker != null) svg.append(s("line", { class: "marker", x1: px(marker), x2: px(marker), y1: MARGIN.top, y2: height - MARGIN.bottom }));

    const ordered = [...series].sort((a, b) => Number(!!b.quiet) - Number(!!a.quiet));
    const ends = [];
    for (const line of ordered) {
      const points = line.points.filter((p) => Number.isFinite(p[1]));
      if (!points.length) continue;
      const color = line.quiet ? "var(--muted)" : `var(--${line.color})`;
      const d = points.map((p, i) => `${i ? "L" : "M"}${px(p[0]).toFixed(1)} ${py(p[1]).toFixed(1)}`).join("");
      svg.append(s("path", { class: line.quiet ? "line quiet" : "line", d, stroke: color }));
      const last = points.at(-1);
      if (!line.quiet) {
        svg.append(s("circle", { class: "end", cx: px(last[0]), cy: py(last[1]), r: 4, fill: color }));
        // A line that comes back would run through its own name.
        if (points.every((p) => p[0] <= last[0])) ends.push([py(last[1]), px(last[0]), line.name]);
      }
    }
    ends.sort((a, b) => a[0] - b[0]);
    // Names go next to the line ends only where they do not collide; the legend always works.
    if (ends.every((e, i) => !i || e[0] - ends[i - 1][0] > 15))
      for (const [top, left, name] of ends) svg.append(s("text", { class: "name", x: left + 9, y: top + 4 }, name));

    keys.replaceChildren(...(series.length > 1 ? series.map((line) =>
      h("li", {}, h("i", { style: `background: ${line.quiet ? "var(--muted)" : `var(--${line.color})`}` }), line.name)) : []));
    table.replaceChildren(
      h("thead", {}, h("tr", {}, h("th", {}, x), ...series.map((line) => h("th", {}, line.name)))),
      h("tbody", {}, ...columns(series).map((v) =>
        h("tr", {}, h("td", {}, digits(v)), ...series.map((line) => h("td", {}, format(valueAt(line, v))))))));

    svg.onpointermove = (e) => {
      const box = svg.getBoundingClientRect();
      const wanted = x0 + ((e.clientX - box.left - MARGIN.left) / (width - MARGIN.left - MARGIN.right)) * (x1 - x0);
      const v = columns(series).reduce((a, b) => (Math.abs(b - wanted) < Math.abs(a - wanted) ? b : a), x0);
      svg.querySelector(".cross")?.remove();
      svg.append(s("line", { class: "cross", x1: px(v), x2: px(v), y1: MARGIN.top, y2: height - MARGIN.bottom }));
      tip.replaceChildren(h("b", {}, `${x}: ${digits(v)}`), ...series.map((line) =>
        h("span", {}, h("i", { style: `background: ${line.quiet ? "var(--muted)" : `var(--${line.color})`}` }), `${line.name} `, h("em", {}, format(valueAt(line, v))))));
      tip.hidden = false;
      tip.style.left = `${Math.min(px(v) + 12, width - tip.offsetWidth - 4)}px`;
    };
    svg.onpointerleave = () => {
      tip.hidden = true;
      svg.querySelector(".cross")?.remove();
    };
  }

  const schedule = () => {
    frame ??= requestAnimationFrame(() => {
      frame = null;
      draw();
    });
  };
  new ResizeObserver(schedule).observe(root);
  return {
    update(next) {
      state = { ...state, ...next };
      schedule();
    },
  };
}

const columns = (series) => [...new Set(series.flatMap((line) => line.points.map((p) => p[0])))].sort((a, b) => a - b);
const valueAt = (line, x) => line.points.find((p) => p[0] === x)?.[1] ?? NaN;

/**
 * Horizontal bars from a zero line. `update([{ name, value, color, active }])` redraws them. `max` is
 * the least value that the whole width stands for.
 */
export function barChart(root, { title, format = digits, onSelect }) {
  const list = h("ol", { class: "bars" });
  root.append(h("figure", { class: "chart" }, h("figcaption", {}, title), list));
  return {
    update(rows, { max = 0 } = {}) {
      const lo = Math.min(0, ...rows.map((r) => r.value).filter(Number.isFinite));
      const hi = Math.max(max, ...rows.map((r) => r.value).filter(Number.isFinite));
      const at = (v) => (100 * (v - lo)) / (hi - lo || 1);
      list.replaceChildren(...rows.map((row, i) => {
        const [from, to] = [at(Math.min(0, row.value)), at(Math.max(0, row.value))];
        const bar = Number.isFinite(row.value)
          ? h("i", { class: row.value < 0 ? "left" : "right", style: `left: ${from}%; width: ${to - from}%; background: var(--${row.color ?? "s1"})` })
          : "";
        const content = [
          h("span", { class: "bar-name" }, row.name),
          h("span", { class: "bar-track" }, h("u", { style: `left: ${at(0)}%` }), bar),
          h("span", { class: "bar-value" }, Number.isFinite(row.value) ? format(row.value) : row.empty ?? "–"),
        ];
        const attributes = { class: "bar-row", "aria-current": row.active ? "true" : null };
        return h("li", {}, onSelect
          ? h("button", { type: "button", ...attributes, onclick: () => onSelect(i) }, ...content)
          : h("div", attributes, ...content));
      }));
    },
  };
}
