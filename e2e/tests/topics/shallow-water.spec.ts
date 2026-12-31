import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  'shallow-water': 'shallow-water',
  'shallow-water-dam': 'shallow-water',
  'shallow-water-river': 'shallow-water',
  'shallow-water-tsunami': 'shallow-water',
  'shallow-water-lake': 'shallow-water',
});

test('shallow-water: the flood covers land, and no water is lost on the way', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'shallow-water');
  const value = async (name: string) => number(await read(name).textContent());
  await expect(read('fastest')).toHaveText('calm');
  const [volume, wet] = [await read('volume').textContent(), await value('wet')];
  await demo.getByRole('button', { name: 'Break the dam' }).click();
  await expect(read('fastest')).toHaveText(/m\/s/);
  await expect.poll(() => value('wet'), { timeout: 40_000 }).toBeGreaterThan(wet + 3);
  expect(await read('volume').textContent()).toBe(volume);
});

test('shallow-water: the pointer pours water on dry land', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'shallow-water');
  const volume = async () => number((await read('volume').textContent())!.replaceAll(',', ''));
  const before = await volume();
  const box = (await demo.locator('canvas').boundingBox())!;
  await page.mouse.move(box.x + 0.6 * box.width, box.y + 0.5 * box.height);
  await page.mouse.down();
  await expect.poll(volume, { timeout: 20_000 }).toBeGreaterThan(before + 100);
  await page.mouse.up();
});

test('shallow-water: a ball of water falls into your own land', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'shallow-water');
  await demo.getByRole('button', { name: 'Your own land' }).click();
  await expect(read('fastest')).toHaveText('calm');
  const volume = async () => number((await read('volume').textContent())!.replaceAll(',', ''));
  const before = await volume();
  await demo.getByRole('button', { name: 'Drop a ball of water' }).click();
  const box = (await demo.locator('canvas').boundingBox())!;
  await page.mouse.click(box.x + 0.5 * box.width, box.y + 0.5 * box.height);
  // A ball with a radius of 7 meters.
  await expect.poll(volume, { timeout: 20_000 }).toBeGreaterThan(before + 1400);
  await expect(read('fastest')).toHaveText(/m\/s/);
});

test('shallow-water-dam: more cells and tilted lines come closer to the exact answer', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'shallow-water', 'shallow-water-dam');
  const error = async () => {
    await expect(read('time')).toHaveText('5.0 s', { timeout: 40_000 });
    return number(await read('error').textContent());
  };
  const first = await error();
  // Four ninths of two meters.
  await expect(read('exact')).toHaveText('0.89 m');
  await set(demo.getByRole('slider', { name: 'Cells' }), '5');
  await expect(read('time')).not.toHaveText('5.0 s');
  const fine = await error();
  expect(fine).toBeLessThan(0.5 * first);
  await demo.getByLabel('Tilted lines in the cells').uncheck();
  await expect(read('time')).not.toHaveText('5.0 s');
  expect(await error()).toBeGreaterThan(2 * fine);
});

test('shallow-water-river: the bump decides whether the river jumps', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'shallow-water', 'shallow-water-river');
  const value = async (name: string) => number(await read(name).textContent());
  // As fast as its waves on the top of the bump.
  expect(await value('over')).toBeGreaterThan(0.9);
  expect(await value('over')).toBeLessThan(1.15);
  expect(await value('fastest')).toBeGreaterThan(2);
  await expect(demo.locator('.caption')).toContainText('In the jump');
  await set(demo.getByRole('slider', { name: 'Height of the bump' }), '0');
  await set(demo.getByRole('slider', { name: 'Level at the end' }), '1.2');
  await expect(demo.locator('.caption')).toContainText('All of the water is slower than its waves', { timeout: 60_000 });
});

test('shallow-water-tsunami: the wave gets slower and higher near the coast', async ({ page }) => {
  test.slow();
  const { read } = await openDemo(page, 'shallow-water', 'shallow-water-tsunami');
  const value = async (name: string) => number(await read(name).textContent());
  await expect(read('speed')).toHaveText('713 km/h');
  await expect(read('now')).toHaveText('1.0 m');
  await expect.poll(() => value('now'), { timeout: 60_000 }).toBeGreaterThan(2);
  expect(await value('speed')).toBeLessThan(200);
});

test('shallow-water-lake: only one formula keeps the lake calm', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'shallow-water', 'shallow-water-lake');
  await expect(read('fastest')).toHaveText(/cm\/s/);
  await demo.getByRole('button', { name: 'One formula' }).click();
  // A hill that is higher than the water, too.
  await set(demo.getByRole('slider', { name: 'Height of the hill' }), '1.6');
  await expect(read('time')).toHaveText('3 s', { timeout: 20_000 });
  await expect(read('fastest')).toHaveText('calm');
  await expect(read('range')).toHaveText('0 cm');
});
