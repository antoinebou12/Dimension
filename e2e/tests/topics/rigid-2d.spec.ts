import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'rigid-2d-contact': 'rigid-2d', 'rigid-2d': 'rigid-2d', 'rigid-2d-islands': 'rigid-2d' });

/** Drags over the canvas. Points are shares of its size. */
async function drag(demo: Locator, from: [number, number], to: [number, number]) {
  const { x, y, width, height } = (await demo.locator('canvas').boundingBox())!;
  const { mouse } = demo.page();
  await mouse.move(x + from[0] * width, y + from[1] * height);
  await mouse.down();
  await mouse.move(x + to[0] * width, y + to[1] * height, { steps: 5 });
  await mouse.up();
}

test('rigid-2d-contact: an edge gives two points, a corner one, and a gap none', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rigid-2d', 'rigid-2d-contact');
  await expect(read('axes')).toHaveText('8');
  await expect(read('points')).toHaveText('2');
  await demo.getByRole('button', { name: 'Corner on edge' }).click();
  await expect(read('points')).toHaveText('1');
  // Eight axes, two edges, the cut and the points.
  const slider = demo.getByRole('slider', { name: /^Step/ });
  await expect(slider).toHaveAttribute('max', '12');
  await set(slider, '12');
  await expect(demo.locator('.caption')).toContainText('single point');
  await drag(demo, [0.54, 0.34], [0.54, 0.1]);
  await expect(read('points')).toHaveText('0');
});

test('rigid-2d: a cut halfway keeps the shape, and a cut through makes more', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rigid-2d', 'rigid-2d');
  await expect(read('bodies')).toHaveText('5');
  await demo.getByRole('button', { name: 'Cut halfway' }).click();
  await drag(demo, [0.5, 0.45], [0.5, 0.98]);
  await expect(demo.locator('.caption')).toContainText('slit');
  await expect(read('bodies')).toHaveText('5');
  await demo.getByRole('button', { name: 'Cut through' }).click();
  await drag(demo, [0.1, 0.78], [0.9, 0.78]);
  await expect.poll(async () => number(await read('bodies').textContent())).toBeGreaterThan(7);
});

test('rigid-2d-islands: towers fall asleep, and a throw wakes only one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rigid-2d', 'rigid-2d-islands');
  await expect(read('islands')).toHaveText('4');
  await expect(read('asleep')).toHaveText('13', { timeout: 15_000 });
  await drag(demo, [0.713, 0.835], [0.6, 0.75]);
  await expect.poll(async () => number(await read('asleep').textContent())).toBeLessThan(13);
  expect(number(await read('asleep').textContent())).toBeGreaterThanOrEqual(9);
});
