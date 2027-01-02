import { expect as soon, test, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';

// Whole flows of Dimension Studio. The page has a small interface for tests: `DimensionStudio`.
type Node = { id: number; name: string; group: string; kind: string; parent: number | null };
type State = { space: string; name: string; tool: string; playing: boolean; selection: number[]; tree: Node[]; timeline: { mode: string; frame: number; frames: number; replays: number; markers: { kind: string }[] } };

// Without a graphics card, a picture of the scene can take half a second, and the first ones much longer.
test.describe.configure({ timeout: 120_000 });
const expect = soon.configure({ timeout: 20_000 });

let problems: string[] = [];
test.beforeEach(({ page }) => {
  problems = [];
  page.on('console', (m) => m.type() === 'error' && problems.push(m.text()));
  page.on('pageerror', (e) => problems.push(e.message));
});
test.afterEach(() => expect(problems).toEqual([]));

async function open(page: Page, query = '') {
  await page.goto(`/editor/?backend=webgl2&${query}`);
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });
}
/** Six boxes on top of each other. */
async function openStack(page: Page) {
  await open(page, 'start=3d&tutorial=0');
  await page.evaluate(() => {
    const { run } = (window as any).DimensionStudio;
    for (let i = 0; i < 6; i++) run({ type: 'add', kind: 'box', at: [0, i, 0] });
    run({ type: 'select', ids: [] });
  });
}
const state = (page: Page): Promise<State> => page.evaluate(() => (window as any).DimensionStudio.state());
const run = (page: Page, command: object) => page.evaluate((c) => (window as any).DimensionStudio.run(c), command);
const id = (page: Page, name: string) => page.getByTestId(name).first();
const nodes = async (page: Page) => (await state(page)).tree.length;

/** Shows only the first body, in the middle, and returns where it is on the page. */
async function oneBody(page: Page) {
  const body = (await state(page)).tree.find((n) => n.group === 'rigid' && n.kind !== 'group')!;
  await run(page, { type: 'select', ids: [body.id] });
  await run(page, { type: 'view', name: 'focus' });
  await page.waitForTimeout(500);
  const [x, y] = await page.evaluate((i) => [...(window as any).DimensionStudio.studio.project(i)], body.id);
  const box = (await id(page, 'canvas').boundingBox())!;
  return { body, x: box.x + x, y: box.y + y };
}

test('adds a body from the catalog, edits it in the inspector, and takes both back', async ({ page }) => {
  await openStack(page);
  const before = await nodes(page);
  await id(page, 'add').click();
  await page.getByTestId('catalog').getByTestId('add-sphere').click();
  await expect.poll(() => nodes(page)).toBe(before + 1);
  await page.keyboard.press('Escape');

  await id(page, 'tab-object').click();
  const x = page.getByTestId('inspector').getByRole('spinbutton', { name: 'Position X' });
  await x.click();
  await x.fill('1.5');
  await x.press('Enter');
  const added = (await state(page)).selection[0];
  const position = () => page.evaluate((i) => (window as any).DimensionStudio.inspect('object', i).sections.flatMap((s: any) => s.fields).find((f: any) => f.label === 'Position').value, added);
  expect((await position())[0]).toBeCloseTo(1.5);
  await x.blur();

  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await position())[0]).not.toBeCloseTo(1.5);
  await page.keyboard.press('Control+z');
  await expect.poll(() => nodes(page)).toBe(before);
  await page.keyboard.press('Control+y');
  await expect.poll(() => nodes(page)).toBe(before + 1);
});

test('menus and the scene tree work with the keyboard alone', async ({ page }) => {
  await openStack(page);
  await page.getByRole('menuitem', { name: 'File' }).focus();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('menu', { name: 'File' })).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('menu', { name: 'Edit' })).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('menu', { name: 'Add' })).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('menu')).toHaveCount(2);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);

  await page.getByRole('menuitem', { name: 'View' }).click();
  await page.keyboard.type('time');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('region', { name: 'Timeline' })).toBeHidden();
  await page.keyboard.press('t');
  await expect(page.getByRole('region', { name: 'Timeline' })).toBeVisible();

  const rows = page.getByRole('treeitem');
  await rows.first().focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Shift+ArrowDown');
  await expect.poll(async () => (await state(page)).selection.length).toBe(2);
  await page.keyboard.press('F2');
  await page.keyboard.type('Named here');
  await page.keyboard.press('Enter');
  await expect(rows.filter({ hasText: 'Named here' })).toHaveCount(1);

  await page.keyboard.press('Control+k');
  await page.keyboard.type('select nothing');
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await state(page)).selection.length).toBe(0);
});

