import { test, expect } from '@playwright/test';
import { demos, drawn, openDemo, set, snapshot } from '../pages';

demos({ 'noise-kinds': 'noise-kinds', 'noise-line': 'noise-kinds', 'noise-layers': 'noise-kinds' });

test('noise-kinds: every kind has its own picture, and the same place always has the same height', async ({ page }) => {
  const { demo } = await openDemo(page, 'noise-kinds');
  const show = async (name: string) => {
    await demo.getByRole('button', { name, exact: true }).click();
    await drawn(page);
    return snapshot(demo);
  };
  const names = ['Layers', 'Ridges', 'Warped', 'Cells', 'Cracks', 'Perlin', 'Simplex', 'Random heights',
    'Billows', 'Marble', 'Wood', 'Blocks', 'Stripes', 'Smooth Voronoi', 'Caustics', 'Curl speed',
    'Alligator', 'Hex cells', 'Tileable fBm', 'TV snow'];
  const pictures = [];
  for (const name of names) pictures.push(await show(name));
  expect(new Set(pictures).size).toBe(names.length);
  expect(await show('Layers')).toBe(pictures[0]);
  await demo.getByRole('button', { name: 'Another one' }).click();
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(pictures[0]);
});

test('noise-layers: a single layer is only one curve', async ({ page }) => {
  const { demo } = await openDemo(page, 'noise-kinds', 'noise-layers');
  const many = await snapshot(demo);
  await set(demo.getByRole('slider', { name: /^Layers/ }), '1');
  const one = await snapshot(demo);
  expect(one).not.toBe(many);
  // Without a second layer, its strength does not matter.
  await set(demo.getByLabel('Strength of the next layer'), '0.9');
  expect(await snapshot(demo)).toBe(one);
});
