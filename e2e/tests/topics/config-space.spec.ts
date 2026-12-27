import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'config-space': 'config-space', 'config-space-tree': 'config-space', 'config-space-glass': 'config-space' });

test('config-space: the dot tells when the arm touches something', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'config-space');
  const [shoulder, elbow] = [/^Angle of the shoulder/, /^Angle of the elbow/].map((name) => demo.getByRole('slider', { name }));
  await set(shoulder, '90');
  await set(elbow, '0');
  await expect(demo.locator('.caption')).toContainText('Nothing is in the way');
  await expect(read('hand')).toHaveText('x 0.00 m, y 1.80 m');
  await set(shoulder, '44');
  await expect(demo.locator('.caption')).toContainText('touches obstacle A');
  await expect(read('room')).toHaveText('none');
});

test('config-space: the other elbow brings the hand to the same place', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'config-space');
  const [hand, pose] = [await read('hand').textContent(), await read('pose').textContent()];
  await demo.getByRole('button', { name: 'Other elbow' }).click();
  await expect(read('hand')).toHaveText(hand!);
  await expect(read('pose')).not.toHaveText(pose!);
});

test('config-space: dragging the dot moves the arm', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'config-space');
  const before = await read('pose').textContent();
  const box = (await demo.locator('canvas').nth(1).boundingBox())!;
  await page.mouse.click(box.x + 0.5 * box.width, box.y + 0.25 * box.height);
  await expect(read('pose')).not.toHaveText(before!);
});

test('config-space-tree: shortcuts make the path shorter', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'config-space', 'config-space-tree');
  await demo.getByRole('slider', { name: /^Step/ }).press('End');
  await expect(demo.locator('.caption')).toContainText('The trees have met');
  await set(demo.getByRole('slider', { name: /^Tries of a shortcut/ }), '100');
  const [raw, short] = [number(await read('raw').textContent()), number(await read('short').textContent())];
  expect(short).toBeLessThan(0.95 * raw);
  await demo.getByRole('button', { name: 'Other random numbers' }).click();
  await expect(read('raw')).not.toHaveText(`${raw}°`);
});

test('config-space-glass: only the rule keeps the water in the glass', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'config-space', 'config-space-glass');
  // The trees need a few frames.
  await expect(read('worst')).toHaveText('below 0.001', { timeout: 15_000 });
  await expect(read('water')).toHaveText('100%');
  await demo.getByRole('button', { name: 'No rule' }).click();
  await expect.poll(async () => number(await read('worst').textContent()), { timeout: 15_000 }).toBeGreaterThan(30);
  await expect.poll(async () => number(await read('water').textContent()), { timeout: 10_000 }).toBeLessThan(90);
  await demo.getByRole('button', { name: 'Keep the hand on the rail' }).click();
  await expect(read('worst')).toHaveText('below 0.001', { timeout: 15_000 });
  await expect(read('water')).toHaveText('no glass');
});