test('a click opens the small window of an object, and it stays on the screen', async ({ page }) => {
  await openStack(page);
  const { x, y } = await oneBody(page);
  await page.mouse.click(x, y);
  const quick = page.getByTestId('quick');
  await expect(quick).toBeVisible();
  const box = (await quick.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(1280);
  expect(box.y + box.height).toBeLessThanOrEqual(720);
  await page.keyboard.press('Escape');
  await expect(quick).toHaveCount(0);

  await page.mouse.click(x, y, { button: 'right' });
  await expect(page.getByTestId('context-menu').getByRole('menuitem', { name: 'Duplicate' })).toBeVisible();
});

test('an object can be dragged at once, and a drag beside it turns the view', async ({ page }) => {
  await openStack(page);
  const { body, x, y } = await oneBody(page);
  await run(page, { type: 'select', ids: [] });
  const place = (): Promise<number[]> => page.evaluate((i) => JSON.parse((window as any).DimensionStudio.studio.bodies()).find((b: any) => b.id === i).position, body.id);
  const seen = (which = body.id) => page.evaluate((i) => [...(window as any).DimensionStudio.studio.project(i)], which);
  const drag = async (from: [number, number], to: [number, number]) => {
    await page.mouse.move(...from);
    await page.mouse.down();
    await page.mouse.move(...to, { steps: 4 });
    await page.mouse.up();
  };
  const before = await place();
  await drag([x, y], [x + 120, y]);
  const after = await place();
  expect(Math.hypot(after[0] - before[0], after[2] - before[2])).toBeGreaterThan(0.2);
  expect(after[1]).toBeCloseTo(before[1], 4);
  expect((await state(page)).selection).toEqual([body.id]);
  expect((await seen())[0]).toBeGreaterThan(x - (await id(page, 'canvas').boundingBox())!.x + 60);
  await page.keyboard.press('Control+z');
  expect(await place()).toEqual(before);

  const box = (await id(page, 'canvas').boundingBox())!;
  // The view turns around the body in its middle, so only the others move on the screen.
  const other = (await state(page)).tree.filter((n) => n.group === 'rigid').at(-1)!.id;
  await run(page, { type: 'view', name: 'home' });
  await page.waitForTimeout(500);
  const old = await seen(other);
  await drag([box.x + 40, box.y + box.height - 90], [box.x + 40, box.y + box.height - 170]);
  expect(await place()).toEqual(before);
  expect(Math.abs((await seen(other))[1] - old[1])).toBeGreaterThan(10);
});

test('draws a path by clicks and by hand, and a body follows it', async ({ page }) => {
  await openStack(page);
  const body = (await state(page)).tree.find((n) => n.group === 'rigid' && n.kind !== 'group')!;
  await page.keyboard.press('p');
  await run(page, { type: 'view', name: 'home' });
  await run(page, { type: 'view', name: 'top' });
  await run(page, { type: 'select', ids: [] });
  await page.waitForTimeout(600);
  const box = (await id(page, 'canvas').boundingBox())!;
  const at = (x: number, y: number) => [box.x + x * box.width, box.y + y * box.height] as const;
  const before = await nodes(page);
  for (const [x, y] of [[0.3, 0.3], [0.55, 0.25], [0.6, 0.7]]) await page.mouse.click(...at(x, y));
  await expect.poll(async () => (await state(page)).tree.at(-1)!.kind).toBe('path');
  expect(await nodes(page)).toBe(before + 1);
  await page.keyboard.press('Shift+A');
  await page.mouse.move(...at(0.35, 0.75));
  await page.mouse.down();
  await page.mouse.move(...at(0.5, 0.8), { steps: 4 });
  await page.mouse.move(...at(0.6, 0.45), { steps: 4 });
  await page.mouse.up();
  await expect.poll(() => nodes(page)).toBe(before + 2);

  const path = (await state(page)).tree.at(-1)!.id;
  await run(page, { type: 'tool', name: 'select' });
  await run(page, { type: 'select', ids: [path, body.id] });
  await page.getByRole('menuitem', { name: 'Object', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Follow path' }).click();
  const seen = () => page.evaluate((i) => [...(window as any).DimensionStudio.studio.project(i)], body.id);
  const start = await seen();
  await run(page, { type: 'step', count: 60 });
  const end = await seen();
  expect(Math.hypot(end[0] - start[0], end[1] - start[1])).toBeGreaterThan(20);

  await run(page, { type: 'space', space: '2d' });
  await expect(id(page, 'tool-path')).toBeHidden();
});

test('cuts partly and completely, by command and by dragging a line', async ({ page }) => {
  await openStack(page);
  const { body, x, y } = await oneBody(page);
  const before = await nodes(page);
  const origin = await page.evaluate((i) => (window as any).DimensionStudio.inspect('object', i).sections.flatMap((s: any) => s.fields).find((f: any) => f.label === 'Position').value, body.id);
  const partial = await run(page, { type: 'cut', origin, normal: [1, 0, 0], depth: 0.5, ids: [body.id] });
  expect(partial).toMatchObject({ partial: 1, complete: 0 });
  expect(await nodes(page)).toBe(before);
  await run(page, { type: 'undo' });
  const complete = await run(page, { type: 'cut', origin, normal: [1, 0, 0], depth: 1, ids: [body.id] });
  expect(complete).toMatchObject({ partial: 0, complete: 1 });
  expect(complete.pieces).toBeGreaterThanOrEqual(2);
  await run(page, { type: 'undo' });
  expect(await nodes(page)).toBe(before);

  await id(page, 'tool-cut').click();
  await page.getByTestId('cut-complete').click();
  await page.keyboard.press('Escape');
  await page.mouse.move(x, y - 210);
  await page.mouse.down();
  await page.mouse.move(x + 4, y, { steps: 2 });
  await page.mouse.move(x + 8, y + 210, { steps: 2 });
  await page.mouse.up();
  await expect.poll(() => nodes(page)).toBeGreaterThan(before);
});

test('records the simulation, goes back in time, replays and goes on', async ({ page }) => {
  await openStack(page);
  await id(page, 'play').click();
  await expect.poll(async () => (await state(page)).timeline.frames, { timeout: 20_000 }).toBeGreaterThan(20);
  await id(page, 'play').click();
  const track = page.getByTestId('track');
  const box = (await track.boundingBox())!;
  await page.mouse.click(box.x + box.width * 0.3, box.y + box.height * 0.6);
  await expect.poll(async () => (await state(page)).timeline.mode).toBe('replay');
  const { frame, frames } = (await state(page)).timeline;
  expect(frame / frames).toBeCloseTo(0.3, 1);
  await track.press('ArrowRight');
  await expect.poll(async () => (await state(page)).timeline.frame).toBe(frame + 1);

  await track.press('Home');
  await id(page, 'replay').click();
  await expect.poll(async () => (await state(page)).timeline.replays).toBeGreaterThan(0);
  await expect(page.getByTestId('stat-replays')).not.toHaveText('0');
  await track.press('Home');
  await track.press('ArrowRight');
  await page.getByTestId('resume').click();
  await expect.poll(async () => (await state(page)).timeline.mode).toBe('live');
});

test('nothing in the top bar and in the timeline lies over something else', async ({ page }) => {
  test.slow();
  await openStack(page);
  const names = ['A', 'A tower of forty boxes that a ball on a chain knocks over at the end'];
  const covered = () => page.evaluate(() => {
    const parts = [...document.querySelectorAll<HTMLElement>('#top :is(a, button, input), #time :is(button, [role=slider], .time-numbers > div)')]
      .filter((e) => e.checkVisibility({ visibilityProperty: true }))
      .map((e) => ({ e, name: e.dataset.testid ?? e.getAttribute('aria-label') ?? e.textContent, r: e.getBoundingClientRect() }));
    const over = (a: DOMRect, b: DOMRect) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 0.5 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 0.5;
    return [
      ...parts.flatMap((a, i) => parts.slice(i + 1).filter((b) => !a.e.contains(b.e) && !b.e.contains(a.e) && over(a.r, b.r)).map((b) => `${a.name} and ${b.name}`)),
      ...parts.filter((p) => p.r.left < 0 || p.r.right > innerWidth).map((p) => `${p.name} leaves the page`),
    ];
  });
  for (const width of [1100, 1280, 1440, 1920]) {
    await page.setViewportSize({ width, height: 860 });
    const places = new Set<string>();
    for (const space of ['3d', '2d']) {
      await run(page, { type: 'space', space });
      const check = async (what: string) => {
        expect(await covered(), `${width}, ${space}, ${what}`).toEqual([]);
        const [spaces, track] = [(await id(page, 'spaces').boundingBox())!, (await id(page, 'track').boundingBox())!];
        places.add([spaces.x, track.x].map(Math.round).join());
      };
      for (const name of names) {
        await run(page, { type: 'set', path: 'name', value: name });
        await expect(id(page, 'scene-name')).toHaveValue(name);
        await check(name);
      }
      expect((await id(page, 'scene-name').boundingBox())!.width).toBeGreaterThan(36);
      await id(page, 'play').click();
      await expect.poll(async () => (await state(page)).timeline.frames).toBeGreaterThan(10);
      await check('plays');
      await id(page, 'play').click();
      await check('pauses');
      const track = (await id(page, 'track').boundingBox())!;
      await page.mouse.move(track.x + track.width * 0.7, track.y + 30);
      await page.mouse.down();
      await page.mouse.move(track.x + track.width * 0.2, track.y + 30, { steps: 3 });
      await page.mouse.up();
      await expect(id(page, 'resume')).toBeVisible();
      await check('dragged back');
      await run(page, { type: 'reset' });
    }
    expect([...places], 'the switch and the start of the track stay in place').toHaveLength(1);
  }
});

test('the 2D space is separate from the 3D space', async ({ page }) => {
  await openStack(page);
  const solid = await state(page);
  await id(page, 'space-2d').click();
  await expect(page.locator('html')).toHaveAttribute('data-space', '2d');
  const flat = await state(page);
  expect(flat.space).toBe('2d');
  await expect(page.getByTestId('view-top')).toBeHidden();
  await id(page, 'add').click();
  await page.getByTestId('catalog').locator('.tile').first().click();
  await expect.poll(() => nodes(page)).toBeGreaterThan(flat.tree.length);
  await page.keyboard.press('Escape');
  await id(page, 'space-3d').click();
  await expect.poll(async () => (await state(page)).tree).toEqual(solid.tree);
});

test('draws bodies in 2D by hand and by points, takes holes out, and gives many a material', async ({ page }) => {
  await open(page, 'start=2d&tutorial=0');
  await run(page, { type: 'new_scene', space: '2d' });
  const before = await nodes(page);
  await page.keyboard.press('e');
  await expect(page.getByTestId('drawbar')).toBeVisible();
  const box = (await id(page, 'canvas').boundingBox())!;
  const drag = async (points: number[][]) => {
    const [first, ...rest] = points.map(([x, y]) => [box.x + x * box.width, box.y + y * box.height]);
    await page.mouse.move(first[0], first[1]);
    await page.mouse.down();
    for (const [x, y] of rest) await page.mouse.move(x, y);
    await page.mouse.up();
  };
  const value = (path: string, of: number) => page.evaluate(([p, i]) => JSON.parse((window as any).DimensionStudio.studio.inspect(String(p).startsWith('material') ? 'material' : 'physics', i)).sections.flatMap((s: any) => s.fields).find((f: any) => f.path === p)?.value, [path, of] as const);

  await page.getByTestId('draw-wood').click();
  await drag(Array.from({ length: 50 }, (_, k) => [0.35 + 0.08 * Math.cos(k / 7.8), 0.4 + 0.12 * Math.sin(k / 7.8)]));
  await expect.poll(() => nodes(page)).toBe(before + 1);
  const [round] = (await state(page)).selection;
  await page.getByTestId('draw-polygon').click();
  for (const p of [[0.55, 0.3], [0.7, 0.3], [0.62, 0.38], [0.6, 0.55]]) await drag([p]);
  await expect.poll(() => nodes(page)).toBe(before + 1);
  await page.keyboard.press('Enter');
  await expect.poll(() => nodes(page)).toBe(before + 2);
  const [corners] = (await state(page)).selection;
  expect(corners).not.toBe(round);
  expect(await value('physics.density', corners)).toBe(650);

  const whole = await value('physics.mass', round);
  await page.getByTestId('draw-cut').click();
  await page.getByTestId('draw-ellipse').click();
  await drag([[0.33, 0.36], [0.35, 0.4], [0.38, 0.44]]);
  await expect.poll(() => value('physics.mass', round)).toBeLessThan(0.95 * whole);
  expect(await nodes(page)).toBe(before + 2);

  // The first Escape takes the points of an open outline away, the next one ends the tool.
  await page.getByTestId('draw-cut').click();
  await page.getByTestId('draw-polygon').click();
  await drag([[0.7, 0.6]]);
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('drawbar')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('drawbar')).toBeHidden();
  await run(page, { type: 'select', ids: [round, corners] });
  await page.getByTestId('tab-material').click();
  await page.getByTestId('inspector').getByTestId('field-physics.material').getByRole('button', { name: 'Material', exact: true }).click();
  await page.getByRole('option', { name: 'Rubber' }).click();
  for (const one of [round, corners]) await expect.poll(() => value('physics.density', one)).toBe(1100);
  await page.keyboard.press('Control+z');
  for (const one of [round, corners]) await expect.poll(() => value('physics.density', one)).toBe(650);

  await id(page, 'space-3d').click();
  await expect(page.getByTestId('tool-draw')).toBeHidden();
});

test('every format of the export window gives a real file', async ({ page }) => {
  await openStack(page);
  await run(page, { type: 'step', count: 20 });
  await page.keyboard.press('Control+e');
  const window = page.getByTestId('export-dialog');
  const starts: Record<string, (b: Buffer) => boolean> = {
    json: (b) => JSON.parse(b.toString()) !== null,
    glb: (b) => b.subarray(0, 4).toString() === 'glTF',
    usda: (b) => b.toString().startsWith('#usda 1.0'),
    usdz: (b) => b.subarray(0, 2).toString() === 'PK',
    ecs: (b) => JSON.parse(b.toString()) !== null,
    obj: (b) => b.subarray(0, 2).toString() === 'PK',
    stl: (b) => b.length > 84,
    png: (b) => b.subarray(1, 4).toString() === 'PNG',
    csv: (b) => b.toString().split('\n').length > 2,
  };
  const formats: { id: string }[] = await page.evaluate(() => (window as any).DimensionStudio.catalog().formats);
  expect(formats.length).toBeGreaterThanOrEqual(7);
  for (const { id: format } of formats) {
    await window.getByTestId(`format-${format}`).click();
    await expect(window.getByTestId('export-download')).toBeEnabled({ timeout: 20_000 });
    const [file] = await Promise.all([page.waitForEvent('download'), window.getByTestId('export-download').click()]);
    expect(starts[format]?.(readFileSync(await file.path())) ?? true, format).toBe(true);
  }
});

test('a link holds the whole scene, and a reload keeps the work', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await openStack(page);
  await id(page, 'scene-name').fill('My tower');
  await id(page, 'scene-name').press('Enter');
  await run(page, { type: 'add', kind: 'sphere', at: [1, 2, 0] });
  const { tree } = await state(page);
  await id(page, 'top-share').click();
  await expect(page.getByTestId('toast').filter({ hasText: 'Link copied' })).toBeVisible();
  const link = await page.evaluate(() => navigator.clipboard.readText());
  expect(new URL(link).search).toBe('');

  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });
  expect((await state(page)).tree).toHaveLength(tree.length);

  const other = await context.newPage();
  await other.goto(link.replace('#', '?backend=webgl2&tutorial=0#'));
  await expect(other.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });
  const opened = await state(other);
  expect(opened.name).toBe('My tower');
  expect(opened.tree.map((n) => n.name)).toEqual(tree.map((n) => n.name));
});

