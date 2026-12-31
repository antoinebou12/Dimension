import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'water-surface': 'water-surface' });

test('water-surface: closer particles need more of them', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'water-surface', 'water-surface');
  await expect.poll(async () => number(await read('count').textContent())).toBeGreaterThan(500);
  const few = number(await read('count').textContent());
  await set(demo.getByLabel('Distance of the particles'), '6');
  await expect.poll(async () => number(await read('count').textContent())).toBeGreaterThan(1.5 * few);
  await demo.getByRole('button', { name: 'Smooth distance' }).click();
  await expect(demo.getByText('must not melt')).toBeVisible();
});
