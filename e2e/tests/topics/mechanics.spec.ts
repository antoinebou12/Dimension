import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  truss: 'truss',
  'truss-joint': 'truss',
  integrators: 'integrators',
  'integrators-phase': 'integrators',
  'integrators-comet': 'integrators',
  bdf2: 'bdf2',
  'bdf2-stiff': 'bdf2',
  'bdf2-order': 'bdf2',
  'bdf2-swing': 'bdf2',
});

test('truss: the supports share the weight', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'truss');
  for (const kind of ['Warren', 'Pratt', 'Howe']) {
    await demo.getByRole('button', { name: kind }).click();
    // The bridge is 24 m long, so a weight at 12 m is in the middle.
    await set(demo.getByLabel('Place of the weight'), '12');
    await expect(read('left')).toHaveText('50.0 kN');
    await expect(read('right')).toHaveText('50.0 kN');
    await set(demo.getByLabel('Place of the weight'), '6');
    await expect(read('left')).toHaveText('75.0 kN');
    await expect(read('right')).toHaveText('25.0 kN');
  }
});

test('truss: a missing bar and an extra bar have no answer', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'truss');
  await expect(read('count')).toHaveText('24 / 24');
  await demo.getByLabel('Take out a diagonal').check();
  await expect(read('count')).toHaveText('23 / 24');
  await expect(demo.locator('.caption')).toContainText('folds');
  // The right number of bars is not enough, if one is at the wrong place.
  await demo.getByLabel('Add a bar').check();
  await expect(read('count')).toHaveText('24 / 24');
  await expect(demo.locator('.caption')).toContainText('wrong place');
  await demo.getByLabel('Take out a diagonal').uncheck();
  await expect(read('count')).toHaveText('25 / 24');
  await expect(read('left')).toHaveText('–');
  await demo.getByLabel('Add a bar').uncheck();
  await expect(read('left')).toHaveText('58.3 kN');
});

test('truss-joint: the arrows of every joint close', async ({ page }) => {
  const { demo } = await openDemo(page, 'truss', 'truss-joint');
  for (const joint of ['A', 'B', 'C', 'D', 'E']) {
    await demo.getByRole('button', { name: `Joint ${joint}` }).click();
    const steps = demo.getByLabel(/^Force \d/);
    await set(steps, (await steps.getAttribute('max'))!);
    await expect(demo.locator('.caption')).toContainText(`all forces on joint ${joint} add up to zero`);
  }
});

test('integrators: only explicit Euler loses the planet', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'integrators');
  await expect.poll(async () => number(await read('euler-energy').textContent()), { timeout: 15_000 }).toBeGreaterThan(50);
  expect(number(await read('symplectic-energy').textContent())).toBeLessThan(10);
  expect(number(await read('leapfrog-energy').textContent())).toBeLessThan(1);
  expect(number(await read('rk4-energy').textContent())).toBeLessThan(0.1);
  await expect(read('rk4-work')).toHaveText('400');
  await demo.getByLabel('Same work for all').check();
  await expect(read('rk4-work')).toHaveText('100');
});

test('integrators-phase: a symplectic method keeps the area', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'integrators', 'integrators-phase');
  await set(demo.getByLabel('Length of a step'), '1');
  const steps = demo.getByLabel(/^Step \d/);
  await set(steps, (await steps.getAttribute('max'))!);
  await expect(read('symplectic-area')).toHaveText('100.0%');
  await expect(read('euler-area')).toContainText('times');
  expect(number(await read('rk4-area').textContent())).toBeLessThan(95);
});

test('integrators-comet: fitting steps bring the comet back', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'integrators', 'integrators-comet');
  await expect(read('shortest')).toContainText('days');
  await expect(read('longest')).toContainText('years');
  await expect(read('miss')).toContainText('thousand km');
  await expect(read('equal')).toContainText('billion km');
  // More allowed error, fewer steps.
  const before = number(await read('count').textContent());
  await set(demo.getByLabel('Allowed error per step'), '-4');
  expect(number(await read('count').textContent())).toBeLessThan(before);
});

test('bdf2: one step uses one old state at the start, and two later', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'bdf2', 'bdf2');
  const part = demo.getByRole('slider', { name: 'Part' });
  await set(part, '0');
  await expect(read('now')).toHaveText('1.00');
  await expect(read('before')).toHaveText('–');
  await set(part, '9');
  await expect(read('now')).toHaveText('1.33');
  await expect(read('before')).toHaveText('−0.33');
  await demo.getByRole('button', { name: 'BDF1' }).click();
  await set(part, '9');
  await expect(read('now')).toHaveText('1.00');
});

test('bdf2-order: the measured slopes are 1, 2 and 4, and only explicit methods explode', async ({ page }) => {
  const { read } = await openDemo(page, 'bdf2', 'bdf2-order');
  const slope = async (key: string) => number(await read(key).textContent());
  for (const [key, order] of [['euler', 1], ['bdf1', 1], ['trapezoid', 2], ['bdf2', 2], ['rk4', 4]] as const) {
    expect(Math.abs((await slope(key)) - order), key).toBeLessThan(0.25);
  }
  const stiff = page.locator('[data-demo="bdf2-stiff"]');
  await expect(stiff.locator('[data-value="euler"]')).toHaveText('explodes');
  await expect(stiff.locator('[data-value="rk4"]')).toHaveText('explodes');
  const error = async (key: string) => number(await stiff.locator(`[data-value="${key}"]`).textContent());
  expect(await error('bdf2')).toBeLessThan(await error('bdf1'));
});
