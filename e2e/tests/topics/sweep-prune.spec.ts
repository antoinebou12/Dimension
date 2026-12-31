import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'sweep-prune': 'sweep-prune', 'sweep-prune-live': 'sweep-prune' });

test('sweep-prune: a tower leaves more to compare', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sweep-prune');
  const checks = async () => {
    await set(demo.getByRole('slider', { name: /^Stop/ }), '8');
    return number(await read('checks').textContent());
  };
  const spread = await checks();
  await demo.getByRole('button', { name: 'A tower' }).click();
  expect(await checks()).toBeGreaterThan(2 * spread);
  await expect(read('all')).toHaveText('36');
});

test('sweep-prune-live: boxes that rest need no sorting', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sweep-prune', 'sweep-prune-live');
  const swaps = async () => number(await read('swaps').textContent());
  await set(demo.getByLabel('Speed'), '3');
  await expect.poll(swaps).toBeGreaterThan(20);
  expect(number(await read('checks').textContent())).toBeLessThan(2000);
});
