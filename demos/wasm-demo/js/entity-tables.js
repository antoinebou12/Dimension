// The tables of a file in the format `dimension.ecs/v1` as a picture: one strip for each column.

import { colors, fade, mix } from "./view.js";
import { box, letters, sheet, setHeight } from "./flat.js";
import { groupColors } from "./clusters.js";
import { h } from "./ui.js";

const WIDTHS = {
  id: 26, Name: 78, Parent: 46, Transform: 98, Velocity: 84, Visible: 48, Light: 50, RigidBody: 64,
  Collider: 58, Mesh: 42, Material: 56, Tags: 50,
};
const ROW = 20;
const HEAD = 50;
const TREE = 172;
const LEAST = 0.72;
const SIZES = { "f32x2": 2, "f32x3": 3, "f32x4": 4 };

const short = (x) => (typeof x === "number" ? String(Number(x.toPrecision(3))).replace("-", "−") : String(x));

/** The numbers or words of one row in a column with fields. */
export function cellsOf(file, table, component, field, row) {
  const { fields } = file.components.find(({ name }) => name === component);
  const size = SIZES[fields.find(({ name }) => name === field).type] ?? 1;
  return table.columns[component][field].slice(size * row, size * (row + 1));
}

/** What a cell of the picture shows: only one field, because there is not much room. */
function words(file, table, component, row) {
  const [first] = Object.keys(table.columns[component] ?? {});
  if (!first) return "●";
  const shown = { Transform: "translation", RigidBody: "mass", Collider: "shape", Light: "kind" }[component];
  const field = shown in table.columns[component] ? shown : first;
  const values = cellsOf(file, table, component, field, row).map(short).join("  ");
  if (component === "Parent") return `→ ${values}`;
  return component === "RigidBody" ? `${values} kg` : values;
}

/** Entities in the order of the scene tree, with their depth. */
export function treeOf(file) {
  const all = [];
  file.archetypes.forEach((table, t) => table.entities.forEach((entity, row) => {
    const name = table.columns.Name?.value[row] ?? `Entity ${entity}`;
    all.push({ entity, name, parent: table.columns.Parent?.entity[row], table: t, row });
  }));
  all.sort((a, b) => a.entity - b.entity);
  const known = new Set(all.map(({ entity }) => entity));
  const below = (parent, depth) => all
    .filter((node) => (known.has(node.parent) ? node.parent : undefined) === parent)
    .flatMap((node) => [{ ...node, depth }, ...below(node.entity, depth + 1)]);
  return below(undefined, 0);
}

/** Draws the tables. Rows glide to their new places, and `tree` adds the scene tree next to them. */
export class TablePicture {
  constructor(root, label, { tree = false, most = 12 } = {}) {
    const frame = h("div", { class: "wide-tables" });
    root.append(frame);
    Object.assign(this, { tree, most, view: sheet(frame, label), seen: [], places: new Map(), nodes: [] });
  }

  /** Each set of components keeps its color. */
  colorOf(table) {
    const key = table.components.join();
    if (!this.seen.includes(key)) this.seen.push(key);
    const palette = groupColors();
    return palette[this.seen.indexOf(key) % palette.length];
  }

  set(file) {
    this.file = file;
    this.nodes = this.tree ? treeOf(file) : [];
    this.arrange();
  }

