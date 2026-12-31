import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({
  mis: 'mis',
  'mis-point': 'mis',
  'photon-mapping': 'photon-mapping',
  'photon-gather': 'photon-mapping',
  'photon-progressive': 'photon-mapping',
  'offline-rendering': 'offline-rendering',
});

/** The noise in the lines below the pictures, in percent. */
const noises = async (demo: Locator) =>
  (await demo.locator('.note').allTextContents()).map((line) => number(/noise ([\d.]+)%/.exec(line)?.[1] ?? 'NaN'));

test('mis: with the same number of rays, both together have the least noise', async ({ page }) => {
  const { demo } = await openDemo(page, 'mis');
  const lines = demo.locator('.note').filter({ hasText: '16 rays per pixel' });
  await expect(lines).toHaveCount(4, { timeout: 60_000 });
  const [lamp, surface, balance, power] = await noises(demo);
  expect(balance).toBeLessThan(Math.min(lamp, surface));
  expect(power).toBeLessThan(Math.min(lamp, surface));

  // Another way to look at the same rays does not start again.
  const before = await snapshot(demo);
  await demo.getByLabel('Color by finder').check();
  await expect.poll(() => snapshot(demo)).not.toBe(before);
  await expect(lines).toHaveCount(4);
});

test('mis-point: the average of the rays is close to the exact light', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'mis', 'mis-point');
  const exact = number(await read('exact').textContent());
  expect(exact).toBeGreaterThan(0);
  let sum = 0;
  const rounds = 12;
  for (let i = 0; i < rounds; i++) {
    sum += number(await read('found').textContent());
    await demo.getByRole('button', { name: 'Other random rays' }).click();
  }
  expect(Math.abs(sum / rounds / exact - 1)).toBeLessThan(0.25);
});

test('photon-mapping: photons fly and pile up on the table', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'photon-mapping');
  const stored = () => read('stored').textContent().then((text) => number((text ?? '').replace(/\D/g, '')));
  await demo.getByRole('button', { name: '5000 at once' }).click();
  await expect.poll(stored, { timeout: 20_000 }).toBeGreaterThan(1200);
  await demo.getByRole('button', { name: 'Clear the table' }).click();
  await expect.poll(stored).toBeLessThan(1200);
});

test('photon-gather: a larger circle holds more photons and has less noise', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'photon-mapping', 'photon-gather');
  const inside = () => read('inside').textContent().then((text) => number((text ?? '').replace(/[^\d.]/g, '')));
  await expect.poll(inside, { timeout: 30_000 }).toBeGreaterThan(0);
  const few = await inside();
  await set(demo.getByLabel('Radius of the circle'), '-2');
  await expect.poll(inside, { timeout: 30_000 }).toBeGreaterThan(2 * few);
});

test('offline-rendering: four methods get the same time', async ({ page }) => {
  const { demo } = await openDemo(page, 'offline-rendering');
  await set(demo.getByLabel('Time for each picture'), '0');
  const lines = demo.locator('.note');
  await expect(lines).toHaveCount(4);
  await expect.poll(async () => (await lines.allTextContents()).filter((line) => line.length > 0).length, { timeout: 60_000 }).toBe(4);
  await expect.poll(async () => (await lines.allTextContents()).every((line) => /error \d/.test(line)), { timeout: 60_000 }).toBe(true);
  const grown = await snapshot(demo);
  await demo.getByLabel('Show the finished picture').check();
  await expect.poll(() => snapshot(demo)).not.toBe(grown);
});
