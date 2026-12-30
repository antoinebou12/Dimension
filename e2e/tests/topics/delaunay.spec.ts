import { test, expect, type Locator } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ delaunay: 'delaunay', 'delaunay-voronoi': 'delaunay', 'delaunay-flips': 'delaunay', 'delaunay-bowl': 'delaunay' });

/** The numbers of a demo by their names. */
async function numbers(read: (name: string) => Locator, ...names: string[]) {
  return Promise.all(names.map(async (name) => number(await read(name).textContent())));
}

test('delaunay: a new point replaces triangles, and their number follows from the border', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'delaunay');
  await demo.getByRole('slider', { name: /^Step/ }).press('End');
  await drawn(page);
  await expect(demo).toContainText('All circles are empty again');
  const [points, triangles, hull] = await numbers(read, 'points', 'triangles', 'hull');
  expect(points).toBe(9);
  expect(triangles).toBe(2 * points - 2 - hull);

  await demo.getByRole('button', { name: 'Add a point' }).click();
  await expect(demo).toContainText('Point 10 comes');
  await demo.getByRole('slider', { name: /^Step/ }).press('End');
  await drawn(page);
  const [more, now, border] = await numbers(read, 'points', 'triangles', 'hull');
  expect(more).toBe(10);
  expect(now).toBe(2 * more - 2 - border);
});

test('delaunay: a click adds a point, and a drag moves one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'delaunay');
  const step = demo.getByRole('slider', { name: /^Step/ });
  await step.press('End');
  const canvas = demo.locator('canvas');
  const box = (await canvas.boundingBox())!;
  await canvas.click({ position: { x: 0.52 * box.width, y: 0.42 * box.height } });
  await expect(demo).toContainText('Point 10 comes');
  await step.press('End');
  await expect(read('points')).toHaveText('10');

  // The panel shows the place of the point that was dragged.
  await demo.getByText('Move a point with sliders').click();
  await canvas.scrollIntoViewIfNeeded();
  const now = (await canvas.boundingBox())!;
  await page.mouse.move(now.x + 0.52 * now.width, now.y + 0.42 * now.height);
  await page.mouse.down();
  await page.mouse.move(now.x + 0.6 * now.width, now.y + 0.5 * now.height, { steps: 4 });
  await page.mouse.up();
  await drawn(page);
  await expect(read('points')).toHaveText('10');
  await expect(demo.getByRole('slider', { name: /^Point/ })).toHaveValue('10');
  const across = Number(await demo.getByRole('slider', { name: /^Left to right/ }).inputValue());
  expect(across).toBeCloseTo(0.2, 1);
});

test('delaunay: a point at the place of another one changes nothing', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'delaunay');
  await demo.getByRole('slider', { name: /^Step/ }).press('End');
  await demo.getByText('Move a point with sliders').click();
  const [which, across, up] = [/^Point/, /^Left to right/, /^Down to up/].map((name) => demo.getByRole('slider', { name }));
  for (const point of ['1', '9']) {
    await set(which, point);
    await set(across, '0.5');
    await set(up, '0.25');
  }
  await expect(demo).toContainText('exactly at the place of point 1');
  const [triangles, hull] = await numbers(read, 'triangles', 'hull');
  expect(triangles).toBe(2 * 8 - 2 - hull);
});

test('delaunay-bowl: each flip pushes the sheet down, until no point is below a plane', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'delaunay', 'delaunay-bowl');
  const flip = demo.getByRole('slider', { name: /^Flip/ });
  await flip.press('Home');
  const last = Number(await flip.getAttribute('max'));
  expect(last).toBeGreaterThan(3);
  let above = Infinity;
  for (let i = 0; i < last; i++) {
    await drawn(page);
    const [wrong, below, gap] = await numbers(read, 'wrong', 'below', 'gap');
    expect(wrong).toBeGreaterThan(0);
    expect(below).toBeGreaterThan(0);
    expect(gap).toBeLessThan(above);
    above = gap;
    await flip.press('ArrowRight');
  }
  for (let i = 0; i < 4; i++) {
    await drawn(page);
    expect(await numbers(read, 'wrong', 'below')).toEqual([0, 0]);
    await demo.getByRole('button', { name: 'Next triangle' }).click();
  }
});

test('delaunay-voronoi: Lloyd makes the cells even', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'delaunay', 'delaunay-voronoi');
  const [before] = await numbers(read, 'ratio');
  expect(before).toBeGreaterThan(5);
  await demo.getByRole('button', { name: 'Even out the points' }).click();
  await expect.poll(async () => number(await read('ratio').textContent()), { timeout: 20_000 }).toBeLessThan(2);
  await demo.getByRole('button', { name: 'Stop' }).click();
  await expect(demo.getByRole('button', { name: 'Even out the points' })).toBeVisible();
});

test('delaunay-voronoi: points on a grid and on a circle work, too', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'delaunay', 'delaunay-voronoi');
  const kind = demo.getByRole('combobox', { name: 'Points' });
  const count = demo.getByRole('slider', { name: /^Number of points/ });
  await set(count, '4');
  for (const [name, hull] of [['circle', 40], ['grid', NaN]] as const) {
    await set(kind, name);
    const [triangles, edges] = await numbers(read, 'triangles', 'edges');
    // Euler: points − sides + triangles is 1.
    expect(40 - edges + triangles).toBe(1);
    if (hull) expect(triangles).toBe(hull - 2);
  }
});

test('delaunay-flips: the smallest angle never falls', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'delaunay', 'delaunay-flips');
  const flip = demo.getByRole('slider', { name: /^Flip/ });
  await flip.press('Home');
  const last = Number(await flip.getAttribute('max'));
  expect(last).toBeGreaterThan(5);
  let before = 0;
  for (let i = 0; i <= last; i++) {
    await set(flip, String(i));
    const [angle] = await numbers(read, 'now');
    expect(angle).toBeGreaterThanOrEqual(before);
    before = angle;
  }
  const [start, end, broken] = await numbers(read, 'start', 'end', 'broken');
  expect(end).toBeGreaterThan(2 * start);
  expect(before).toBe(end);
  expect(broken).toBe(0);
  await expect(demo).toContainText('these are the Delaunay triangles');
});
