import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ trajectory: 'trajectory', 'trajectory-flight': 'trajectory', 'trajectory-price': 'trajectory' });

test('trajectory: a weaker motor needs more effort, and both plans keep the limit', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'trajectory');
  const value = async (name: string) => number(await read(name).textContent());
  const plan = async (force: string) => {
    await set(demo.getByRole('slider', { name: /^Largest force/ }), force);
    await expect(read('rounds')).toHaveText(/^\d+$/, { timeout: 30_000 });
    const last = demo.getByRole('slider', { name: /^Round/ });
    await set(last, (await last.getAttribute('max'))!);
    expect(await value('broken')).toBeLessThanOrEqual(1e-4);
    return value('cost');
  };
  const strong = await plan('10');
  expect(await plan('3')).toBeGreaterThan(strong);
  await expect(demo).toContainText('Push the cart');
});

test('trajectory-flight: the other first guess finds another valley', async ({ page }) => {
  const { demo } = await openDemo(page, 'trajectory', 'trajectory-flight');
  await expect(demo).toContainText('Done after', { timeout: 30_000 });
  await set(demo.getByRole('slider', { name: /^Bend/ }), '-4');
  await expect(demo).toContainText('2 different valleys', { timeout: 30_000 });
});

test('trajectory-price: the price becomes the slope of the cost', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'trajectory', 'trajectory-price');
  const last = demo.getByRole('slider', { name: /^Round/ });
  await last.fill((await last.getAttribute('max'))!);
  await drawn(page);
  // The valley ½ (x − 2.5)² has the slope −1 at the limit 1.5.
  expect(number(await read('place').textContent())).toBeCloseTo(1.5, 2);
  expect(number(await read('price').textContent())).toBeCloseTo(1, 2);
  // If the lowest point is allowed, the limit is free.
  await set(demo.getByRole('slider', { name: /^Limit/ }), '3');
  await expect(read('price')).toHaveText('0');
});