  /** Finds the place of everything, in pixels. */
  arrange() {
    const { file, view } = this;
    this.width = view.width;
    const total = (table) => WIDTHS.id + table.components.reduce((sum, name) => sum + (WIDTHS[name] ?? 60) + 3, 3);
    const needed = Math.max(...file.archetypes.map(total), 200);
    this.side = this.tree && view.width > needed + TREE + 60;
    const [left, room] = this.side ? [TREE + 60, view.width - TREE - 68] : [8, view.width - 16];
    const k = Math.max(LEAST, Math.min(1.5, room / needed));
    // Below a certain size nobody can read it, so it gets wider than its frame instead.
    view.canvas.style.minWidth = `${Math.ceil(LEAST * needed + 16)}px`;
    let y = this.tree && !this.side ? 16 + ROW * this.nodes.length : 6;
    this.strips = [];
    this.cells = new Map();
    this.heads = file.archetypes.map((table, t) => {
      const rows = Math.min(table.entities.length, this.most);
      const top = y;
      let x = left;
      for (const component of ["id", ...table.components]) {
        const w = k * (WIDTHS[component] ?? 60);
        this.strips.push({ table: t, component, x, y: top + HEAD - 18, w, h: 18 + ROW * rows });
        for (let row = 0; row < rows; row++) {
          const entity = table.entities[row];
          const text = component === "id" ? String(entity) : words(file, table, component, row);
          this.cells.set(`${entity} ${component}`, { table: t, component, row, entity, text, x, y: top + HEAD + ROW * row, w, h: ROW });
        }
        x += w + 3;
      }
      const hidden = table.entities.length - rows;
      y += HEAD + ROW * rows + (hidden ? 34 : 16);
      return { table: t, x: left, y: top, w: x - left, hidden, color: this.colorOf(table), end: y };
    });
    this.k = k;
    setHeight(view, Math.max(y, 16 + ROW * this.nodes.length));
  }

  /** Moves the rows. Returns whether something is still on its way. */
  tick(dt) {
    let moving = false;
    const share = 1 - Math.exp(-9 * dt);
    for (const [key, cell] of this.cells) {
      const now = this.places.get(key);
      if (!now) {
        // A new cell starts where the row of its entity is.
        const row = this.places.get(`${cell.entity} id`);
        this.places.set(key, { x: cell.x, y: row?.y ?? cell.y, shown: row ? 0 : 1 });
        moving = true;
        continue;
      }
      const [dx, dy] = [cell.x - now.x, cell.y - now.y];
      if (Math.abs(dx) + Math.abs(dy) < 0.4 && now.shown > 0.99) {
        Object.assign(now, { x: cell.x, y: cell.y, shown: 1 });
        continue;
      }
      now.x += share * dx;
      now.y += share * dy;
      now.shown += share * (1 - now.shown);
      moving = true;
    }
    for (const key of this.places.keys()) if (!this.cells.has(key)) this.places.delete(key);
    return moving;
  }

  /** What is at a place: a node of the tree, a cell, or a column. */
  find([x, y]) {
    const inside = (r) => x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h;
    const cell = [...this.cells.values()].find(inside);
    if (cell) return cell;
    const strip = this.strips.find(inside);
    if (strip) return strip;
    const node = this.nodes[Math.floor((y - 8) / ROW)];
    return this.side ? (x < TREE ? node : undefined) : y < 8 + ROW * this.nodes.length ? node : undefined;
  }

