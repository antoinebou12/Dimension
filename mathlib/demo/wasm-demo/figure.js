/**
 * Pictures and charts for the pages about matrices and numerical methods. No library: everything is
 * drawn on a canvas, sharp on every screen, in the colors of the light or dark page.
 */

// The style of everything below comes along with this file, so a page only has to import it.
const style = document.createElement("link");
style.rel = "stylesheet";
style.href = new URL("lab.css", import.meta.url).href;
document.head.append(style);

/** Creates an element: `el("p", { class: "note" }, "text", child)`. */
export function el(tag, attributes = {}, ...children) {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (name.startsWith("on")) node.addEventListener(name.slice(2), value);
    else if (value === true) node.setAttribute(name, "");
    else if (value !== false && value != null) node.setAttribute(name, value);
  }
  node.append(...children.filter((child) => child != null));
  return node;
}

/** Lines of the icons for buttons, on a grid of 20 × 20. */
const ICONS = {
  again: "M4.2 11a6 6 0 1 0 1.4-5.1M5 2.6v3.6h3.6",
  back: "M13 4.5 6.5 10l6.5 5.5zM4.5 4.5v11",
  next: "M7 4.5 13.5 10 7 15.5zM15.5 4.5v11",
  pause: "M7 4.5v11M13 4.5v11",
  play: "M6.5 4 15 10l-8.5 6z",
};

/** Shows an icon on a button. The words stay as its accessible name and tooltip. */
export function setIcon(button, name, words) {
  if (button.title === words) return button;
  button.title = words;
  button.setAttribute("aria-label", words);
  button.innerHTML = `<svg viewBox="0 0 20 20" aria-hidden="true"><path d="${ICONS[name]}"/></svg>`;
  return button;
}

/** The colors of the page. `s` holds those for series, always used in the same order. */
export function colors() {
  const style = getComputedStyle(document.documentElement);
  const get = (name) => style.getPropertyValue(name).trim();
  return {
    bg: get("--canvas-bg"),
    text: get("--text"),
    muted: get("--muted"),
    border: get("--border"),
    s: [1, 2, 3, 4, 5, 6].map((i) => get(`--c${i}`)),
  };
}

export const FONT = '"DM Sans", system-ui, sans-serif';

/**
 * A canvas that is as wide as its place. `draw(ctx, width, height, colors)` paints it in CSS pixels.
 * It runs again after `redraw()`, and when the width or the theme changes. `height` is a number or
 * a function of the width.
 */
export function figure(host, { label, height = 240, caption, draw, id, className = "" }) {
  const canvas = el("canvas", { id, role: "img", "aria-label": label, class: `lab-canvas ${className}` });
  const wrap = el("div", { class: "lab-figure" }, canvas, caption && el("div", { class: "plot-caption" }, caption));
  host.append(wrap);
  const ctx = canvas.getContext("2d");
  const size = { width: 0, height: 0 };
  let frame = 0;

  function paint() {
    frame = 0;
    const width = Math.floor(wrap.clientWidth);
    if (!width) return;
    const tall = Math.round(typeof height === "function" ? height(width) : height);
    const scale = Math.min(3, devicePixelRatio || 1);
    if (size.width !== width || size.height !== tall || canvas.width !== Math.round(width * scale)) {
      canvas.width = Math.round(width * scale);
      canvas.height = Math.round(tall * scale);
      canvas.style.height = `${tall}px`;
      Object.assign(size, { width, height: tall });
    }
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    const c = colors();
    ctx.fillStyle = c.bg;
    ctx.fillRect(0, 0, width, tall);
    ctx.font = `13px ${FONT}`;
    ctx.textBaseline = "middle";
    ctx.textAlign = "left";
    ctx.lineJoin = "round";
    draw(ctx, width, tall, c);
  }
  const redraw = () => {
    frame ||= requestAnimationFrame(paint);
  };
  new ResizeObserver(redraw).observe(wrap);
  new MutationObserver(redraw).observe(document.documentElement, { attributeFilter: ["data-theme"] });
  return { canvas, wrap, size, redraw };
}

