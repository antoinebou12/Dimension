import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  truss: 'truss',
  'truss-joint': 'truss',
  integrators: 'integrators',
  'integrators-phase': 'integrators',
  'integrators-comet': 'integrators',
  'integrators-bdf2': 'integrators',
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

test('integrators-bdf2: explicit solvers explode while BDF2 stays accurate', async ({ page }) => {
  const { read } = await openDemo(page, 'integrators', 'integrators-bdf2');
  await expect(read('euler')).toHaveText('Exploded');
  await expect(read('rk4')).toHaveText('Exploded');
  const bdf1 = number(await read('bdf1').textContent());
  const bdf2 = number(await read('bdf2').textContent());
  expect(bdf2).toBeLessThan(bdf1);
});
