import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ 'wave-collapse': 'wave-collapse', 'wave-collapse-map': 'wave-collapse', 'wave-collapse-draw': 'wave-collapse' });

test('wave-collapse: the grid fills up, and the reader can take another way', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wave-collapse');
  const step = demo.getByRole('slider', { name: /^Step/ });
  await step.press('End');
  await expect(read('left')).toHaveText('48');
  await expect(read('ends')).toHaveText('0');
  await expect(demo).toContainText('all edges fit');
  // At the start, all 12 tiles are possible in all 48 places.
  await step.press('Home');
  await expect(read('left')).toHaveText(String(12 * 48));
  const tiles = demo.getByRole('group', { name: 'Tiles that are possible' });
  await expect(tiles.getByRole('button')).toHaveCount(12);
  await tiles.getByRole('button', { name: 'Choose: road right, below, left, above' }).click();
  await expect(demo).toContainText('You chose “road right, below, left, above”');
  await expect(tiles.getByRole('button')).toHaveCount(1);
  await step.press('End');
  await expect(read('left')).toHaveText('48');
});

test('wave-collapse: the keyboard moves the mark', async ({ page }) => {
  const { demo } = await openDemo(page, 'wave-collapse');
  await demo.getByRole('slider', { name: /^Step/ }).press('Home');
  await demo.locator('canvas').first().press('ArrowRight');
  await expect(demo.getByRole('heading', { name: 'Column 5, row 4: 12 tiles are possible' })).toBeVisible();
});

test('wave-collapse: a dead end leaves a place without a tile, and the search takes a choice back', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wave-collapse');
  await demo.getByRole('button', { name: 'Show a dead end' }).click();
  await expect(demo).toContainText('One place has no tile left');
  await expect(demo.getByRole('heading', { name: /no tile is possible/ })).toBeVisible();
  await demo.getByRole('button', { name: 'Next' }).click();
  await expect(demo).toContainText('Back to the grid before that choice');
  await expect(read('ends')).toHaveText('1');
});

test('wave-collapse-map: the least choice first finishes, and any place gets stuck', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wave-collapse', 'wave-collapse-map');
  await demo.getByRole('button', { name: 'Roads and rivers' }).click();
  await set(demo.getByRole('slider', { name: /^Speed/ }), '40');
  await expect(read('done')).toHaveText('1440 of 1440', { timeout: 30_000 });
  await expect(read('ends')).toHaveText('0');
  await set(demo.getByRole('combobox', { name: 'Next place' }), 'any');
  await expect(demo).toContainText('This does not lead anywhere', { timeout: 60_000 });
  expect(number((await read('ends').textContent())!.replace(',', ''))).toBeGreaterThanOrEqual(20_000);
});

test('wave-collapse-draw: a drawing of one color stays empty, and paint changes the result', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wave-collapse', 'wave-collapse-draw');
  await expect(demo).toContainText('Each square of 3 × 3 pixels', { timeout: 30_000 });
  expect(number(await read('squares').textContent())).toBeGreaterThan(50);
  await demo.getByRole('button', { name: 'Empty' }).click();
  await expect(read('squares')).toHaveText('1');
  const canvas = demo.locator('canvas').first();
  const blank = await snapshot(demo);
  await demo.getByRole('button', { name: 'Red' }).click();
  await canvas.press('ArrowRight');
  await canvas.press('Space');
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(blank);
  // One red pixel is at nine places of a square, and one square has none.
  await expect(read('squares')).toHaveText('10');
});