test('magnetic lift opens with the 3D field visible and lets the user hide it', async ({ page }) => {
  await open(page, 'start=3d&tutorial=0');
  await page.getByRole('menuitem', { name: 'File' }).click();
  await page.getByRole('menuitem', { name: 'Scenarios' }).click();
  await id(page, 'open-magnetic-lift').click();
  await expect.poll(async () => (await state(page)).name).toBe('Magnetic lift');
  await id(page, 'bar-physics').click();
  const lines = id(page, 'mark-field');
  await expect(lines).toHaveAttribute('aria-pressed', 'true');
  await lines.click();
  await expect(lines).toHaveAttribute('aria-pressed', 'false');
  await id(page, 'play').click();
  await expect.poll(async () => (await stats(page)).steps).toBeGreaterThan(10);
});

test('scenarios have a menu of their own, and one of 2D opens in 2D', async ({ page }) => {
  await open(page, 'start=3d&tutorial=0');
  await page.getByRole('menuitem', { name: 'File' }).click();
  await page.getByRole('menuitem', { name: 'Scenarios' }).click();
  await expect(id(page, 'open-rolling-race')).toBeVisible();
  await id(page, 'open-stone-arch').click();
  await expect.poll(async () => (await state(page)).name).toBe('Arch without mortar');
  expect((await state(page)).space).toBe('2d');
});

test('the start window opens scenes, and the tour can be followed to its end', async ({ page }) => {
  await open(page);
  const welcome = page.getByTestId('welcome');
  await expect(welcome).toBeVisible();
  const lists: Record<string, unknown[]> = await page.evaluate(() => (window as any).DimensionStudio.catalog());
  for (const list of ['presets', 'scenarios'])
    await expect(welcome.locator(`[data-list=${list}] .scene-card`)).toHaveCount(lists[list].length);
  await welcome.locator('[data-of="3d"] .scene-card').first().click();
  await page.getByTestId('invite-start').click();

  const card = page.getByTestId('tour');
  const solved = () => expect(card).toHaveClass(/solved/);
  const next = () => page.getByTestId('tour-next').click();
  await page.waitForTimeout(500);
  await id(page, 'add').click();
  await page.getByTestId('catalog').getByTestId('add-sphere').click();
  await solved();
  await next();
  await page.waitForTimeout(500);
  await id(page, 'play').click();
  await solved();
  await expect.poll(async () => (await state(page)).timeline.frames, { timeout: 20_000 }).toBeGreaterThan(10);
  for (const title of ['Click an object', 'All its properties', 'Cut it in two', 'Go back in time']) {
    await next();
    await expect(card).toContainText(title);
  }
  await page.waitForTimeout(500);
  await id(page, 'first').click();
  await solved();
  await next();
  await page.waitForTimeout(500);
  await id(page, 'debug').click();
  await page.getByTestId('show-island').click();
  await solved();
  await next();
  await next();
  await page.waitForTimeout(500);
  await id(page, 'space-2d').click();
  await solved();
  await next();
  await page.waitForTimeout(500);
  await id(page, 'export').click();
  await expect(page.getByTestId('export-dialog')).toBeVisible();
  await expect(card).toHaveCount(0);
});

