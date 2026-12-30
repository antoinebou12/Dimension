import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

const PAGE = 'adam';
demos({ adam: PAGE, 'adam-rule': PAGE, 'adam-start': PAGE });

test('adam: steeper sides change the slope, but not the step', async ({ page }) => {
  const { demo, read } = await openDemo(page, PAGE, 'adam');
  const step = demo.locator('.player input');
  const values = async (name: string) => [number(await read(`${name}-along`).textContent()), number(await read(`${name}-across`).textContent())];
  await step.press('Home');
  expect(await values('step')).toEqual([0.3, -0.3]);
  const [along, across] = await values('slope');
  await set(demo.getByLabel('The sides are steeper'), '100');
  await step.fill('7');
  const steep = await values('step');
  await set(demo.getByLabel('The sides are steeper'), '10');
  await step.fill('7');
  expect(await values('step')).toEqual(steep);
  expect(Math.abs(across / along)).toBeGreaterThan(4);
});

test('adam-rule: the parts add up to the known methods', async ({ page }) => {
  const { demo, read } = await openDemo(page, PAGE, 'adam-rule');
  const known = (name: string) => demo.getByRole('button', { name, exact: true });
  await expect(known('Gradient descent')).toHaveAttribute('aria-pressed', 'true');
  await demo.getByLabel('Measure the size').check();
  await expect(known('RMSprop')).toHaveAttribute('aria-pressed', 'true');
  await expect(demo.locator('.algorithm')).toContainText('x = x − 0.1 · g / √v');
  await demo.getByLabel('Remember the direction').check();
  await expect(demo.locator('.caption')).toContainText('Only the correction is missing');
  await demo.getByLabel('Correct the start').check();
  await expect(known('Adam')).toHaveAttribute('aria-pressed', 'true');
  await known('Adam').click();
  await known('Momentum').click();
  await expect(demo.getByLabel('Measure the size')).not.toBeChecked();
  // The last four stay, and in this valley the slope alone is far behind.
  await expect(demo.locator('tbody th')).toHaveCount(4);
  await known('Gradient descent').click();
  await demo.locator('.player input').press('End');
  await drawn(page);
  const height = async (id: string) => number(await read(`height-${id}`).textContent());
  expect(await height('000')).toBeGreaterThan(10 * (await height('111')));
  await set(demo.getByLabel('Step size α'), '9');
  await expect(read('height-000')).toHaveText('flew away');
});

test('adam-start: without the correction, the first steps are too long or too short', async ({ page }) => {
  const { demo, read } = await openDemo(page, PAGE, 'adam-start');
  await expect(read('first')).toHaveText('3.2 times');
  expect(number(await read('longest').textContent())).toBeGreaterThan(5);
  await set(demo.getByLabel('Of the square v stays'), '0');
  await expect(read('first')).toHaveText('0.22 times');
});

test('adam-rule: a map in 2D and a landscape in 3D, and the start can be dragged in both', async ({ page }) => {
  const { demo } = await openDemo(page, PAGE, 'adam-rule');
  await demo.locator('.player input').press('End');
  const seen = new Set([await snapshot(demo)]);
  await demo.getByRole('button', { name: '2D' }).click();
  await page.waitForTimeout(1000);
  seen.add(await snapshot(demo));
  const box = (await demo.locator('canvas').first().boundingBox())!;
  // The start is at (−4.2, 1.5) on a map that shows at least 5 to each side.
  const scale = Math.min(box.width / 10, box.height / 4.2);
  await page.mouse.move(box.x + box.width / 2 - 4.2 * scale, box.y + box.height / 2 - 1.5 * scale);
  await page.mouse.down();
  await page.mouse.move(box.x + 0.3 * box.width, box.y + 0.7 * box.height, { steps: 4 });
  await page.mouse.up();
  await drawn(page);
  seen.add(await snapshot(demo));
  expect(seen.size).toBe(3);
});
