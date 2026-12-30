import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

const PAGE = 'gradient-descent';
demos({ 'gradient-descent': PAGE, 'gradient-descent-valley': PAGE, 'gradient-descent-race': PAGE });

test('gradient-descent: the limit for the step size is exact', async ({ page }) => {
  const { demo, read } = await openDemo(page, PAGE, 'gradient-descent');
  const end = async (size: string) => {
    await set(demo.getByRole('slider', { name: 'Step size' }), size);
    await demo.locator('.player input').press('End');
    await drawn(page);
    return number(await read('now').textContent());
  };
  expect(await end('1.9')).toBeLessThan(0.2);
  await expect.poll(() => end('2')).toBe(3);
  expect(await end('2.1')).toBeGreaterThan(10);
  await expect(demo).toContainText('Too large');
  expect(await end('1')).toBe(0);
  await demo.getByRole('button', { name: 'Zigzag' }).click();
  await expect(read('left')).toHaveText('86%');
});

test('gradient-descent-valley: momentum needs fewer steps, most of all in a narrow valley', async ({ page }) => {
  const { demo, read } = await openDemo(page, PAGE, 'gradient-descent-valley');
  const steps = async () => [number(await read('plain').textContent()), number(await read('heavy').textContent())];
  const [plain, heavy] = await steps();
  expect(heavy).toBeLessThan(0.6 * plain);
  await set(demo.getByLabel('How narrow the valley is'), '100');
  const [slow] = await steps();
  expect(slow).toBeGreaterThan(3 * plain);
  await demo.getByRole('button', { name: 'Best step for momentum' }).click();
  await expect(read('plain')).toHaveText('never');
  expect((await steps())[1]).toBeLessThan(80);
});

test('gradient-descent-race: a large step throws two of them out of the banana valley', async ({ page }) => {
  const { demo, read } = await openDemo(page, PAGE, 'gradient-descent-race');
  await set(demo.getByLabel('Landscape', { exact: true }), 'banana');
  await set(demo.getByLabel('Step size of all'), '-1');
  await expect(read('height-plain')).toHaveText('flew away', { timeout: 15_000 });
  await expect(read('height-momentum')).toHaveText('flew away');
  await expect(read('height-adam')).not.toHaveText('flew away');
});

test('gradient-descent-race: a click moves the start and a drag turns the picture', async ({ page }) => {
  const { demo } = await openDemo(page, PAGE, 'gradient-descent-race');
  const box = (await demo.locator('canvas').boundingBox())!;
  const start = demo.getByLabel('Start, left to right');
  await expect(start).toHaveValue('0.2');
  await page.mouse.click(box.x + 0.55 * box.width, box.y + 0.4 * box.height);
  await expect(start).not.toHaveValue('0.2');
  const before = await start.inputValue();
  const picture = await snapshot(demo);
  await page.mouse.move(box.x + 200, box.y + 200);
  await page.mouse.down();
  await page.mouse.move(box.x + 320, box.y + 220, { steps: 5 });
  await page.mouse.up();
  await expect(start).toHaveValue(before);
  expect(await snapshot(demo)).not.toBe(picture);
});

test('gradient-descent-valley: the map and the landscape show the same walk', async ({ page }) => {
  const { demo } = await openDemo(page, PAGE, 'gradient-descent-valley');
  await demo.getByRole('button', { name: 'Pause' }).click();
  await drawn(page);
  const box = (await demo.locator('canvas').boundingBox())!;
  const drag = async () => {
    await page.mouse.move(box.x + 60, box.y + 0.9 * box.height);
    await page.mouse.down();
    await page.mouse.move(box.x + 160, box.y + 0.8 * box.height, { steps: 4 });
    await page.mouse.up();
    await drawn(page);
  };
  const landscape = await snapshot(demo);
  await demo.getByRole('button', { name: '2D' }).click();
  await page.waitForTimeout(1200);
  const map = await snapshot(demo);
  expect(map).not.toBe(landscape);
  await drag();
  expect(await snapshot(demo)).toBe(map);
  await demo.getByRole('button', { name: '3D' }).click();
  await page.waitForTimeout(1200);
  expect(await snapshot(demo)).toBe(landscape);
  await drag();
  expect(await snapshot(demo)).not.toBe(landscape);
});