test('renders a picture in the background and imports a dropped model', async ({ page }) => {
  await openStack(page);
  const width = await page.evaluate(() => (window as any).DimensionStudio.inspect('offline').sections.flatMap((s: any) => s.fields).map((f: any) => f.path));
  for (const [end, value] of [['width', 160], ['height', 100], ['samples', 4]] as const) await run(page, { type: 'set', path: width.find((p: string) => p.endsWith(end)), value });
  await page.keyboard.press('F12');
  await page.getByTestId('offline-start').click();
  await expect(page.getByTestId('offline-progress')).toContainText('4 of 4 samples', { timeout: 60_000 });
  const [picture] = await Promise.all([page.waitForEvent('download'), page.getByTestId('offline-save').click()]);
  expect(readFileSync(await picture.path()).readUInt32BE(16)).toBe(160);
  await page.keyboard.press('Escape');

  const before = await nodes(page);
  const data = await page.evaluateHandle(() => {
    const files = new DataTransfer();
    files.items.add(new File(['v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\nf 1 3 2\nf 1 2 4\nf 1 4 3\nf 2 3 4\n'], 'corner.obj'));
    return files;
  });
  await page.dispatchEvent('body', 'dragenter', { dataTransfer: data });
  await expect(page.getByTestId('drop')).toBeVisible();
  await page.dispatchEvent('body', 'drop', { dataTransfer: data });
  await expect.poll(() => nodes(page)).toBe(before + 1);
  await expect(page.getByTestId('toast').filter({ hasText: /ms|s\)/ })).toBeVisible();
});

test('shows the command that renders the scene on all cores', async ({ page }) => {
  await openStack(page);
  await id(page, 'export').click();
  await page.getByTestId('export-offline').click();
  const command = page.getByTestId('offline-command');
  await expect(command).toContainText(/^dimension-render \S+\.dimension\.json -o \S+\.png --size 1280x720 --samples 256 /);
  await run(page, { type: 'set', path: 'offline.samples', value: 64 });
  await run(page, { type: 'set', path: 'offline.integrator', value: 'photons' });
  await expect(command).toContainText('--samples 64 --integrator photons');
  await page.getByRole('radio', { name: 'Animation' }).click();
  await expect(command).toContainText('--frames 0..150 --fps 30');
  for (const width of [375, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    const above = (await page.getByRole('radio', { name: '60', exact: true }).boundingBox())!;
    expect((await command.boundingBox())!.y, `${width} pixels`).toBeGreaterThanOrEqual(above.y + above.height);
    if (width > 820) continue;
    const save = (await page.getByTestId('offline-file').boundingBox())!;
    const settings = (await page.locator('.offline .scroll').boundingBox())!;
    expect(settings.y, 'settings below the buttons').toBeGreaterThanOrEqual(save.y + save.height);
  }
  const [scene] = await Promise.all([page.waitForEvent('download'), page.getByTestId('offline-file').click()]);
  expect(await command.textContent()).toContain(scene.suggestedFilename());
  expect(JSON.parse(readFileSync(await scene.path(), 'utf8')).offline.samples).toBe(64);
});

test('digs in a terrain with the brush, and shows the view path traced', async ({ page }) => {
  test.slow();
  // Small and coarse, because the browser of the tests draws and traces on the same few cores.
  await page.setViewportSize({ width: 900, height: 420 });
  await open(page, 'start=3d&tutorial=0');
  await run(page, { type: 'add', kind: 'terrain', at: [0, 0, 0], set: { 'shape.land': 'flat', 'shape.cells': 48 } });
  await run(page, { type: 'view', name: 'top' });
  await page.waitForTimeout(500);
  const box = (await id(page, 'canvas').boundingBox())!;
  const [x, y] = [box.width / 2, box.height / 2];
  const height = () => page.evaluate(([a, b]) => (window as any).DimensionStudio.studio.place(a, b)[1], [x, y]);
  const flat = await height();
  await page.keyboard.press('b');
  const drag = async () => {
    await page.mouse.move(box.x + x - 30, box.y + y);
    await page.mouse.down();
    await page.mouse.move(box.x + x + 30, box.y + y, { steps: 3 });
    await page.mouse.up();
  };
  await drag();
  const raised = await height();
  expect(raised).toBeGreaterThan(flat + 0.02);
  await page.keyboard.down('Control');
  await drag();
  await page.keyboard.up('Control');
  expect(await height()).toBeLessThan(raised - 0.02);

  await run(page, { type: 'set', path: 'offline.samples', value: 2 });
  await page.keyboard.press('7');
  const traced = page.getByTestId('traced');
  await expect(page.getByTestId('traced-note')).toHaveText('2 / 2', { timeout: 60_000 });
  await expect(traced).toHaveClass(/shown/);
  await run(page, { type: 'select', ids: [] });
  await page.waitForTimeout(200);
  await expect(traced).toHaveClass(/shown/);
  // The old picture goes at the next frame. A new one, which only turns the scene, takes longer than two.
  const shown = await traced.evaluate(async (canvas) => {
    (window as any).DimensionStudio.run({ type: 'view', name: 'front' });
    for (let i = 0; i < 2; i += 1) await new Promise(requestAnimationFrame);
    return canvas.classList.contains('shown');
  });
  expect(shown).toBe(false);
  await expect(page.getByTestId('traced-note')).toHaveText('2 / 2', { timeout: 60_000 });
  await expect(traced).toHaveClass(/shown/);
  await page.keyboard.press('7');
  await expect(traced).toHaveCount(0);
});

test('everything can be reached on a phone', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 });
  await openStack(page);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(375);
  const canvas = (await id(page, 'canvas').boundingBox())!;
  expect(canvas.height).toBeGreaterThan(400);
  await id(page, 'play').click();
  await expect.poll(async () => (await state(page)).playing).toBe(true);
  await id(page, 'top-side').click();
  await expect(page.getByRole('treeitem').first()).toBeInViewport();
  await page.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(page.getByRole('treeitem').first()).not.toBeInViewport();
  await id(page, 'burger').click();
  await page.getByRole('menuitem', { name: 'File' }).click();
  await page.getByTestId('do-export').click();
  const box = (await page.getByTestId('export-dialog').boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(375);
});

type Field = { path: string; label: string; value: unknown };
const field = (page: Page, tab: string, path: string, of?: number): Promise<Field> =>
  page.evaluate(([t, p, i]) => JSON.parse((window as any).DimensionStudio.studio.inspect(t, i ?? undefined)).sections.flatMap((s: any) => s.fields).find((f: any) => f.path === p), [tab, path, of] as const);
const stats = (page: Page) => page.evaluate(() => (window as any).DimensionStudio.stats());

