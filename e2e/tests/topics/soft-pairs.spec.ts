import { test, expect } from '@playwright/test';
import { demos, openDemo, set } from '../pages';

demos({ 'soft-pairs': 'soft' });

test('soft-pairs: two sweeps hardly move a thin sheet when they take one side at a time', async ({ page }) => {
  const { demo } = await openDemo(page, 'soft', 'soft-pairs');
  const done = async () => Number(await demo.getAttribute('data-done'));
  expect(await done()).toBeLessThan(10);
  await set(demo.getByRole('slider', { name: /^Sweeps/ }), '30');
  await expect.poll(done).toBeGreaterThan(30);
  await set(demo.getByRole('slider', { name: /^Thickness/ }), '100');
  await expect.poll(done).toBe(100);
});
