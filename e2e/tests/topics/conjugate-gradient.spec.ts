import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  'conjugate-gradient': 'conjugate-gradient',
  'conjugate-gradient-curvatures': 'conjugate-gradient',
  'conjugate-residual': 'conjugate-gradient',
});

test('conjugate-gradient: two steps for any bowl and any start', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'conjugate-gradient');
  const steps = async (name: string) => number(await read(name).textContent());
  expect(await steps('downhill')).toBeGreaterThan(20);
  const stretch = demo.getByRole('slider', { name: /^How stretched/ });
  for (const value of ['5', '20', '40']) {
    await set(stretch, value);
    expect(await steps('conjugate')).toBeLessThanOrEqual(2);
  }
  await demo.locator('canvas').first().press('ArrowUp');
  expect(await steps('conjugate')).toBeLessThanOrEqual(2);
  await set(stretch, '1');
  expect(await steps('conjugate')).toBe(1);
  expect(await steps('downhill')).toBe(1);
});

test('conjugate-gradient-curvatures: three groups need three steps', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'conjugate-gradient', 'conjugate-gradient-curvatures');
  const step = demo.getByRole('slider', { name: /^Step/ });
  const left = async () => number(await read('height').textContent());
  await set(step, '2');
  expect(await left()).toBeGreaterThan(1);
  await set(step, '3');
  expect(await left()).toBeLessThan(0.1);
  await demo.getByRole('button', { name: 'Spread evenly' }).click();
  await set(step, '3');
  expect(await left()).toBeGreaterThan(0.1);
  expect(number(await read('downhill').textContent())).toBeGreaterThan(await left());
});

test('conjugate-residual: only one method solves the equations of a pass', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'conjugate-gradient', 'conjugate-residual');
  await expect(read('cg')).toContainText('gave up');
  await expect(read('cr')).toHaveText(/^\d+ steps$/);
  await demo.getByRole('button', { name: 'A stretched bowl' }).click();
  await expect(read('pcg')).toHaveText('1 step');
  await expect(read('cr')).toHaveText(await read('cg').textContent() ?? '');
});