test('the physics panel changes solver, gravity and quality while the simulation runs', async ({ page }) => {
  await openStack(page);
  await page.getByTestId('play').click();
  await page.getByTestId('bar-physics').click();
  const panel = page.getByTestId('physics');
  await expect(panel).toBeVisible();
  const steps = async () => (await stats(page)).steps as number;
  const goesOn = async () => { const now = await steps(); expect(now).toBeGreaterThan(10); await expect.poll(steps).toBeGreaterThan(now); };

  await expect.poll(steps).toBeGreaterThan(10);
  const solver = (await field(page, 'world', 'world.solver')).value;
  await panel.getByTestId('physics-solver').getByRole('button').first().click();
  await page.getByRole('option', { selected: false }).first().click();
  await expect.poll(async () => (await field(page, 'world', 'world.solver')).value).not.toBe(solver);
  await goesOn();
  await panel.getByTestId('planets').getByRole('radio', { name: 'Moon' }).click();
  await expect.poll(async () => (await field(page, 'world', 'world.gravity')).value).toEqual([0, expect.closeTo(-1.62, 2), 0]);
  await panel.getByTestId('quality').getByRole('radio', { name: 'Precise' }).click();
  await expect(panel.getByTestId('quality').getByRole('radio', { name: 'Precise' })).toHaveAttribute('aria-checked', 'true');
  // The tab with all settings has the same three buttons and marks the same one.
  await page.getByTestId('tab-world').click();
  const choice = (name: string) => page.getByTestId('inspector').getByRole('button', { name, exact: true });
  await expect(choice('Precise')).toHaveAttribute('aria-pressed', 'true');
  await choice('Fast').click();
  await expect(choice('Fast')).toHaveAttribute('aria-pressed', 'true');
  await expect(choice('Precise')).toHaveAttribute('aria-pressed', 'false');
  await expect(panel.getByTestId('quality').getByRole('radio', { name: 'Fast' })).toHaveAttribute('aria-checked', 'true');
  await choice('Precise').click();
  await goesOn();
  // The properties on the right follow, although the simulation runs. So does the quality for another solver.
  const rate = page.getByTestId('inspector').getByTestId('field-world.rate').locator('input').last();
  await expect(rate).toHaveValue('120');
  await run(page, { type: 'set', path: 'world.solver', value: solver });
  await expect(panel.getByTestId('quality').getByRole('radio', { name: 'Precise' })).toHaveAttribute('aria-checked', 'true');
  await run(page, { type: 'set', path: 'world.rate', value: 90 });
  await expect(rate).toHaveValue('90');
  await goesOn();
  await panel.getByTestId('mark-contacts').click();
  await expect(panel.getByTestId('mark-contacts')).toHaveAttribute('aria-pressed', 'true');

  // It stays open, also in the other space, with what that space has.
  await page.getByTestId('space-2d').click();
  await expect(panel.getByTestId('planets').getByRole('radio', { name: 'Earth' })).toHaveAttribute('aria-checked', 'true');
  await page.keyboard.press('m');
  await expect(panel).toBeHidden();
});

test('goes back to the page one came from, and both scenes are there on return', async ({ page }) => {
  await page.goto('/editor/../index.html');
  await page.evaluate(() => { location.href = '/editor/?backend=webgl2&tutorial=0&start=3d'; });
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });
  await run(page, { type: 'add', kind: 'torus', name: 'Kept ring' });
  await run(page, { type: 'space', space: '2d' });
  await run(page, { type: 'add', kind: 'circle', name: 'Kept disc' });
  await page.getByTestId('way-back').click();
  await expect(page).toHaveURL(/index\.html$/);

  await open(page, 'tutorial=0');
  const names = async () => (await state(page)).tree.map((n) => n.name);
  expect((await state(page)).space).toBe('2d');
  expect(await names()).toContain('Kept disc');
  await run(page, { type: 'space', space: '3d' });
  expect(await names()).toContain('Kept ring');
  await page.keyboard.press('Shift+N');
  await expect.poll(names).not.toContain('Kept ring');
  await page.keyboard.press('Control+z');
  await expect.poll(names).toContain('Kept ring');
});

test('the recording can be switched off, and the track is scrubbed by pointer and keys', async ({ page }) => {
  await openStack(page);
  const record = page.getByTestId('time-record');
  await expect(record).toHaveAttribute('aria-checked', 'true');
  await record.click();
  await run(page, { type: 'step', count: 20 });
  expect(await stats(page)).toMatchObject({ frames: 0, recording_bytes: 0 });
  // The choice holds for the other space and for the next visit.
  await page.getByTestId('space-2d').click();
  await expect(record).toHaveAttribute('aria-checked', 'false');
  await open(page, 'start=3d&tutorial=0');
  await expect(record).toHaveAttribute('aria-checked', 'false');
  await record.click();
  await expect(record).toHaveAttribute('aria-checked', 'true');

  await run(page, { type: 'add', kind: 'box', at: [0, 3, 0] });
  await run(page, { type: 'step', count: 240 });
  await expect(page.getByTestId('recording-bytes')).toContainText('192 MB');
  const box = (await page.getByTestId('track').boundingBox())!;
  const at = (part: number) => [box.x + box.width * part, box.y + box.height / 2] as const;
  await page.mouse.move(...at(0.5));
  await expect(page.getByTestId('track-time')).toHaveText(/^(1\.9|2\.0)\d s$/);
  await page.mouse.down();
  await page.mouse.move(...at(0.25), { steps: 5 });
  await expect.poll(async () => Math.abs((await state(page)).timeline.frame - 60)).toBeLessThan(3);
  await page.mouse.up();
  const { frame } = (await state(page)).timeline;
  await page.getByTestId('canvas').first().focus();
  await page.keyboard.press('ArrowLeft');
  await expect.poll(async () => (await state(page)).timeline.frame).toBe(frame - 1);
  await page.keyboard.press('Shift+ArrowRight');
  await expect.poll(async () => (await state(page)).timeline.frame).toBe(frame + 9);

  // Looks leave the past alone. A new body goes on from the shown moment.
  const { tree } = await state(page);
  await run(page, { type: 'show', id: tree.at(-1)!.id, value: false });
  expect((await state(page)).timeline).toMatchObject({ mode: 'replay', frame: frame + 9 });
  await run(page, { type: 'add', kind: 'sphere', at: [2, 3, 0] });
  const { timeline } = await state(page);
  expect(timeline.mode).toBe('live');
  expect(timeline.frames).toBeLessThan(frame + 12);
});

test('looks through the camera, shows its picture, and flies', async ({ page }) => {
  await openStack(page);
  await page.getByTestId('view-camera-picture').click();
  const picture = page.getByTestId('camera-picture');
  await expect(picture).toBeVisible();
  await page.getByTestId('camera-here').click();
  await expect.poll(async () => (await state(page)).tree.filter((n) => n.kind === 'camera').length).toBe(1);
  const colors = () => picture.locator('canvas').evaluate((c: HTMLCanvasElement) => new Set(c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data).size);
  await expect.poll(colors, { timeout: 20_000 }).toBeGreaterThan(20);
  await page.getByTestId('view-camera').click();
  await expect(page.getByTestId('view-camera')).toHaveAttribute('aria-pressed', 'true');
  await page.getByTestId('view-camera').click();
  await expect(page.getByTestId('view-camera')).toHaveAttribute('aria-pressed', 'false');

  const { body } = await oneBody(page);
  const where = () => page.evaluate((i) => [...(window as any).DimensionStudio.studio.project(i)] as number[], body.id);
  const before = await where();
  const view = (await page.getByTestId('canvas').first().boundingBox())!;
  await page.mouse.move(view.x + 200, view.y + 300);
  await page.mouse.down({ button: 'right' });
  await page.keyboard.down('d');
  await expect.poll(async () => (await where())[0]).toBeLessThan(before[0] - 20);
  await page.keyboard.up('d');
  await page.mouse.up({ button: 'right' });
  // The key flew, it did not choose a tool, and no menu opens.
  expect((await state(page)).tool).toBe('select');
  await expect(page.getByTestId('context-menu')).toHaveCount(0);
  await page.getByTestId('view-fly').click();
  await expect(page.getByTestId('hint')).toContainText('Flying');
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('hint')).not.toContainText('Flying');
});

