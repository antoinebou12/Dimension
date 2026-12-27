import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ viscosity: 'viscosity', 'viscosity-3d': 'viscosity', 'viscosity-layers': 'viscosity', 'viscosity-ball': 'viscosity' });

test('viscosity: paste with a high limit stays higher than water', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'viscosity');
  await set(demo.getByRole('slider', { name: /^Limit of the paste/ }), '2000');
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect.poll(async () => number(await read('water-height').textContent()), { timeout: 30_000 }).toBeLessThan(45);
  expect(number(await read('paste-height').textContent())).toBeGreaterThan(45);
});

test('viscosity-layers: honey is the same everywhere, and toothpaste waits', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'viscosity', 'viscosity-layers');
  const push = demo.getByRole('slider', { name: /^Pressure drop/ });
  for (const value of ['20', '100']) {
    await set(push, value);
    expect(number(await read('feels').textContent())).toBeCloseTo(10, 1);
  }
  // The wall holds half of the push: 100 kPa per meter · 1 cm / 2.
  expect(number(await read('stress').textContent())).toBeCloseTo(500, -1);
  await demo.getByRole('button', { name: 'Toothpaste' }).click();
  await set(push, '20');
  await expect(read('feels')).toHaveText('does not flow');
  await set(push, '100');
  expect(number(await read('fastest').textContent())).toBeGreaterThan(1);
  await demo.getByRole('button', { name: 'Ketchup' }).click();
  await set(push, '50');
  const slow = number(await read('feels').textContent());
  await set(push, '200');
  expect(number(await read('feels').textContent())).toBeLessThan(slow);
});

test('viscosity-ball: a ball sinks slower in honey, and cork rises', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'viscosity', 'viscosity-ball');
  await expect(read('speed0')).toContainText('cm/s');
  await expect(read('speed2')).toContainText('mm/s');
  await set(demo.getByRole('combobox', { name: 'Ball' }), 'cork');
  await expect(read('speed0')).toContainText('up');
  expect(number(await read('reynolds2').textContent())).toBeLessThan(1);
});

test('viscosity-3d: pour more adds particles and toothpaste stays taller than water', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'viscosity', 'viscosity-3d');
  const startCount = number((await read('count').textContent())!.replaceAll(',', ''));
  await demo.getByRole('button', { name: 'Pour more' }).click();
  await expect.poll(async () => number((await read('count').textContent())!.replaceAll(',', ''))).toBeGreaterThan(startCount);
  await page.waitForTimeout(800);
  const pasteH = number(await read('height').textContent());
  await demo.getByRole('button', { name: 'Water', exact: true }).click();
  await page.waitForTimeout(1500);
  const waterH = number(await read('height').textContent());
  expect(pasteH).toBeGreaterThanOrEqual(waterH);
});
