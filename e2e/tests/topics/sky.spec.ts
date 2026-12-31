import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ sky: 'sky', 'sky-way': 'sky' });

test('sky: the evening sun loses its blue, and the sky gets sharp', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sky', 'sky');
  await set(demo.getByLabel('Height of the sun'), '60');
  const noon = number(await read('blue').textContent());
  await set(demo.getByLabel('Height of the sun'), '3');
  expect(number(await read('blue').textContent())).toBeLessThan(0.3 * noon);
  await expect(demo).toHaveAttribute('data-sharp', 'true', { timeout: 40_000 });
});