/** Position of a pointer event on the canvas, in CSS pixels. */
export function pointerAt(canvas, event) {
  const box = canvas.getBoundingClientRect();
  return [event.clientX - box.left, event.clientY - box.top];
}

/** Rounds to a few digits, with a power of ten only for very large and very small numbers. */
export function digits(x, n = 3) {
  if (x == null || Number.isNaN(x)) return "–";
  if (x === 0) return "0";
  const size = Math.abs(x);
  if (!Number.isFinite(x)) return x > 0 ? "∞" : "−∞";
  if (size >= 1e6 || size < 1e-3) return power(x, Math.max(1, n - 1));
  return String(Number(x.toPrecision(n))).replace("-", "−");
}

/** 1.2·10⁻⁵ */
export function power(x, n = 2) {
  if (!x) return "0";
  const [front, exponent] = x.toExponential(n - 1).split("e");
  const e = Number(exponent);
  if (!e) return front.replace("-", "−");
  if (front === "1") return `10${raised(e)}`;
  return `${front.replace("-", "−")}·10${raised(e)}`;
}

const raised = (e) => [...String(e)].map((c) => (c === "-" ? "⁻" : "⁰¹²³⁴⁵⁶⁷⁸⁹"[c])).join("");

/** Time in a fitting unit, from milliseconds. */
export function time(ms) {
  if (!Number.isFinite(ms)) return "–";
  if (ms >= 1000) return `${digits(ms / 1000)} s`;
  if (ms >= 1) return `${digits(ms)} ms`;
  if (ms >= 1e-3) return `${digits(ms * 1e3)} µs`;
  return `${digits(ms * 1e6)} ns`;
}

/** Memory in a fitting unit, from bytes. */
export function memory(bytes) {
  const units = ["bytes", "KiB", "MiB", "GiB"];
  let unit = 0;
  while (bytes >= 1024 && unit < 3) {
    bytes /= 1024;
    unit += 1;
  }
  return `${unit ? digits(bytes) : bytes} ${units[unit]}`;
}

function linearTicks(lo, hi, count) {
  const raw = (hi - lo) / Math.max(1, count);
  const base = 10 ** Math.floor(Math.log10(raw || 1));
  const step = [1, 2, 5, 10].map((m) => m * base).find((v) => v >= raw * 0.999) ?? base;
  const out = [];
  for (let k = Math.ceil(lo / step - 1e-9); k * step <= hi + 1e-9 * step; k++) out.push(Number((k * step).toPrecision(12)));
  return out;
}

function logTicks(lo, hi, count) {
  const [from, to] = [Math.ceil(Math.log10(lo) - 1e-9), Math.floor(Math.log10(hi) + 1e-9)];
  const every = Math.max(1, Math.ceil((to - from + 1) / Math.max(1, count)));
  const out = [];
  for (let e = from; e <= to; e++) if ((to - e) % every === 0) out.push(10 ** e);
  return out;
}

const tickText = (v, log) => {
  if (!log) return digits(v, 6);
  const e = Math.round(Math.log10(v));
  return e >= -2 && e <= 3 ? String(10 ** e).slice(0, 6) : `10${raised(e)}`;
};

/**
 * Frame, grid and numbers of a chart. `x` and `y` are `{ range: [lo, hi], label, log, ticks, format }`.
 * Returns the functions `px` and `py` from values to pixels, and their inverse `vx` and `vy`.
 */
