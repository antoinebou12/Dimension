import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ subdivision: 'subdivision', 'subdivision-round': 'subdivision' });

test('subdivision: each round has four times as many faces and keeps the holes', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'subdivision');
  const rounds = demo.getByRole('slider', { name: /^Rounds/ });
  const shape = demo.getByRole('combobox', { name: 'Coarse shape' });
  for (const [name, faces, euler, special] of [['cube', 6, 2, 8], ['frame', 32, 0, 16], ['box', 5, 1, 4]] as const) {
    await set(shape, name);
    for (const round of [1, 2, 3, 4]) {
      await set(rounds, String(round));
      expect(number(await read('faces').textContent())).toBe(faces * 4 ** round);
      expect(number(await read('euler').textContent())).toBe(euler);
      expect(number(await read('special').textContent())).toBe(special);
    }
  }
});

test('subdivision: sharp edges and moved corners change the picture', async ({ page }) => {
  const { demo } = await openDemo(page, 'subdivision');
  await set(demo.getByRole('slider', { name: /^Rounds/ }), '3');
  const smooth = await snapshot(demo);
  await set(demo.getByRole('combobox', { name: 'Sharp edges' }), 'all');
  const some = await snapshot(demo);
  expect(some).not.toBe(smooth);
  await demo.getByRole('slider', { name: /^Sharp for/ }).press('End');
  await expect(demo).toContainText('Sharp for ever');
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(some);

  await demo.getByText('Move a corner with sliders').click();
  const before = await snapshot(demo);
  await demo.getByRole('slider', { name: /^Down to up/ }).press('ArrowRight');
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(before);
});

test('subdivision: a click on an edge makes it sharp', async ({ page }) => {
  const { demo } = await openDemo(page, 'subdivision');
  await set(demo.getByRole('slider', { name: /^Rounds/ }), '2');
  await set(demo.getByRole('combobox', { name: 'Coarse shape' }), 'tetrahedron');
  const canvas = demo.locator('canvas');
  const box = (await canvas.boundingBox())!;
  const marks = demo.getByRole('combobox', { name: 'Sharp edges' });
  await expect(marks).toHaveValue('none');
  // The lowest edge crosses the middle of the picture, so a click on the way down meets it.
  for (let y = 0.95; y > 0.5 && (await marks.inputValue()) === 'none'; y -= 0.015) {
    await canvas.click({ position: { x: 0.5 * box.width, y: y * box.height } });
  }
  await expect(marks).toHaveValue('own');
});

test('subdivision-round: the fractions of the three rules', async ({ page }) => {
  const { demo } = await openDemo(page, 'subdivision', 'subdivision-round');
  const step = demo.getByRole('slider', { name: /^Step/ });
  await set(step, '1');
  await expect(demo).toContainText('5 corners, and each of them counts 1/5');
  await set(step, '2');
  await expect(demo).toContainText('the average of four points');
  await set(step, '3');
  await expect(demo).toContainText('4 edges meet here, so the corner keeps 2/4 of its place');
  await expect(demo).toContainText('count 1/16 each');
  // A corner of one face, one on the border, and one inside with three edges.
  const pick = demo.getByRole('slider', { name: /^Explain new point/ });
  await set(pick, '1');
  await expect(demo).toContainText('belongs to one face only');
  await set(pick, '2');
  await expect(demo).toContainText('6/8 of its place');
  await set(pick, '12');
  await expect(demo).toContainText('3 edges meet here, so the corner keeps 1/3 of its place');
});
