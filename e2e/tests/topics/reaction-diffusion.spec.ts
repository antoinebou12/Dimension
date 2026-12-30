import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({ 'reaction-diffusion': 'reaction-diffusion', 'reaction-diffusion-place': 'reaction-diffusion' });

test('reaction-diffusion: drops grow, and at equal speed they die out', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'reaction-diffusion');
  const mean = async () => number(await read('v').textContent());
  await demo.getByRole('button', { name: 'Holes' }).click();
  await expect.poll(mean, { timeout: 20_000 }).toBeGreaterThan(0.1);
  await set(demo.getByRole('slider', { name: /^U spreads/ }), '1');
  await demo.getByRole('button', { name: 'New start' }).click();
  await expect(demo).toContainText('Nearly all V is gone', { timeout: 20_000 });
});

test('reaction-diffusion: the pointer and the space bar add V to a paused dish', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'reaction-diffusion');
  await demo.getByRole('button', { name: 'Pause' }).click();
  // In 3D, the keys turn the picture, and so does the pointer beside the dish.
  await demo.getByRole('button', { name: '2D' }).click();
  await page.waitForTimeout(1000);
  const canvas = demo.locator('canvas').first();
  const mean = async () => number(await read('v').textContent());
  const start = await mean();
  const box = (await canvas.boundingBox())!;
  await page.mouse.move(box.x + 0.2 * box.width, box.y + 0.2 * box.height);
  await page.mouse.down();
  await page.mouse.move(box.x + 0.8 * box.width, box.y + 0.3 * box.height, { steps: 5 });
  await page.mouse.up();
  await expect.poll(mean).toBeGreaterThan(start + 0.002);
  const painted = await snapshot(demo);
  await canvas.press('ArrowDown');
  await canvas.press('Space');
  await expect.poll(() => snapshot(demo)).not.toBe(painted);
});

test('reaction-diffusion: the dot on the map moves both sliders', async ({ page }) => {
  const { demo } = await openDemo(page, 'reaction-diffusion');
  const [feed, kill] = [/^Feed/, /^Kill/].map((name) => demo.getByRole('slider', { name }));
  const map = demo.getByRole('img', { name: /map of patterns/ });
  const box = (await map.boundingBox())!;
  await page.mouse.click(box.x + 0.3 * box.width, box.y + 0.3 * box.height);
  await expect.poll(async () => number(await feed.inputValue())).toBeGreaterThan(0.05);
  await expect.poll(async () => number(await kill.inputValue())).toBeLessThan(0.055);
  await expect(demo).toContainText('Your own settings');
});

test('reaction-diffusion-place: the middle of the drop runs out of V, and the bars add up', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'reaction-diffusion', 'reaction-diffusion-place');
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect.poll(async () => number(await read('v').textContent())).toBeGreaterThan(0.15);
  await expect.poll(async () => number(await read('v').textContent()), { timeout: 20_000 }).toBeLessThan(0.05);
  await demo.getByRole('button', { name: 'Pause' }).click();
  const values = (await demo.locator('.bar-value').allTextContents()).map(number);
  expect(values).toHaveLength(8);
  for (const i of [0, 4]) expect(Math.abs(values[i] + values[i + 1] + values[i + 2] - values[i + 3])).toBeLessThan(0.025);
});
