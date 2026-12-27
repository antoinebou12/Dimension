import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({ 'rough-contact': 'rough-contact', 'rough-contact-area': 'rough-contact' });

test('rough-contact: more load brings more and larger spots', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rough-contact', 'rough-contact');
  const at = async (load: string) => {
    await set(demo.getByLabel('Load'), load);
    const [area, spots, highest] = await Promise.all(['area', 'spots', 'highest'].map((name) => read(name).textContent()));
    return [area, spots, highest].map(number);
  };
  await at('0');
  await expect(demo).toContainText('does not press yet');
  await expect(read('area')).toHaveText('0 µm²');
  const [once, twice] = [await at('500'), await at('1000')];
  expect(twice[0] / once[0]).toBeGreaterThan(1.8);
  expect(twice[0] / once[0]).toBeLessThan(2);
  expect(twice[1]).toBeGreaterThan(once[1]);
  // The mean pressure hardly changes, and the highest one grows only a little.
  expect(twice[2] / once[2]).toBeLessThan(1.2);
  // Spots that merged count once.
  await set(demo.getByLabel('Load'), '2000');
  await expect(demo).toContainText('grown into the spot of a neighbor');
});

test('rough-contact: a quarter of the plate touches nearly as much', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rough-contact', 'rough-contact');
  await set(demo.getByLabel('Load'), '500');
  const [whole, before] = [number(await read('area').textContent()), number(await read('share').textContent())];
  await set(demo.getByLabel('Plate', { exact: true }), '0.25');
  expect(number(await read('area').textContent()) / whole).toBeGreaterThan(0.8);
  expect(number(await read('share').textContent()) / before).toBeGreaterThan(3);
});

test('rough-contact: the reader can turn the surface and move the cut', async ({ page }) => {
  const { demo } = await openDemo(page, 'rough-contact', 'rough-contact');
  await set(demo.getByLabel('Load'), '300');
  const before = await snapshot(demo);
  await demo.locator('canvas').first().press('ArrowRight');
  await expect.poll(() => snapshot(demo)).not.toBe(before);
  const turned = await snapshot(demo);
  await set(demo.getByLabel('Place of the cut'), '40');
  await expect.poll(() => snapshot(demo)).not.toBe(turned);
});

test('rough-contact-area: only different heights make a nearly straight line', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rough-contact', 'rough-contact-area');
  await set(demo.getByRole('slider', { name: 'Load' }), '300');
  const factor = async (name: string) => number(await read(name).textContent());
  expect(await factor('rough')).toBeGreaterThan(1.8);
  expect(Math.abs((await factor('rough')) - (await factor('theory')))).toBeLessThan(0.05);
  await expect(read('ball')).toHaveText('1.59 × area');
  await set(demo.getByLabel('Roughness'), '0');
  for (const name of ['rough', 'theory', 'ball']) await expect(read(name)).toHaveText('1.59 × area');
});
