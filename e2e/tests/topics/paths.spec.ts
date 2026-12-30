import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ paths: 'paths', 'paths-draw': 'paths' });

test('paths: one cart keeps its speed, and a longer curve has more way', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'paths', 'paths');
  const smooth = number(await read('length').textContent());
  await demo.getByRole('button', { name: 'Straight' }).click();
  expect(number(await read('length').textContent())).toBeLessThan(smooth);
  await demo.getByRole('checkbox', { name: 'Closed' }).check();
  await expect.poll(async () => number(await read('length').textContent())).toBeGreaterThan(smooth);
  await set(demo.getByRole('slider', { name: /^Speed/ }), '4');
  const speeds = new Set<string | null>();
  await expect.poll(async () => speeds.add(await read('uneven').textContent()).size).toBeGreaterThan(3);
  await expect(read('even')).toHaveText('4.0 m/s');
});

test('paths-draw: a line drawn by hand keeps few points', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'paths', 'paths-draw');
  const box = (await demo.locator('canvas').boundingBox())!;
  const at = (x: number, y: number) => [box.x + x * box.width, box.y + y * box.height] as const;
  await page.mouse.move(...at(0.2, 0.3));
  await page.mouse.down();
  await page.mouse.move(...at(0.7, 0.3), { steps: 30 });
  await page.mouse.move(...at(0.7, 0.8), { steps: 20 });
  await page.mouse.up();
  await drawn(page);
  expect(number(await read('drawn').textContent())).toBeGreaterThan(40);
  await expect(read('kept')).toHaveText('3');
  await demo.getByRole('button', { name: 'Example' }).click();
  const few = number(await read('kept').textContent());
  await set(demo.getByRole('slider', { name: /^Most distance/ }), '0.01');
  expect(number(await read('kept').textContent())).toBeGreaterThan(2 * few);
});
