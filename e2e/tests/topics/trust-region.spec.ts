import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({ 'trust-region': 'trust-region', 'trust-region-dogleg': 'trust-region', 'trust-region-starts': 'trust-region' });

test('trust-region: from every landscape, the last try is at the lowest point', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'trust-region');
  const steps = demo.getByRole('slider', { name: 'Try' });
  for (const land of ['Banana valley', "Rosenbrock's valley", 'Hills and dips', 'Four valleys', 'A pass']) {
    await demo.getByRole('button', { name: land }).click();
    await steps.press('End');
    await expect(demo).toContainText('Arrived');
    expect(number(await read('far').textContent())).toBeLessThan(1e-3);
  }
});

test('trust-region: a wrong promise is not taken, and the circle shrinks', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'trust-region');
  await demo.getByRole('button', { name: "Rosenbrock's valley" }).click();
  await set(demo.getByLabel('First radius'), '2');
  const steps = demo.getByRole('slider', { name: 'Try' });
  const last = Number(await steps.getAttribute('max'));
  for (let step = 0; step < last; step++) {
    await set(steps, String(step));
    const ratio = number(await read('ratio').textContent());
    const radius = number(await read('radius').textContent());
    if (ratio > 0.1) continue;
    await expect(demo).toContainText('takes a smaller circle');
    await set(steps, String(step + 1));
    expect(number(await read('radius').textContent())).toBeLessThan(radius);
    return;
  }
  throw new Error('every step was taken');
});

test('trust-region-dogleg: the path is better than straight downhill, and a pass has no path', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'trust-region', 'trust-region-dogleg');
  const [down, path] = [number(await read('down').textContent()), number(await read('path').textContent())];
  expect(down).toBeLessThan(path);
  expect(path).toBeLessThanOrEqual(100);
  await set(demo.getByLabel('Radius of the circle'), '4.5');
  await expect(read('path')).toContainText('100%');
  await demo.getByRole('button', { name: 'A pass' }).click();
  await expect(read('path')).toHaveText('no path');
});

test('trust-region-dogleg: the place can be dragged', async ({ page }) => {
  const { demo } = await openDemo(page, 'trust-region', 'trust-region-dogleg');
  const canvas = demo.locator('canvas').first();
  const box = (await canvas.boundingBox())!;
  const scale = Math.min(box.width / 8, box.height / 5.8);
  const [x, y] = [box.x + box.width / 2 - 2.6 * scale, box.y + box.height / 2 + 0.6 * scale];
  const before = await snapshot(demo);
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 60, y - 90, { steps: 4 });
  await page.mouse.up();
  await expect.poll(() => snapshot(demo)).not.toBe(before);
});

test('trust-region-starts: with a circle, no start ends on a pass', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'trust-region', 'trust-region-starts');
  for (const land of ['A pass', 'Hills and dips', 'Four valleys']) {
    await demo.getByRole('button', { name: land }).click();
    await expect(read('circle')).toContainText('100%', { timeout: 15_000 });
    await expect.poll(async () => number(await read('newton').textContent()), { timeout: 15_000 }).toBeLessThan(95);
  }
});
