import { expect, test, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';

// Whole flows of Dimension Studio. The page has a small interface for tests: `DimensionStudio`.
type Node = { id: number; name: string; group: string; kind: string; parent: number | null };
type State = { space: string; name: string; tool: string; playing: boolean; selection: number[]; tree: Node[]; timeline: { mode: string; frame: number; frames: number; replays: number; markers: { kind: string }[] } };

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

test('cuts partly and completely, by command and by dragging a line', async ({ page }) => {
  test.slow();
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
  test.slow();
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

test('the start window opens scenes, and the tour can be followed to its end', async ({ page }) => {
  test.slow();
  await open(page);
  const welcome = page.getByTestId('welcome');
  await expect(welcome).toBeVisible();
  const presets: { id: string }[] = await page.evaluate(() => (window as any).DimensionStudio.catalog().presets);
  await expect(welcome.locator('.scene-card')).toHaveCount(presets.length);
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
