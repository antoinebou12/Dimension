import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

const PAGE = 'partial-cutting';
demos({ 'partial-cut': PAGE, 'partial-cut-steps': PAGE, 'partial-cut-saw': PAGE });

test('partial-cut: a short cut leaves one piece, and cuts through all of it make more', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, PAGE, 'partial-cut');
  // It begins with two cuts that end inside.
  await expect(read('wounds')).toHaveText('2', { timeout: 20_000 });
  await expect(read('pieces')).toHaveText('1');

  const canvas = demo.locator('canvas').first();
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  const cut = async (from: number[], to: number[]) => {
    await page.mouse.move(box.x + from[0] * box.width, box.y + from[1] * box.height);
    await page.mouse.down();
    await page.mouse.move(box.x + to[0] * box.width, box.y + to[1] * box.height, { steps: 4 });
    await page.mouse.up();
  };
  for (const solver of ['VBD', 'XPBD', 'NeDO']) {
    await demo.getByRole('button', { name: solver }).click();
    await demo.getByRole('button', { name: 'Start again' }).click();
    await set(demo.getByLabel('Depth of the knife'), '0.6');
    await cut([0.55, 0.05], [0.42, 0.95]);
    await expect(read('wounds'), solver).toHaveText('1');
    await expect(read('pieces'), solver).toHaveText('1');
    await set(demo.getByLabel('Depth of the knife'), '1.1');
    await cut([0.55, 0.05], [0.42, 0.95]);
    await expect(read('pieces'), solver).toHaveText('2');
    await expect(demo).toHaveAttribute('data-state', 'ready');
  }
});

test('partial-cut-steps: two copies above the end, one at the end', async ({ page }) => {
  const { demo, read } = await openDemo(page, PAGE, 'partial-cut-steps');
  const step = demo.getByRole('slider', { name: 'Step' });
  const vertices = async () => number(await read('vertices').textContent());
  await set(step, '1');
  const before = await vertices();
  await set(step, '3');
  expect(await vertices()).toBeGreaterThan(before);
  await set(step, '4');
  await expect(read('copies')).toHaveText('2');
  await set(step, '5');
  await expect(read('copies')).toHaveText('1');
  await set(step, '6');
  const first = await snapshot(demo);
  await expect.poll(() => snapshot(demo)).not.toBe(first);
});

test('partial-cut-saw: a groove keeps the solid closed and in one piece', async ({ page }) => {
  const { demo, read } = await openDemo(page, PAGE, 'partial-cut-saw');
  const depth = demo.getByLabel('Depth of the saw');
  for (const [shape, half, all] of [['ring', '1', '2'], ['lying', '1', '2'], ['block', '1', '2']]) {
    await set(demo.getByLabel('Shape'), shape);
    await set(depth, '40');
    await expect(read('pieces'), shape).toHaveText(half);
    const taken = number(await read('taken').textContent());
    expect(taken).toBeGreaterThan(0);
    await set(depth, '100');
    await expect(read('pieces'), shape).toHaveText(all);
    expect(number(await read('taken').textContent())).toBeGreaterThan(taken);
    await expect(read('open')).toHaveText('0');
  }
  // Away from the middle, the saw only meets one side of the upright ring at first.
  await set(demo.getByLabel('Shape'), 'ring');
  await set(depth, '50');
  await expect(read('pieces')).toHaveText('1');
});
