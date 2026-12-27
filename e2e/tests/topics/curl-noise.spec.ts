import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ 'curl-noise': 'curl-noise', 'curl-noise-pile': 'curl-noise', 'curl-noise-ball': 'curl-noise' });

test('curl-noise: other hills give another picture', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo } = await openDemo(page, 'curl-noise');
  await expect(demo).toContainText('comes back to where it started');
  const before = await snapshot(demo);
  await demo.getByRole('button', { name: 'Other hills' }).click();
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(before);
  await demo.getByRole('checkbox', { name: 'Let the hills change' }).check();
  await expect(demo).toContainText('they still never pile up');
});

test('curl-noise-pile: two unrelated noises leave holes, curl noise does not', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'curl-noise', 'curl-noise-pile');
  await expect.poll(async () => number(await read('time').textContent()), { timeout: 40_000 }).toBeGreaterThan(5);
  expect(number(await read('naive').textContent())).toBeGreaterThan(50);
  expect(number(await read('curl').textContent())).toBeLessThan(6);
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect.poll(async () => number(await read('naive').textContent())).toBeLessThan(20);
});

test('curl-noise-ball: the text says what blows', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'curl-noise', 'curl-noise-ball');
  await expect(read('count')).toHaveText(/^7.500$/);
  await set(demo.getByRole('slider', { name: /^Swirls/ }), '0');
  await expect(demo).toContainText('Only the steady wind');
  await set(demo.getByRole('slider', { name: /^Wind/ }), '0');
  await expect(demo).toContainText('the smoke stands still');
  const still = await snapshot(demo);
  await drawn(page);
  expect(await snapshot(demo)).toBe(still);
  await set(demo.getByRole('slider', { name: /^Wind/ }), '2');
  expect(await snapshot(demo)).not.toBe(still);
});