export function axes(ctx, c, { left, top, width, height }, x, y) {
  const log = (v) => Math.log10(Math.max(v, 1e-300));
  const map = (axis) => {
    const [lo, hi] = axis.log ? axis.range.map(log) : axis.range;
    const span = hi - lo || 1;
    return {
      to: (v) => ((axis.log ? log(v) : v) - lo) / span,
      from: (t) => (axis.log ? 10 ** (lo + t * span) : lo + t * span),
    };
  };
  const [mx, my] = [map(x), map(y)];
  const px = (v) => left + mx.to(v) * width;
  const py = (v) => top + (1 - my.to(v)) * height;
  const ticks = (axis, count) => axis.ticks?.filter((v) => v >= axis.range[0] && v <= axis.range[1]) ?? (axis.log ? logTicks : linearTicks)(...axis.range, count);
  const text = (axis, v) => (axis.format ? axis.format(v) : tickText(v, axis.log));

  ctx.save();
  ctx.lineWidth = 1;
  ctx.strokeStyle = c.border;
  ctx.fillStyle = c.muted;
  ctx.font = `12px ${FONT}`;
  ctx.textAlign = "right";
  for (const v of ticks(y, height / 38)) {
    const at = Math.round(py(v)) + 0.5;
    ctx.beginPath();
    ctx.moveTo(left, at);
    ctx.lineTo(left + width, at);
    ctx.stroke();
    ctx.fillText(text(y, v), left - 7, at);
  }
  ctx.textAlign = "center";
  for (const v of ticks(x, width / 70)) {
    const at = Math.round(px(v)) + 0.5;
    ctx.beginPath();
    ctx.moveTo(at, top + height);
    ctx.lineTo(at, top + height + 4);
    ctx.stroke();
    // The last number stays inside of the picture.
    const words = text(x, v);
    ctx.fillText(words, Math.min(at, left + width + 12 - ctx.measureText(words).width / 2), top + height + 14);
  }
  if (x.label) ctx.fillText(x.label, left + width / 2, top + height + 32);
  if (y.label) {
    ctx.save();
    ctx.translate(left - (y.space ?? 46), top + height / 2);
    ctx.rotate(-Math.PI / 2);
    ctx.fillText(y.label, 0, 0);
    ctx.restore();
  }
  ctx.restore();
  return { px, py, vx: (p) => mx.from((p - left) / width), vy: (p) => my.from(1 - (p - top) / height), left, top, width, height };
}

/** A line through points given in pixels. Points that are no number leave a gap. */
export function line(ctx, points, color, width = 2, dash = []) {
  ctx.save();
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.setLineDash(dash);
  ctx.beginPath();
  let on = false;
  for (const [x, y] of points) {
    const good = Number.isFinite(x) && Number.isFinite(y);
    if (good) on ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
    on = good;
  }
  ctx.stroke();
  ctx.restore();
}

/** A filled dot with a ring in the color of the background. */
export function dot(ctx, x, y, color, radius = 4.5, ring = null) {
  ctx.beginPath();
  ctx.arc(x, y, radius, 0, 2 * Math.PI);
  ctx.fillStyle = color;
  ctx.fill();
  if (ring) {
    ctx.lineWidth = 2;
    ctx.strokeStyle = ring;
    ctx.stroke();
  }
}

/** Text with a halo, so that lines behind it do not disturb. */
export function label(ctx, text, x, y, c, { align = "left", color = c.text, bold = false, size = 13 } = {}) {
  ctx.save();
  ctx.font = `${bold ? "600 " : ""}${size}px ${FONT}`;
  ctx.textAlign = align;
  ctx.lineWidth = 4;
  ctx.strokeStyle = c.bg;
  ctx.strokeText(text, x, y);
  ctx.fillStyle = color;
  ctx.fillText(text, x, y);
  ctx.restore();
}

/** Limits drawing to the inside of a chart. */
export function inside(ctx, { left, top, width, height }, draw) {
  ctx.save();
  ctx.beginPath();
  ctx.rect(left, top, width, height);
  ctx.clip();
  draw();
  ctx.restore();
}

/** Names with their colors. `entries` are `{ name, color, dash }`, where `color` is 1 to 6 or a CSS color. */
export function legend(host) {
  const list = el("ul", { class: "lab-legend" });
  host.append(list);
  return (entries) =>
    list.replaceChildren(...entries.map(({ name, color, dash }) =>
      el("li", {}, el("i", { class: dash ? "dashed" : "", style: `--key: ${css(color)}` }), name)));
}

const css = (color) => (typeof color === "number" ? `var(--c${color})` : color ?? "var(--muted)");