  /**
   * `chosen` is an entity. `focus` has a table and maybe a component and a row. `used` maps
   * components to what a system does with them, and `now` is the entity that it works on.
   */
  draw({ chosen, focus, used, now } = {}) {
    if (this.view.width !== this.width) {
      this.arrange();
      this.places.clear();
      this.tick(1);
    }
    const { view, file } = this;
    const c = view.context;
    const size = Math.min(12, 11.5 * this.k);
    view.clear();
    const fits = (table) => !used || Object.keys(used).every((name) => table.components.includes(name));

    for (const head of this.heads) {
      const table = file.archetypes[head.table];
      const pale = fits(table) ? 1 : 0.3;
      c.globalAlpha = pale;
      letters(c, `Table ${head.table + 1}`, head.x + 2, head.y + 11, { align: "left", color: head.color, weight: 700 });
      const count = table.entities.length;
      letters(c, `${count} ${count === 1 ? "row" : "rows"}`, head.x + 62, head.y + 11, { align: "left", size: 11, weight: 400, color: colors.muted });
      if (head.hidden) letters(c, `… and ${head.hidden} more`, head.x + 2, head.end - 23, { align: "left", size: 11, weight: 400, color: colors.muted });
      c.globalAlpha = 1;
    }
    for (const strip of this.strips) {
      const { color } = this.heads[strip.table];
      const role = fits(file.archetypes[strip.table]) ? used?.[strip.component] : undefined;
      const lit = focus?.table === strip.table && focus.component === strip.component;
      c.globalAlpha = !fits(file.archetypes[strip.table]) ? 0.25 : used && !role && strip.component !== "id" ? 0.4 : 1;
      box(c, strip.x, strip.y, strip.w, strip.h, { fill: mix(colors.stage, color, lit ? 0.3 : 0.12), stroke: lit || role ? color : fade(color, 0.4), line: role ? 2.5 : lit ? 2 : 1 });
      const title = strip.component === "id" ? "" : strip.component;
      letters(c, title, strip.x + strip.w / 2, strip.y + 9.5, { size: Math.min(11, 10.5 * this.k), weight: 700, color: colors.ink });
      if (role) {
        letters(c, role, strip.x + strip.w / 2, strip.y - 8, { size: 11, weight: 700, color });
      }
      c.globalAlpha = 1;
    }
    for (const [key, cell] of this.cells) {
      const place = this.places.get(key) ?? { ...cell, shown: 1 };
      const { color } = this.heads[cell.table];
      const working = now === cell.entity && (used?.[cell.component] || cell.component === "id");
      const lit = chosen === cell.entity || (focus?.table === cell.table && focus.row === cell.row);
      c.globalAlpha = place.shown * (!fits(file.archetypes[cell.table]) ? 0.3 : 1);
      if (lit || working) box(c, place.x + 1, place.y + 1, cell.w - 2, cell.h - 2, { fill: working ? color : fade(color, 0.32), radius: 3 });
      const own = cell.component === "Name" || cell.component === "id";
      letters(c, clip(c, cell.text, cell.w - 6, size, own), place.x + cell.w / 2, place.y + ROW / 2, {
        size, weight: own ? 600 : 400, color: working ? "#ffffff" : cell.component === "Visible" ? color : colors.ink,
      });
      c.globalAlpha = 1;
    }
    this.drawTree(c, chosen, fits);
  }

  drawTree(c, chosen, fits) {
    const { heads, nodes, file } = this;
    nodes.forEach((node, i) => {
      const y = 8 + ROW * (i + 0.5);
      const x = 14 + 16 * node.depth;
      const { color } = heads[node.table];
      const mine = node.entity === chosen;
      c.globalAlpha = fits(file.archetypes[node.table]) ? 1 : 0.35;
      if (mine) box(c, 4, y - ROW / 2 + 1, (this.side ? TREE : this.view.width) - 8, ROW - 2, { fill: fade(color, 0.3) });
      if (node.depth) {
        c.strokeStyle = colors.muted;
        c.lineWidth = 1;
        c.beginPath();
        c.moveTo(x - 10, y - ROW / 2 - 2);
        c.lineTo(x - 10, y);
        c.lineTo(x - 4, y);
        c.stroke();
      }
      box(c, x, y - 4.5, 9, 9, { fill: color, radius: 2 });
      letters(c, clip(c, node.name, TREE - x - 34, 12.5, mine), x + 16, y, { align: "left", size: 12.5, weight: mine ? 700 : 500 });
      const place = this.places.get(`${node.entity} id`);
      if (this.side && place) {
        // Without a cell, the row is one of those that are not shown.
        c.beginPath();
        c.moveTo(TREE, y);
        c.bezierCurveTo(TREE + 34, y, place.x - 34, place.y + ROW / 2, place.x - 3, place.y + ROW / 2);
        c.strokeStyle = fade(color, mine ? 1 : 0.35);
        c.lineWidth = mine ? 2.5 : 1.2;
        c.stroke();
      }
      c.globalAlpha = 1;
    });
  }
}

/** Shortens a text until it fits. */
function clip(c, text, width, size, bold) {
  c.font = `${bold ? 600 : 400} ${size}px system-ui, sans-serif`;
  if (c.measureText(text).width <= width) return text;
  let end = text.length;
  while (end > 1 && c.measureText(`${text.slice(0, end)}…`).width > width) end--;
  return `${text.slice(0, end)}…`;
}
