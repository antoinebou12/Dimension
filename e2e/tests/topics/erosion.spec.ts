import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, snapshot } from '../pages';

demos({ erosion: 'erosion', 'erosion-drop': 'erosion' });

test('erosion: rain digs, and no earth gets lost', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'erosion');
  await expect.poll(async () => number(await read('off').textContent()), { timeout: 20_000 }).toBeGreaterThan(3);
  await demo.getByRole('button', { name: 'Pause' }).click();
  await drawn(page);
  const [moved, off, kept] = await Promise.all(['moved', 'off', 'kept'].map(async (name) => number(await read(name).textContent())));
  expect(Math.abs(off + kept - 100)).toBeLessThan(0.11);
  // What washes off must be picked up first.
  expect(moved).toBeGreaterThan(off);
  const drops = await read('drops').textContent();
  await page.waitForTimeout(300);
  await expect(read('drops')).toHaveText(drops!);
});

test('erosion-drop: a click lets another drop fall', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'erosion', 'erosion-drop');
  expect(number(await read('steps').textContent())).toBeGreaterThan(5);
  const before = await snapshot(demo);
  await demo.locator('canvas').first().click({ position: { x: 200, y: 300 } });
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(before);
});