/** A table. `update(head, rows)` fills it; a cell is text or `[text, class]`. */
export function table(host, { className = "", id } = {}) {
  const body = el("table", { class: `lab-table ${className}`, id });
  host.append(el("div", { class: "lab-scroll" }, body));
  return (head, rows) =>
    body.replaceChildren(
      el("thead", {}, el("tr", {}, ...head.map((name) => el("th", { scope: "col" }, name)))),
      el("tbody", {}, ...rows.map((row) =>
        el("tr", {}, ...row.map((cell, i) => {
          const [text, className] = Array.isArray(cell) ? cell : [cell];
          return i ? el("td", { class: className }, text) : el("th", { scope: "row", class: className }, text);
        })))));
}

/**
 * Line chart with a legend, a tooltip under the pointer and all numbers as a table.
 *
 * A series is `{ name, color, points, dash, dots }`, and a point is `[x, y]` or `[x, y, low, high]`,
 * where low and high are drawn as a thin bar. `update(series, { x, y, marker })` redraws it; `x` and
 * `y` change the settings of the axes, see `axes`.
 */
export function chart(host, { label: title, id, height = 280, x, y, caption }) {
  const box = el("div", { class: "lab-chart" });
  host.append(box);
  const names = legend(box);
  const place = el("div", { class: "lab-plot" });
  box.append(place);
  const tip = el("div", { class: "lab-tip", hidden: true });
  let state = { series: [], x, y, marker: null };
  let frame = null;
  let hover = null;
  const fig = figure(place, { label: title, id, height, caption, draw });
  place.append(tip);
  const numbers = table(box.appendChild(el("details", { class: "lab-numbers" }, el("summary", {}, "Show the numbers"))));

  const text = (axis, v) => (axis.format ? axis.format(v) : digits(v));
  const allX = () => [...new Set(state.series.flatMap((s) => s.points.map((p) => p[0])))].sort((a, b) => a - b);

  function range(axis, index) {
    if (axis.range) return axis.range;
    const values = state.series.flatMap((s) => s.points.flatMap((p) => (index ? p.slice(1) : [p[0]])))
      .filter((v) => Number.isFinite(v) && (!axis.log || v > 0));
    if (!values.length) return axis.log ? [1, 10] : [0, 1];
    let [lo, hi] = [Math.min(...values), Math.max(...values)];
    if (axis.log) return index ? [lo / 1.6, hi * 1.6] : [lo, hi === lo ? lo * 10 : hi];
    if (!index) return [lo, hi === lo ? lo + 1 : hi];
    if (axis.zero !== false) lo = Math.min(0, lo);
    return [lo, hi === lo ? lo + 1 : hi + (hi - lo) * 0.06];
  }

  function draw(ctx, width, tall, c) {
    frame = null;
    if (state.wait && !allX().length) return label(ctx, state.wait, width / 2, tall / 2, c, { align: "center", size: 14 });
    const area = { left: 62, top: 12, width: width - 62 - 14, height: tall - 12 - 44 };
    const [ax, ay] = [state.x, state.y];
    frame = axes(ctx, c, area, { ...ax, range: range(ax, 0) }, { ...ay, range: range(ay, 1) });
    const color = (s) => (typeof s.color === "number" ? c.s[s.color - 1] : s.color ?? c.muted);
    inside(ctx, { ...area, left: area.left - 6, width: area.width + 12, top: area.top - 6, height: area.height + 8 }, () => {
      if (state.marker != null) line(ctx, [[frame.px(state.marker), area.top], [frame.px(state.marker), area.top + area.height]], c.muted, 1.5, [5, 4]);
      if (hover != null) line(ctx, [[frame.px(hover), area.top], [frame.px(hover), area.top + area.height]], c.muted, 1);
      for (const s of state.series) {
        const usable = s.points.filter((p) => !ay.log || p[1] > 0);
        for (const [vx, , low, high] of usable) {
          if (low != null) line(ctx, [[frame.px(vx), frame.py(low)], [frame.px(vx), frame.py(high)]], color(s), 1.5);
        }
        const at = usable.map((p) => [frame.px(p[0]), frame.py(p[1])]);
        if (!s.only) line(ctx, at, color(s), 2, s.dash ? [6, 4] : []);
        if (s.dots || s.only) at.forEach(([a, b]) => dot(ctx, a, b, color(s), 4, c.bg));
      }
    });
  }

  fig.canvas.addEventListener("pointermove", (event) => {
    if (!frame || !state.series.length) return;
    const wanted = frame.px(frame.vx(pointerAt(fig.canvas, event)[0]));
    const candidates = allX();
    if (!candidates.length) return;
    hover = candidates.reduce((a, b) => (Math.abs(frame.px(b) - wanted) < Math.abs(frame.px(a) - wanted) ? b : a));
    tip.replaceChildren(
      el("b", {}, `${state.x.label ?? "x"}: ${text(state.x, hover)}`),
      ...state.series.flatMap((s) => {
        const point = s.points.find((p) => p[0] === hover);
        return point ? [el("span", {}, el("i", { style: `--key: ${css(s.color)}` }), `${s.name}: ${text(state.y, point[1])}`)] : [];
      }));
    tip.hidden = false;
    const x0 = frame.px(hover);
    tip.style.left = `${x0 + 14 + tip.offsetWidth > fig.size.width ? Math.max(0, x0 - tip.offsetWidth - 14) : x0 + 14}px`;
    fig.redraw();
  });
  fig.canvas.addEventListener("pointerleave", () => {
    hover = null;
    tip.hidden = true;
    fig.redraw();
  });

  return {
    ...fig,
    update(series, next = {}) {
      state = { series, wait: next.wait, marker: "marker" in next ? next.marker : state.marker, x: { ...state.x, ...next.x }, y: { ...state.y, ...next.y } };
      names(series.length > 1 ? series : []);
      numbers([state.x.label ?? "x", ...series.map((s) => s.name)], allX().map((v) =>
        [text(state.x, v), ...series.map((s) => text(state.y, s.points.find((p) => p[0] === v)?.[1]))]));
      fig.redraw();
    },
  };
}