test('a car gets a LiDAR, a camera and SLAM from the menu, and draws a map', async ({ page }) => {
  await open(page, 'start=3d&tutorial=0');
  await expect(page.getByTestId('view-map-picture')).toBeHidden();
  await run(page, { type: 'add', kind: 'box', at: [3, 0, 0] });
  await run(page, { type: 'select', ids: [] });
  await id(page, 'add').click();
  const catalog = page.getByTestId('catalog');
  for (const kind of ['car', 'lidar', 'camera', 'slam']) await catalog.getByTestId(`add-${kind}`).click();
  await page.keyboard.press('Escape');
  const { tree } = await state(page);
  const [car, lidar] = ['car', 'lidar'].map((kind) => tree.find((n) => n.kind === kind)!);
  expect(tree.filter((n) => n.parent === car.id).map((n) => n.kind)).toEqual(['lidar', 'camera', 'slam']);

  // What it sees from its place is on the map at once.
  const map = page.getByTestId('map-picture');
  await expect(map).toBeVisible();
  const colors = () => map.locator('canvas').evaluate((c: HTMLCanvasElement) => new Set(new Uint32Array(c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data.buffer)).size);
  await expect.poll(colors).toBeGreaterThan(3);
  await run(page, { type: 'step', count: 240 });
  const report = await page.evaluate(() => JSON.parse((window as any).DimensionStudio.studio.maps())[0]);
  expect(report.key_frames).toBeGreaterThan(3);
  expect(report.error).toBeLessThan(0.2);

  // The settings of a sensor act while the car drives.
  await run(page, { type: 'play' });
  await run(page, { type: 'select', ids: [lidar.id] });
  await id(page, 'tab-object').click();
  const range = page.getByTestId('inspector').getByRole('spinbutton', { name: 'Range' });
  await range.fill('5');
  await range.press('Enter');
  await expect.poll(async () => (await field(page, 'object', 'lidar.range', lidar.id)).value).toBe(5);
  expect((await state(page)).playing).toBe(true);

  await page.getByTestId('map-settings').click();
  await expect.poll(async () => (await state(page)).selection).toEqual([tree.find((n) => n.kind === 'slam')!.id]);
  await page.getByTestId('view-map-picture').click();
  await expect(map).toBeHidden();
});

