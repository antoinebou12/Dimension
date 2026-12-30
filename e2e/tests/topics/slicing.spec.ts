import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  slicing: 'slicing',
  'slicing-print': 'slicing',
  'resin-slicing': 'resin-slicing',
  'resin-print': 'resin-slicing',
  'resin-time': 'resin-slicing',
});

test('slicing: a missing triangle opens the loop, and the nearest line shortens the way', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'slicing');
  await set(demo.getByLabel('Step'), '3');
  await drawn(page);
  expect(number(await read('second').textContent())).toBeGreaterThan(1);
  await demo.getByLabel('Leave out one triangle').check();
  await drawn(page);
  await expect(read('second')).toHaveText('not closed');

  await set(demo.getByLabel('Step'), '9');
  await drawn(page);
  const way = await Promise.all(['first', 'second'].map((name) => read(name).textContent().then(number)));
  expect(way[0]).toBeLessThan(way[1]);
});

test('slicing-print: the arch needs supports, and upside down it does not', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'slicing', 'slicing-print');
  expect(number(await read('support').textContent())).toBeGreaterThan(5);
  const before = await snapshot(demo);
  await set(demo.getByLabel('Turn the part over by'), '180');
  await drawn(page);
  expect(await read('support').textContent()).toBe('0 %');
  expect(await snapshot(demo)).not.toBe(before);
  await expect(demo.locator('.gcode .on')).toContainText(/^G[01] /);
});

test('resin-slicing: a support holds the island of the arch', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'resin-slicing');
  await set(demo.getByLabel('Step'), '3');
  await drawn(page);
  await expect(read('first')).toHaveText('1');
  await demo.getByLabel('Put supports below islands').check();
  await drawn(page);
  await expect(read('first')).toHaveText('0');
});

test('resin-print: turned over, the pot does not lock in resin', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'resin-slicing', 'resin-print');
  const sealed = number(await read('sealed').textContent());
  expect(sealed).toBeGreaterThan(100);
  await set(demo.getByLabel('Turn the part over by'), '140');
  await drawn(page);
  expect(number(await read('sealed').textContent())).toBeLessThan(sealed / 4);
});