/** Horizontal bars. `update([{ name, value, color, note }])` redraws them. `format` writes the values. */
export function bars(host, { label: title, id, format = digits }) {
  const list = el("ol", { class: "lab-bars", id, "aria-label": title });
  host.append(list);
  return (rows) => {
    const top = Math.max(...rows.map((r) => r.value).filter(Number.isFinite), 0) || 1;
    list.replaceChildren(...rows.map((row) =>
      el("li", { title: row.note },
        el("span", { class: "lab-bar-name" }, row.name),
        el("span", { class: "lab-bar-track" },
          Number.isFinite(row.value) ? el("i", { style: `width: ${(100 * row.value) / top}%; --key: ${css(row.color ?? 1)}` }) : null),
        el("span", { class: "lab-bar-value" }, Number.isFinite(row.value) ? format(row.value) : row.empty ?? "–", row.note ? el("small", {}, ` ${row.note}`) : null))));
  };
}

/** Row of controls. Its methods add a control and return `{ value }`, or the element. */
export function controls(host) {
  const row = el("div", { class: "lab-controls" });
  host.append(row);
  return {
    row,
    /** Buttons of which one is active. */
    choice(name, options, value, onChange) {
      const buttons = options.map(([key, text]) =>
        el("button", { type: "button", "aria-pressed": String(key === value), onclick: () => api.set(key, true) }, text));
      const group = el("div", { class: "lab-choice", role: "group", "aria-label": name }, el("span", {}, name), ...buttons);
      row.append(group);
      const api = {
        value,
        set(key, tell = false) {
          api.value = key;
          options.forEach(([k], i) => buttons[i].setAttribute("aria-pressed", String(k === key)));
          if (tell) onChange?.(key);
        },
      };
      return api;
    },
    /** Buttons that switch series on and off, in the colors of the series. `active` is a Set of keys. */
    toggles(name, options, active, onChange) {
      const buttons = options.map(([key, text, color]) =>
        el("button", {
          type: "button",
          class: "lab-toggle",
          style: `--key: ${css(color)}`,
          "aria-pressed": String(active.has(key)),
          onclick() {
            if (!active.delete(key)) active.add(key);
            this.setAttribute("aria-pressed", String(active.has(key)));
            onChange();
          },
        }, text));
      row.append(el("div", { class: "lab-choice", role: "group", "aria-label": name }, el("span", {}, name), ...buttons));
    },
    /** A slider. `format` writes its value, `log` spreads powers of ten evenly. */
    slider(name, { min, max, step, value, format = digits, log = false }, onChange) {
      const [to, from] = log ? [Math.log10, (v) => 10 ** v] : [(v) => v, (v) => v];
      const input = el("input", { type: "range", min: to(min), max: to(max), step: step ?? (log ? 0.01 : (max - min) / 200) });
      const out = el("output", {}, format(value));
      input.value = to(value);
      const api = {
        value,
        input,
        set(v) {
          api.value = v;
          input.value = to(v);
          out.textContent = format(v);
        },
      };
      input.addEventListener("input", () => {
        api.value = from(Number(input.value));
        out.textContent = format(api.value);
        onChange?.(api.value);
      });
      row.append(el("label", { class: "lab-slider" }, el("span", {}, name), input, out));
      return api;
    },
    button(name, onclick, { primary = false, id, icon } = {}) {
      const node = el("button", { type: "button", id, class: primary ? "primary" : "", onclick }, icon ? "" : name);
      if (icon) setIcon(node, icon, name);
      row.append(node);
      return node;
    },
    /** A line of text to type in. */
    text(name, value, onChange, { size = 22 } = {}) {
      const input = el("input", { type: "text", size, value, spellcheck: "false", autocomplete: "off" });
      input.addEventListener("input", () => onChange(input.value));
      row.append(el("label", { class: "lab-text" }, el("span", {}, name), input));
      return input;
    },
  };
}

