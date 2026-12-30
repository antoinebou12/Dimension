// The tables next to their file: point at one of them, and the same part of the other lights up.

import { caption, controls, h, readouts } from "../ui.js";
import { pointer } from "../flat.js";
import { TablePicture, cellsOf } from "../entity-tables.js";

const MOST_ROWS = 8;
const MOST_BYTES = 200e6;

/** A piece of text that belongs to a table, and maybe to a component and a row in it. */
const part = (text, table, component, row) =>
  h("span", { "data-table": table, "data-component": component, "data-row": row }, text);

/** The file as lines, with long lists cut. The words and their order are those of the real file. */
function write(file) {
  const out = [];
  const json = (value) => JSON.stringify(value);
  out.push(`{\n  "format": ${json(file.format)},\n  "components": [\n`);
  file.components.forEach(({ name, fields }, i) => {
    const list = fields.map((field) => `{ "name": ${json(field.name)}, "type": ${json(field.type)} }`).join(", ");
    out.push("    ", part(`{ "name": ${json(name)}, "fields": [${list}] }`, undefined, name), i < file.components.length - 1 ? ",\n" : "\n");
  });
  out.push('  ],\n  "archetypes": [\n');
  file.archetypes.forEach((table, t) => {
    const rows = Math.min(table.entities.length, MOST_ROWS);
    const more = table.entities.length - rows;
    const rest = more ? `, … ${more} more` : "";
    const list = (component, text) =>
      Array.from({ length: rows }, (_, row) => [row ? ", " : "", part(text(row), t, component, row)]).flat();
    out.push('    {\n      "components": [');
    table.components.forEach((name, i) => out.push(i ? ", " : "", part(json(name), t, name)));
    out.push('],\n      "entities": [', ...list("id", (row) => String(table.entities[row])), rest, '],\n      "columns": {\n');
    const columns = Object.entries(table.columns);
    columns.forEach(([name, fields], i) => {
      out.push("        ", part(`${json(name)}: {`, t, name), "\n");
      Object.keys(fields).forEach((field, k, all) => {
        const values = (row) => cellsOf(file, table, name, field, row).map(json).join(", ");
        out.push(`          ${json(field)}: [`, ...list(name, values), rest, k < all.length - 1 ? "],\n" : "]\n");
      });
      out.push(i < columns.length - 1 ? "        },\n" : "        }\n");
    });
    out.push(t < file.archetypes.length - 1 ? "      }\n    },\n" : "      }\n    }\n");
  });
  const resources = Object.keys(file.resources ?? {}).map((name) => `${json(name)}: …`);
  out.push(`  ],\n  "resources": {${resources.length ? ` ${resources.join(", ")} ` : ""}}\n}`);
  return out;
}

export function mount(root, { EntityWorld }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div", {}, h("h3", {}, "Tables")), h("div", {}, h("h3", {}, "File"))];
  pair.append(left, right);
  const picture = new TablePicture(left, "The tables of the file. Point at a cell to find it in the text", { most: MOST_ROWS });
  const text = h("pre", { class: "entity-file", tabindex: 0, "aria-label": "The file as JSON" });
  right.append(text);
  const say = caption(root);
  const zone = h("div", { class: "drop-file" });
  const input = h("input", { type: "file", id: "ecs-file-input", accept: ".json,application/json", onchange: () => input.files[0] && load(input.files[0]) });
  zone.append(h("label", { for: "ecs-file-input" }, "Open a file"), input, "from the Studio (Export, then ECS tables), or drop it here. It stays on your computer.");
  root.append(zone);
  const numbers = readouts(root, { entities: "Entities", tables: "Tables", components: "Components", size: "Size of the file" });
  const bar = controls(root);
  bar.button("Save this file", save);
  bar.button("Back to the small world", () => open(new EntityWorld()));
  let world;
  let focus = {};
  let dirty = true;

  function open(next) {
    world?.free();
    world = next;
    const written = world.toJson();
    const file = JSON.parse(written);
    picture.set(file);
    picture.places.clear();
    text.replaceChildren(...write(file));
    const count = file.archetypes.reduce((sum, { entities }) => sum + entities.length, 0);
    const kilobytes = new TextEncoder().encode(written).length / 1024;
    numbers.set({ entities: count, tables: file.archetypes.length, components: file.components.length, size: `${kilobytes.toFixed(1)} KB` });
    light({});
  }

  async function load(file) {
    if (file.size > MOST_BYTES) return fail(`${file.name} is larger than 200 MB`);
    try {
      const next = EntityWorld.fromJson(await file.text());
      open(next);
      zone.dataset.state = "done";
      say(`${file.name} is open. Point at the tables or at the text.`);
    } catch (error) {
      fail(`${file.name} is not a file of this format: ${error.message ?? error}`);
    }
  }

  function fail(why) {
    zone.dataset.state = "failed";
    say(why);
  }

  function save() {
    const link = h("a", { href: URL.createObjectURL(new Blob([world.toJson()], { type: "application/json" })), download: "world.ecs.json" });
    link.click();
    URL.revokeObjectURL(link.href);
  }

  /** Marks the part of the text that belongs to a cell, and the cell that belongs to a text. */
  function light(next, follow = false) {
    if (next.table === focus.table && next.component === focus.component && next.row === focus.row) return;
    focus = next;
    dirty = true;
    for (const el of text.querySelectorAll("[data-lit]")) delete el.dataset.lit;
    if (focus.component === undefined) return say("Point at a cell, or at a number in the file.");
    const { table, component, row } = focus;
    const column = [...text.querySelectorAll(`[data-table="${table}"][data-component="${component}"], :not([data-table])[data-component="${component}"]`)];
    for (const el of column) el.dataset.lit = el.dataset.row === String(row) ? "row" : "column";
    const own = text.querySelector(`[data-table="${table}"][data-component="id"][data-row="${row}"]`);
    if (own) own.dataset.lit = "row";
    const target = column.find((el) => el.dataset.lit === "row") ?? column.find((el) => el.dataset.table);
    if (follow && target) {
      const y = target.getBoundingClientRect().top - text.getBoundingClientRect().top;
      if (y < 0 || y > text.clientHeight - 24) text.scrollTop += y - text.clientHeight / 2;
    }
    const where = row === undefined ? `the column ${component}` : `row ${row + 1} of ${component === "id" ? "the entities" : component}`;
    say(`Table ${(table ?? 0) + 1}, ${where}.`);
  }

  picture.view.canvas.addEventListener("pointermove", (event) => light(picture.find(pointer(picture.view, event)) ?? {}, true));
  picture.view.canvas.addEventListener("pointerdown", (event) => light(picture.find(pointer(picture.view, event)) ?? {}, true));
  text.addEventListener("pointerover", ({ target }) => {
    const { table, component, row } = target.dataset;
    if (table !== undefined) light({ table: Number(table), component, row: row === undefined ? undefined : Number(row) });
  });
  zone.addEventListener("dragover", (event) => {
    event.preventDefault();
    zone.dataset.state = "over";
  });
  zone.addEventListener("dragleave", () => delete zone.dataset.state);
  zone.addEventListener("drop", (event) => {
    event.preventDefault();
    delete zone.dataset.state;
    if (event.dataTransfer.files[0]) load(event.dataTransfer.files[0]);
  });

  open(new EntityWorld());
  say("Point at a cell, or at a number in the file.");
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (!picture.tick(dt) && !dirty && !picture.view.dirty) return;
      picture.draw({ focus });
      dirty = picture.view.dirty = false;
    },
  };
}
