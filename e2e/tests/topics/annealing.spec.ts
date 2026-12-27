import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ annealing: 'annealing', 'annealing-speed': 'annealing' });

test('annealing: with few cities, it finds the best tour', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'annealing', 'annealing');
  await expect(read('best')).toHaveText('unknown');
  await set(demo.getByLabel('Cooling takes'), '2');
  await set(demo.getByRole('slider', { name: 'Cities' }), '8');
  await expect(demo).toContainText('Cold and done', { timeout: 15_000 });
  const best = number(await read('best').textContent());
  expect(best).toBeGreaterThan(1);
  expect(number(await read('annealing').textContent())).toBeLessThan(1.03 * best);
  expect(number(await read('greedy').textContent())).toBeGreaterThanOrEqual(best);
});

test('annealing: heat makes the tour long again', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'annealing', 'annealing');
  await set(demo.getByRole('slider', { name: 'Temperature' }), '0');
  await expect(demo).toContainText('Hot');
  await expect.poll(async () => number(await read('annealing').textContent())).toBeGreaterThan(12);
  expect(number(await read('greedy').textContent())).toBeLessThan(8);
  await set(demo.getByRole('slider', { name: 'Temperature' }), '-3');
  await expect(read('chance')).toHaveText('below 0.01%');
  await expect.poll(async () => number(await read('annealing').textContent())).toBeLessThan(8);
});

test('annealing: a click adds a city, and a drag moves one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'annealing', 'annealing');
  const count = demo.getByRole('slider', { name: 'Cities' });
  await demo.getByRole('button', { name: 'Circle' }).click();
  await set(count, '6');
  const canvas = demo.locator('canvas').first();
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  const middle = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.click(middle[0], middle[1]);
  await expect(count).toHaveValue('7');
  const before = number(await read('best').textContent());
  await page.mouse.move(middle[0], middle[1]);
  await page.mouse.down();
  await page.mouse.move(middle[0] + 0.48 * Math.min(box.width, box.height), middle[1] - 0.46 * box.height, { steps: 5 });
  await page.mouse.up();
  await expect(count).toHaveValue('7');
  await expect.poll(async () => number(await read('best').textContent())).not.toBe(before);
});

test('annealing-speed: with much time, annealing wins', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'annealing', 'annealing-speed');
  await expect(demo).toContainText('annealing is ahead', { timeout: 20_000 });
  expect(number(await read('gain').textContent())).toBeGreaterThan(3);
  await set(demo.getByLabel('Temperature at the start'), '-2.5');
  await expect(demo).toContainText('almost no difference', { timeout: 20_000 });
});
