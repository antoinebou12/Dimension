import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'tabu-search': 'tabu-search', 'tabu-length': 'tabu-search' });

test('tabu-search: it finds the published best plan and no better one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tabu-search', 'tabu-search');
  await expect(read('exact')).toHaveText('578');
  await set(demo.getByRole('slider', { name: 'Steps per second' }), '40');
  await expect(read('best')).toHaveText('578', { timeout: 25_000 });
  expect(number(await read('greedy').textContent())).toBeGreaterThanOrEqual(578);
  expect(number(await read('cost').textContent())).toBeGreaterThanOrEqual(578);
});

test('tabu-search: without a ban, it is caught', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tabu-search', 'tabu-search');
  await set(demo.getByRole('slider', { name: 'Ban lasts' }), '0');
  await set(demo.getByRole('slider', { name: 'Steps per second' }), '20');
  await expect(demo).toContainText('The search is caught', { timeout: 15_000 });
  const best = await read('best').textContent();
  const steps = number(await read('steps').textContent());
  await expect.poll(async () => number(await read('steps').textContent())).toBeGreaterThan(steps + 20);
  await expect(read('best')).toHaveText(best!);
});

test('tabu-search: with 9 rooms, the best plan of all is known', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tabu-search', 'tabu-search');
  await demo.getByRole('button', { name: '9 machines' }).click();
  await set(demo.getByRole('slider', { name: 'Steps per second' }), '40');
  await expect
    .poll(async () => number(await read('best').textContent()) - number(await read('exact').textContent()), { timeout: 15_000 })
    .toBe(0);
});

test('tabu-length: a short ban is worse than a good one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tabu-search', 'tabu-length');
  await expect(demo).toContainText('walks in a small circle', { timeout: 25_000 });
  expect(number(await read('ban').textContent())).toBeGreaterThanOrEqual(8);
  expect(number(await read('none').textContent())).toBeGreaterThan(1);
});
