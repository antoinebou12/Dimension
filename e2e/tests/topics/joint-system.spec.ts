import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'joint-system': 'joint-system', 'joint-matrix': 'joint-system' });

test('joint-system: only the chain that is solved joint by joint gets longer', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'joint-system');
  await set(demo.getByRole('slider', { name: 'Ball' }), '2.2');
  await expect.poll(async () => number(await read('stretch').nth(0).textContent()), { timeout: 20_000 }).toBeGreaterThan(5);
  expect(number(await read('stretch').nth(1).textContent())).toBeLessThan(1);
});

test('joint-matrix: a chain stores a narrow band, and a net a wide one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'joint-system', 'joint-matrix');
  await set(demo.getByRole('slider', { name: 'Bars' }), '30');
  await expect(read('rows')).toHaveText('90');
  const stored = async () => number(await read('stored').textContent());
  const chain = await stored();
  expect(chain).toBeLessThan(0.15 * number(await read('full').textContent()));
  await demo.getByRole('button', { name: 'Net' }).click();
  await expect.poll(stored).toBeGreaterThan(2 * chain);
});
