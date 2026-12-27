import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({
  'inverse-rendering': 'inverse-rendering',
  'inverse-rendering-edges': 'inverse-rendering',
  'inverse-rendering-shape': 'inverse-rendering',
  'inverse-rendering-relief': 'inverse-rendering',
});

test('inverse-rendering: plastic tells the light, and chalk only the product', async ({ page }) => {
  test.setTimeout(180_000);
  const { demo, read } = await openDemo(page, 'inverse-rendering');
  const row = async (name: string) =>
    (await demo.locator('tbody tr').filter({ hasText: name }).first().locator('td').allTextContents()).map(number);
  const caption = demo.locator('.caption');
  await expect(caption).toContainText('all numbers are close', { timeout: 90_000 });
  const [photo, guess] = await row('Light, red');
  expect(photo).toBe(4);
  expect(Math.abs(guess - photo)).toBeLessThan(0.2);

  await demo.getByRole('button', { name: 'Chalk' }).click();
  await expect(caption).toContainText('Only its product', { timeout: 60_000 });
  expect(number(await read('off').textContent())).toBeLessThan(2e-4);
  const [light, wrong] = await row('Light, red');
  expect(Math.abs(wrong - light)).toBeGreaterThan(0.4);
  const [product, same] = await row('Light × color, red');
  expect(Math.abs(product - same)).toBeLessThan(0.03);
});

test('inverse-rendering-edges: points on the edges know the slope of exact pixels', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'inverse-rendering', 'inverse-rendering-edges');
  await expect(read('hard')).toHaveText('0');
  await demo.getByRole('button', { name: 'Exact pixels' }).click();
  await set(demo.getByRole('slider', { name: /^Points on each edge/ }), '100');
  const [exact, edges] = [number(await read('exact').textContent()), number(await read('edges').textContent())];
  expect(exact).toBeLessThan(-1);
  expect(Math.abs(edges / exact - 1)).toBeLessThan(0.1);
  // At the right place, there is nothing left to do.
  await set(demo.getByRole('slider', { name: /^Place of the corner/ }), '9.5');
  expect(Math.abs(number(await read('exact').textContent()))).toBeLessThan(0.01);
});

test('inverse-rendering-shape: the corners find the star, but not a target far away', async ({ page }) => {
  test.setTimeout(90_000);
  const { demo, read } = await openDemo(page, 'inverse-rendering', 'inverse-rendering-shape');
  await expect(demo.locator('.caption')).toContainText('has found the target', { timeout: 60_000 });
  await demo.getByRole('button', { name: 'Too far away' }).click();
  await expect(read('step')).toHaveText('400 of 400', { timeout: 60_000 });
  await expect(demo.locator('.caption')).toContainText('does not touch the target');
  await set(demo.getByRole('combobox', { name: 'Slopes from' }), 'hard');
  await expect(demo.locator('.caption')).toContainText('every slope is 0');
});

test('inverse-rendering-relief: three photos are enough, and two are not', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'inverse-rendering', 'inverse-rendering-relief');
  const count = demo.getByRole('slider', { name: /^Photos/ });
  await set(demo.getByRole('slider', { name: /^Noise/ }), '0');
  await set(count, '3');
  expect(number(await read('angle').textContent())).toBeLessThan(0.01);
  await set(count, '2');
  await expect(read('holes')).toHaveText('100%');
  await drawn(page);
});
