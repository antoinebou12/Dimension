// Entities, the tables with their components, and a system that goes through the tables.

import { caption, controls, h, player, readouts } from "../ui.js";
import { pointer } from "../flat.js";
import { TablePicture, treeOf } from "../entity-tables.js";

const OPTIONAL = ["Velocity", "Visible", "Light", "RigidBody", "Collider", "Tags"];
const USED = { Velocity: "read", Transform: "written" };
const SECONDS = 0.5;

export function mount(root, { EntityWorld }) {
  const world = new EntityWorld();
  const picture = new TablePicture(root, "On the left the scene tree, on the right one table for each set of components", { tree: true });
  picture.view.canvas.style.cursor = "pointer";
  const say = caption(root);
  const bar = controls(root);
  const names = treeOf(JSON.parse(world.toJson())).map(({ entity, name }) => [String(entity), name]);
  const entity = bar.select("Entity", names, "4", () => choose(Number(entity.value)));
  const toggles = Object.fromEntries(OPTIONAL.map((name) => [name, bar.toggle(name, false, () => toggle(name))]));
  root.append(h("h3", {}, "Run the system “move”"));
  const steps = player(root, { label: "Step", interval: 0.6, onChange: (step) => run(step) });
  const numbers = readouts(root, { entities: "Entities", tables: "Tables", place: "Row of the entity", moved: "Entities that the system moves" });
  let before;
  let after;
  let work = [];
  let chosen = 4;
  let shown = {};
  let dirty = true;

  const rowOf = (file, id) => {
    const table = file.archetypes.findIndex(({ entities }) => entities.includes(id));
    return [table, file.archetypes[table].entities.indexOf(id)];
  };
  const nameOf = (id) => names.find(([key]) => key === String(id))[1];

  /** Reads the world, and lets a copy of it run the system. */
  function read() {
    before = JSON.parse(world.toJson());
    const copy = EntityWorld.fromJson(world.toJson());
    const moved = copy.advance(SECONDS);
    after = JSON.parse(copy.toJson());
    copy.free();
    work = before.archetypes.flatMap(({ components, entities }, table) =>
      Object.keys(USED).every((name) => components.includes(name)) ? entities.map((id, row) => ({ table, row, id })) : []);
    numbers.set({ entities: names.length, tables: before.archetypes.length, moved });
    steps.setMax(work.length + 2, 0);
    show();
  }

  function show() {
    const [table, row] = rowOf(before, chosen);
    const own = before.archetypes[table].components;
    for (const [name, input] of Object.entries(toggles)) input.checked = own.includes(name);
    numbers.set({ place: `Table ${table + 1}, row ${row + 1}` });
    dirty = true;
  }

  function choose(id) {
    chosen = id;
    entity.value = String(id);
    steps.go(0);
    const [table] = rowOf(before, id);
    say(`${nameOf(id)} is entity ${id}. Its values are in one row of table ${table + 1}.`);
    show();
  }

  function toggle(name) {
    steps.go(0);
    const [table, row] = rowOf(before, chosen);
    const last = before.archetypes[table].entities.at(-1);
    const tables = before.archetypes.length;
    const added = world.toggle(chosen, name);
    read();
    picture.set(before);
    const [target] = rowOf(before, chosen);
    const fill = last !== chosen && before.archetypes.some(({ entities }) => entities[row] === last)
      ? ` The last row, ${nameOf(last)}, fills the gap.` : "";
    const made = before.archetypes.length > tables ? "a new table" : `table ${target + 1}`;
    say(`${nameOf(chosen)} ${added ? "gets" : "loses"} the component ${name}, so its row moves to ${made}.${fill}`);
  }

  /** The state after some steps: rows that the system has passed show their new place. */
  function run(step) {
    if (!before) return;
    const file = structuredClone(before);
    const done = work.slice(0, Math.max(0, step - 2));
    for (const { table, row } of done) {
      const [to, from] = [file, after].map((f) => f.archetypes[table].columns.Transform.translation);
      for (let i = 3 * row; i < 3 * row + 3; i++) to[i] = from[i];
    }
    const now = done.at(-1);
    shown = step ? { used: USED, now: step > 1 && now ? now.id : undefined } : {};
    if (step === 1) say("The system asks for all tables with Transform and Velocity. It does not look at single entities to find them.");
    if (step === 2) say("In these tables, it needs only two columns. All others stay out of the cache.");
    if (now) say(`${nameOf(now.id)}: place = place + ${SECONDS} s · velocity.`);
    picture.set(file);
    dirty = true;
  }

  const point = (event) => picture.find(pointer(picture.view, event));
  picture.view.canvas.addEventListener("click", (event) => {
    const hit = point(event);
    if (hit?.entity !== undefined) choose(hit.entity);
  });
  read();
  picture.set(before);
  picture.tick(0);
  say("Click an entity to see its row.");
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      const moving = picture.tick(dt);
      if (!moving && !dirty && !picture.view.dirty) return;
      picture.draw({ chosen: shown.used ? undefined : chosen, ...shown });
      dirty = picture.view.dirty = false;
    },
  };
}
