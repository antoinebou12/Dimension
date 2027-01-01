import { test, expect } from '@playwright/test';
import { demos, number, openDemo } from '../pages';

demos({ hair: 'hair', 'hair-hold': 'hair' });

test('hair: many drawn hairs follow a few simulated ones', async ({ page }) => {
  // Software rendering draws over 250,000 points per frame with curls.
  test.slow();
  const { demo, read } = await openDemo(page, 'hair');
  const drawn = async () => number(await read('many').textContent());
  expect(await drawn()).toBeGreaterThan(5 * number(await read('few').textContent()));
  const points = number(await read('points').textContent());
  await demo.getByRole('button', { name: 'Curly' }).click();
  await expect(demo.locator('.caption')).toContainText('Curls work like waves');
  await expect.poll(async () => number(await read('points').textContent())).toBeGreaterThan(2 * points);
  await demo.getByRole('checkbox', { name: 'Simulated hairs only' }).check();
  await expect.poll(drawn).toBe(0);
});

test('hair-hold: only the hair without a tether stretches', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'hair', 'hair-hold');
  const stretch = async (id: string) => number(await read(id).textContent());
  await demo.getByRole('button', { name: 'Shake the bars' }).click();
  await expect.poll(() => stretch('rounds')).toBeGreaterThan(5);
  expect(await stretch('tether')).toBeLessThan(1);
  expect(await stretch('exact')).toBeLessThan(1);
});
