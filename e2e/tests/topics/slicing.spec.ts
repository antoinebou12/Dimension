import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ 'slicing-fdm': 'slicing', 'slicing-resin': 'slicing' });

test('slicing-fdm: switching infill pattern and layer updates toolpaths', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'slicing', 'slicing-fdm');
  const before = await snapshot(demo);
  await demo.getByRole('button', { name: 'Triangles', exact: true }).click();
  await set(demo.getByLabel('Infill density'), '45');
  await set(demo.getByLabel('Layer height'), '50');
  await drawn(page);
  expect(number(await read('extrude').textContent())).toBeGreaterThan(20);
  expect(await snapshot(demo)).not.toBe(before);
});

test('slicing-resin: tilting the inverted cup eliminates suction cups', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'slicing', 'slicing-resin');
  const uprightText = (await read('suction').textContent())!;
  const uprightTotal = Number(uprightText.match(/\((\d+)\)/)?.[1] ?? '0');
  expect(uprightTotal).toBeGreaterThan(4);

  await demo.getByRole('button', { name: 'Tilt 38 deg (fix print)' }).click();
  await drawn(page);
  const tiltedText = (await read('suction').textContent())!;
  const tiltedTotal = Number(tiltedText.match(/\((\d+)\)/)?.[1] ?? '99');
  expect(tiltedTotal).toBeLessThan(uprightTotal / 3);
});