test('the right button opens its menu at the release, whenever the system asks for it', async ({ page }) => {
  await openStack(page);
  const { body, x, y } = await oneBody(page);
  // Linux and macOS send `contextmenu` at the press, Windows after the release. Here the test sends it.
  await page.evaluate(() => addEventListener('contextmenu', (e) => { if (e.isTrusted) { e.preventDefault(); e.stopImmediatePropagation(); } }, true));
  const ask = () => page.getByTestId('canvas').first().evaluate((c, [clientX, clientY]) => { c.dispatchEvent(new PointerEvent('contextmenu', { bubbles: true, cancelable: true, clientX, clientY, button: 2 })); }, [x, y]);
  const menu = page.getByTestId('context-menu');
  const press = async (early: boolean, during = async () => {}) => {
    await page.mouse.move(x, y);
    await page.mouse.down({ button: 'right' });
    if (early) await ask();
    await expect(menu).toHaveCount(0);
    await during();
    await page.mouse.up({ button: 'right' });
    if (!early) await ask();
  };
  for (const early of [true, false]) {
    await run(page, { type: 'select', ids: [] });
    await press(early);
    await expect(menu.getByRole('menuitem', { name: 'Duplicate' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(menu).toHaveCount(0);
  }
  const where = () => page.evaluate((i) => (window as any).DimensionStudio.studio.project(i)[0] as number, body.id);
  for (const early of [true, false]) {
    const before = await where();
    await press(early, async () => {
      await page.keyboard.down('d');
      await expect.poll(where).toBeLessThan(before - 20);
      await page.keyboard.up('d');
    });
    await page.waitForTimeout(200);
    await expect(menu).toHaveCount(0);
  }
  // The menu key asks without any button.
  await ask();
  await expect(menu).toBeVisible();
});

test('groups, hides and deletes many objects at once, and the tree stays small', async ({ page }) => {
  await open(page, 'start=3d&tutorial=0');
  const before = await nodes(page);
  await page.evaluate(() => (window as any).DimensionStudio.run({ type: 'batch', commands: Array.from({ length: 300 }, (_, i) => ({ type: 'add', kind: 'box', at: [(i % 20) * 1.2, 0, Math.floor(i / 20) * 1.2] })) }));
  await expect(page.getByTestId('tree-count')).toHaveText(String(before + 300));
  const rows = page.getByRole('treeitem');
  expect(await rows.count()).toBeLessThan(90);
  // Rows come and go while the tree scrolls, so they are found by name.
  await page.getByTestId('tree').evaluate((tree) => { tree.scrollTop = 0; });
  const names = (await state(page)).tree.filter((n) => n.name.startsWith('Box')).map((n) => n.name);
  const row = (i: number) => page.getByRole('treeitem', { name: names[i], exact: true });
  await row(0).click();
  await row(5).click({ modifiers: ['Shift'] });
  await row(2).click({ modifiers: ['Control'] });
  await expect.poll(async () => (await state(page)).selection.length).toBe(5);
  await page.keyboard.press('Control+g');
  const group = async () => (await state(page)).tree.find((n) => n.kind === 'group');
  await expect.poll(async () => !!(await group())).toBe(true);
  const { id: made } = (await group())!;
  expect((await state(page)).tree.filter((n) => n.parent === made)).toHaveLength(5);
  await page.keyboard.press('Control+Shift+G');
  await expect.poll(async () => !!(await group())).toBe(false);
  expect((await state(page)).selection).toHaveLength(5);

  await page.keyboard.press('Escape');
  await expect.poll(async () => (await state(page)).selection.length).toBe(0);
  const all = (await state(page)).tree.filter((n) => n.name.startsWith('Box')).map((n) => n.id);
  await run(page, { type: 'select', ids: all });
  await page.keyboard.press('Shift+H');
  await expect.poll(async () => (await state(page) as any).tree.filter((n: any) => !n.visible).length).toBe(300);
  await page.keyboard.press('Delete');
  await expect.poll(() => nodes(page)).toBe(before);
  await page.keyboard.press('Control+z');
  await expect.poll(() => nodes(page)).toBe(before + 300);
});

test('the window of shortcuts knows every command and opens from a link', async ({ page }) => {
  await page.goto('/editor/?backend=webgl2&start=3d&tutorial=0#shortcuts');
  const window = page.getByTestId('shortcuts');
  await expect(window).toBeVisible({ timeout: 30_000 });
  await page.getByTestId('shortcut-search').fill('ctrl+g');
  await expect(window.locator('li:visible')).toHaveCount(1);
  await expect(window.locator('li:visible')).toContainText('Group');
  await page.getByTestId('shortcut-search').fill('fracture');
  await expect(window.locator('li:visible')).toContainText(['Fracture']);
  await page.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(page).not.toHaveURL(/#shortcuts/);
  await page.keyboard.press('?');
  await expect(window).toBeVisible();
});

test('shows the time of each part of a frame, and the UV map next to the material', async ({ page }) => {
  await openStack(page);
  await page.getByTestId('perf').click();
  await expect(page.getByTestId('cost-step')).toContainText(/\d ms/);
  await expect(page.getByTestId('cost-draw')).toContainText(/\d ms/);
  await page.keyboard.press('Escape');
  const { tree } = await state(page);
  await run(page, { type: 'select', ids: [tree.find((n) => n.name.startsWith('Box'))!.id] });
  await page.getByTestId('tab-material').click();
  const map = page.getByTestId('uv-map');
  await map.scrollIntoViewIfNeeded();
  const picture = () => map.evaluate((c: HTMLCanvasElement) => c.toDataURL());
  const before = await picture();
  await map.hover();
  await page.mouse.wheel(0, -300);
  await expect.poll(picture).not.toBe(before);
  await page.getByTestId('uv-fit').click();
  await expect.poll(picture).toBe(before);
  // The texture has the color that it has on the object.
  const redness = () => map.evaluate((c: HTMLCanvasElement) => c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data.reduce((sum, v, i) => sum + [v, 0, -v, 0][i % 4], 0) / (c.width * c.height));
  await page.evaluate(() => { const { run, catalog } = (window as any).DimensionStudio; run({ type: 'texture', recipe: catalog().textures.find((t: any) => t.id === 'concrete').recipe }); });
  await expect.poll(picture).not.toBe(before);
  expect(await redness()).toBeLessThan(20);
  await run(page, { type: 'set', id: (await state(page)).selection[0], path: 'material.color', value: '#e04020' });
  await expect.poll(redness).toBeGreaterThan(40);
});

test('a large UV map opens beside the viewport and marks the same triangle there', async ({ page }) => {
  await openStack(page);
  const { x, y } = await oneBody(page);
  await page.getByTestId('tab-material').click();
  const whole = (await id(page, 'canvas').boundingBox())!.width;
  await page.getByTestId('open-uv').click();
  const view = page.getByTestId('uv-view');
  await expect(view).toBeVisible();
  await expect(page.getByTestId('uv-map')).toHaveCount(0);
  await expect.poll(async () => (await id(page, 'canvas').boundingBox())!.width).toBeLessThan(whole / 2);
  const left = (await id(page, 'canvas').boundingBox())!;
  expect(left.x + left.width).toBeLessThanOrEqual((await view.boundingBox())!.x);

  // How much of a canvas has the yellow of the mark.
  const yellow = (name: string) => page.evaluate((n) => {
    const from = document.querySelector<HTMLCanvasElement>(`canvas[data-testid="${n}"]`)!;
    const copy = document.createElement('canvas');
    [copy.width, copy.height] = [from.width, from.height];
    if (n === 'canvas') (window as any).DimensionStudio.studio.draw();
    const g = copy.getContext('2d')!;
    g.drawImage(from, 0, 0);
    const { data } = g.getImageData(0, 0, copy.width, copy.height);
    let count = 0;
    for (let i = 0; i < data.length; i += 4) count += Number(data[i] > 200 && data[i + 1] > 150 && data[i] - data[i + 2] > 70 && data[i + 3] > 200);
    return count / (copy.width * copy.height);
  }, name);
  const note = page.getByTestId('uv-note');
  const [map, scene] = [await yellow('uv-large'), await yellow('canvas')];
  await page.mouse.click(left.x + left.width / 2, y);
  await expect(note).toHaveText(/^Triangle \d+\. 6 sides share this place/);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect.poll(() => yellow('uv-large')).toBeGreaterThan(map + 0.005);
  await expect.poll(() => yellow('canvas')).toBeGreaterThan(scene + 0.002);

  // The sides of a box lie over each other on its map, so the next click there finds another one.
  const first = await note.textContent();
  await page.getByTestId('uv-large').click();
  await expect(note).not.toHaveText(first!);
  const second = await note.textContent();
  await page.getByTestId('uv-large').click();
  await expect(note).not.toHaveText(second!);

  await page.keyboard.press('Escape');
  await expect(view).toBeHidden();
  await expect(page.getByTestId('uv-map')).toBeVisible();
  expect((await state(page)).selection).toHaveLength(1);
  await expect.poll(() => yellow('canvas')).toBeLessThanOrEqual(scene + 0.002);
  await page.keyboard.press('u');
  await expect(view).toBeVisible();
  expect(x).toBeGreaterThan(0);
});

test('one switch lets several bodies of the 2D space pass through everything', async ({ page }) => {
  await open(page, 'start=2d&tutorial=0');
  const made: number[] = [];
  for (const x of [-2, 0, 2]) made.push(...(await run(page, { type: 'add', kind: 'rectangle', at: [x, 0, 0] })).ids);
  await run(page, { type: 'select', ids: made.slice(0, 2) });
  await page.getByTestId('tab-physics').click();
  const collide = page.getByTestId('inspector').getByRole('switch', { name: 'Collides' });
  await expect(collide).toHaveAttribute('aria-checked', 'true');
  const all = () => Promise.all(made.map(async (i) => (await field(page, 'physics', 'physics.collides', i)).value));
  await collide.click();
  await expect.poll(all).toEqual([false, false, true]);
  await page.keyboard.press('Control+z');
  await expect.poll(all).toEqual([true, true, true]);
  // The menu does the same.
  await page.keyboard.press('Control+k');
  await page.keyboard.type('collision');
  await page.keyboard.press('Enter');
  await expect.poll(all).toEqual([false, false, true]);
  await expect(collide).toHaveAttribute('aria-checked', 'false');
});

test('the card for new people makes room when an object is selected', async ({ page }) => {
  await open(page, 'start=3d');
  await expect(page.getByTestId('invite')).toBeVisible();
  await run(page, { type: 'add', kind: 'box' });
  await expect.poll(async () => (await state(page)).selection.length).toBe(1);
  await expect(page.getByTestId('invite')).toHaveCount(0);
});

test('several rows are dragged into a group and out again', async ({ page }) => {
  await openStack(page);
  const boxes = (await state(page)).tree.filter((n) => n.name.startsWith('Box'));
  await run(page, { type: 'group', ids: boxes.slice(0, 2).map((n) => n.id) });
  const group = (await state(page)).tree.find((n) => n.kind === 'group')!;
  const held = async () => (await state(page)).tree.filter((n) => n.parent === group.id).length;
  const row = (n: Node) => page.getByRole('treeitem', { name: n.name, exact: true });
  await row(boxes[3]).click();
  await row(boxes[4]).click({ modifiers: ['Control'] });
  await row(boxes[3]).dragTo(row(group));
  await expect.poll(held).toBe(4);
  await row(boxes[4]).dragTo(row(boxes[5]));
  await expect.poll(held).toBe(2);
  await page.keyboard.press('Control+z');
  await expect.poll(held).toBe(4);
});

test('an object gets its own shading, and clouds have settings', async ({ page }) => {
  await openStack(page);
  const canvas = async () => (await id(page, 'canvas').screenshot()).toString('base64');
  const body = (await state(page)).tree.find((n) => n.group === 'rigid')!;
  await run(page, { type: 'select', ids: [body.id] });
  await id(page, 'tab-material').click();
  const shading = page.getByTestId('inspector').getByRole('button', { name: 'Shading' });
  await expect(shading).toHaveText(/scene/i);
  const before = await canvas();
  await shading.click();
  await page.getByRole('listbox', { name: 'Shading' }).getByRole('option', { name: 'Hatching' }).click();
  await expect.poll(async () => (await field(page, 'material', 'material.shading')).value).toBe('hatching');
  expect((await field(page, 'render', 'render.shading')).value).toBe('pbr');
  await expect.poll(canvas).not.toBe(before);

  await run(page, { type: 'add', kind: 'cloud', at: [3, 0, 0] });
  await id(page, 'tab-object').click();
  await expect(page.getByTestId('inspector').getByText('Wind', { exact: true })).toBeVisible();
});

test('the sky gets sharp while nothing moves', async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, 'start=3d&tutorial=0');
  const isReady = () => page.evaluate(() => {
    const stats = (window as any).DimensionStudio.stats();
    return (typeof stats === 'string' ? JSON.parse(stats) : stats).sky_ready;
  });
  await run(page, { type: 'set', path: 'sky.preset', value: 'studio' });
  await expect.poll(isReady).toBe(false);
  await expect.poll(isReady, { timeout: 90_000 }).toBe(true);
});

test('all skies one after the other leave the scene as it is', async ({ page }) => {
  test.setTimeout(120_000);
  await openStack(page);
  const before = await nodes(page);
  const skies = await page.evaluate(() => (window as any).DimensionStudio.catalog().skies.map((sky: any) => sky.id ?? sky.value ?? sky));
  expect(skies.length).toBeGreaterThan(7);
  for (const sky of skies) {
    await run(page, { type: 'set', path: 'sky.preset', value: sky });
    await page.waitForTimeout(1500);
  }
  expect(await nodes(page)).toBe(before);
  await expect(page.getByTestId('no-gpu')).toHaveCount(0);
});

test('GPU rain updates Studio bodies and stops on reset', async ({ page }) => {
  await open(page, 'start=gpu-rain&tutorial=0');
  const heights = () => page.evaluate(() => {
    const bodies = JSON.parse((window as any).DimensionStudio.studio.bodies());
    return bodies.map((body: { position: number[] }) => body.position[1]);
  });
  const initial = await heights();
  expect(initial).toHaveLength(512);
  await id(page, 'bar-simulation').click();
  await id(page, 'do-gpu').click();
  const hardware = await page.evaluate(async () => {
    const adapter = await (navigator as any).gpu?.requestAdapter();
    return adapter && !(adapter.info?.isFallbackAdapter ?? adapter.isFallbackAdapter);
  });
  if (!hardware) {
    await expect(page.getByRole('alert')).toContainText('WebGPU');
    expect((await state(page)).playing).toBe(false);
    expect(await heights()).toEqual(initial);
    return;
  }
  await expect.poll(() => page.evaluate(() => (window as any).DimensionStudio.stats().gpu_contacts), { timeout: 60_000 }).toBeGreaterThan(0);
  const fallen = await heights();
  expect(Math.min(...fallen)).toBeGreaterThan(0);
  expect(Math.min(...fallen)).toBeLessThan(0.3);
  await run(page, { type: 'reset' });
  await page.evaluate(() => new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
  expect(await heights()).toEqual(initial);
});

for (const space of ['2d', '3d']) {
  test(`sculpt during playback, cancel, undo and reopen in ${space}`, async ({ page }) => {
    test.slow();
    await open(page, `start=${space}&tutorial=0`);
    const flat = space === '2d';
    await run(page, flat
      ? { type: 'add', kind: 'hills', at: [0, 0, 0] }
      : { type: 'add', kind: 'terrain', at: [0, 0, 0], set: { 'shape.land': 'flat', 'shape.cells': 48 } });
    const [target] = (await state(page)).selection;
    if (!flat) await run(page, { type: 'view', name: 'top' });
    await run(page, { type: 'view', name: 'focus' });
    await page.keyboard.press('b');
    await expect.poll(async () => (await state(page)).tool).toBe('sculpt');
    const profile = () => page.evaluate(() => new TextDecoder().decode(
      (window as any).DimensionStudio.studio.exportFile('profile_csv', '{}')));
    const original = await profile();
    await page.waitForTimeout(500);
    const box = (await id(page, 'canvas').boundingBox())!;
    const x = box.x + box.width / 2;
    let y = box.y + box.height / 2;
    // Find the surface using the same feedback a user sees on hover.
    for (const offset of [0, -1, 1, -2, 2, -3, 3, -4, 4]) {
      y = box.y + box.height / 2 + offset * box.height / 24;
      await page.mouse.move(x, y);
      if (await id(page, 'readout').isVisible()) break;
    }
    await expect(id(page, 'readout')).toContainText('Elevation');
    const stroke = async (cancel: boolean) => {
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(x + 45, y, { steps: 6 });
      if (cancel) await page.keyboard.press('Escape');
      await page.mouse.up();
    };
    if (!(await state(page)).playing) await run(page, { type: 'play' });
    await stroke(true);
    expect(await profile()).toBe(original);
    await stroke(false);
    expect((await state(page)).playing).toBe(true);
    const changed = await profile();
    expect(changed).not.toBe(original);
    await run(page, { type: 'play' });
    await page.keyboard.press('Control+z');
    expect(await profile()).toBe(original);
    await run(page, { type: 'redo' });
    expect(await profile()).toBe(changed);
    const [file] = await Promise.all([page.waitForEvent('download'), page.keyboard.press('Control+s')]);
    const json = JSON.parse(readFileSync(await file.path(), 'utf8'));
    await run(page, { type: 'load', json });
    await run(page, { type: 'select', ids: [target] });
    await page.getByRole('menuitem', { name: 'File' }).click();
    const [csv] = await Promise.all([
      page.waitForEvent('download'),
      page.getByRole('menuitem', { name: 'Export selected profile as CSV' }).click(),
    ]);
    const data = readFileSync(await csv.path());
    expect(data.toString()).toBe(changed);
    await id(page, 'bar-object').click();
    await id(page, 'do-clear-profile').click();
    expect(await profile()).toBe(original);
    await id(page, 'bar-file').click();
    const [chooser] = await Promise.all([page.waitForEvent('filechooser'), id(page, 'do-import-profile').click()]);
    await chooser.setFiles({ name: csv.suggestedFilename(), mimeType: 'text/csv', buffer: data });
    await expect.poll(profile).toBe(changed);
  });
}
test('tablet pan and pinch sample both fingers together and finish on release', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await openStack(page);
  const result = await page.getByTestId('canvas').evaluate(async (canvas) => {
    const { studio } = (window as any).DimensionStudio;
    const wheel = studio.wheel.bind(studio);
    const deltas: number[] = [];
    studio.wheel = (delta: number, x: number, y: number) => {
      deltas.push(delta);
      wheel(delta, x, y);
    };
    // Synthetic pointers have no native capture.
    canvas.setPointerCapture = () => {};
    const rect = canvas.getBoundingClientRect();
    function touch(type: string, pointerId: number, x: number) {
      canvas.dispatchEvent(new PointerEvent(type, {
        pointerId, pointerType: 'touch', buttons: type === 'pointerup' ? 0 : 1,
        clientX: rect.left + x, clientY: rect.top + 100,
      }));
    }
    touch('pointerdown', 10, 100);
    touch('pointerdown', 11, 200);
    touch('pointermove', 10, 120);
    touch('pointermove', 11, 220);
    await new Promise(requestAnimationFrame);
    const pan = deltas.slice();
    touch('pointermove', 10, 110);
    touch('pointermove', 11, 230);
    touch('pointerup', 11, 230);
    touch('pointerup', 10, 110);
    await new Promise(requestAnimationFrame);
    return { pan, deltas };
  });
  expect(result).toEqual({ pan: [], deltas: [-60] });
});
test('the catalog mixes a scene in and opens a demo beside Studio', async ({ page }) => {
  await openStack(page);
  const before = await nodes(page);
  await id(page, 'add').click();
  await page.getByTestId('catalog').getByTestId('catalog-scenes').click();
  await page.getByTestId('catalog').getByTestId('scene-wrecking-ball').click();
  await expect.poll(() => nodes(page)).toBeGreaterThan(before);

  await id(page, 'add').click();
  await page.getByTestId('catalog').getByTestId('catalog-demos').click();
  await page.getByTestId('catalog').getByTestId('demo-bvh').click();
  await expect(page.getByTestId('demo-panel')).toBeVisible();
  await expect(page.getByTestId('demo-frame')).toHaveAttribute('src', /\/demos\/bvh\//);
  await page.getByTestId('demo-close').click();
  await expect(page.getByTestId('demo-panel')).toBeHidden();
});