/**
 * Back, play and next for something with steps. `onChange(step)` draws a step. `interval` is the time
 * per step in seconds.
 */
export function player(host, { onChange, interval = 0.5, name = "Step" }) {
  let [count, step, timer, last] = [1, 0, 0, 0];
  let pace = interval;
  const button = (icon, words, onclick, look) => setIcon(el("button", { type: "button", class: look, onclick }), icon, words);
  const back = button("back", "Back", () => go(step - 1));
  const play = button("play", "Play", () => (timer ? stop() : start()), "primary");
  const next = button("next", "Next", () => go(step + 1));
  const input = el("input", { type: "range", min: 0, value: 0, "aria-label": name });
  const out = el("output");
  host.append(el("div", { class: "lab-player" }, back, play, next, input, out));
  input.addEventListener("input", () => go(Number(input.value)));

  function show() {
    input.max = count - 1;
    input.value = step;
    out.textContent = `${name} ${step} of ${count - 1}`;
    back.disabled = step === 0;
    next.disabled = step >= count - 1;
    setIcon(play, timer ? "pause" : "play", timer ? "Pause" : "Play");
    onChange(step);
  }
  function go(to) {
    stop();
    step = Math.max(0, Math.min(count - 1, to));
    show();
  }
  function tick(now) {
    if (!timer) return;
    const due = Math.floor((now - last) / (1000 * pace));
    if (due > 0) {
      last += due * 1000 * pace;
      step = Math.min(count - 1, step + due);
      if (step === count - 1) timer = 0;
      show();
    }
    if (timer) timer = requestAnimationFrame(tick);
  }
  function start() {
    if (step >= count - 1) step = 0;
    last = performance.now();
    timer = requestAnimationFrame(tick);
    show();
  }
  function stop() {
    cancelAnimationFrame(timer);
    timer = 0;
    setIcon(play, "play", "Play");
  }
  return {
    /** Sets the number of steps and starts at `at`. `seconds` is the time for all of them. */
    reset(steps, { at = 0, run = false, seconds } = {}) {
      stop();
      count = steps;
      step = Math.min(at, steps - 1);
      pace = seconds ? seconds / Math.max(1, steps - 1) : interval;
      show();
      if (run && !matchMedia("(prefers-reduced-motion: reduce)").matches) start();
    },
    go,
    stop,
    get step() {
      return step;
    },
  };
}

/** Calls `start` once, when the element comes into view for the first time. */
export function whenSeen(node, start) {
  const observer = new IntersectionObserver((entries) => {
    if (!entries.some((entry) => entry.isIntersecting)) return;
    observer.disconnect();
    start();
  }, { rootMargin: "80px" });
  observer.observe(node);
}
