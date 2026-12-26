import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  'path-tracing': 'path-tracing',
  'path-tracing-paths': 'path-tracing',
  rasterizer: 'rasterizer',
  'rasterizer-cube': 'rasterizer',
  'rasterizer-line': 'rasterizer',
  microfacet: 'microfacet',
  'microfacet-lobe': 'microfacet',
});

test('path-tracing: the noise falls, and asking the lamp has less of it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'path-tracing');
  const noise = async () => ({
    chance: number(await read('chance').textContent()),
    ask: number(await read('ask').textContent()),
  });
  const passes = () => read('passes').textContent().then(number);
  await expect.poll(passes, { timeout: 20_000 }).toBeGreaterThan(5);
  const early = await noise();
  const count = await passes();
  await expect.poll(passes, { timeout: 30_000 }).toBeGreaterThan(5 * count);
  const late = await noise();
  expect(late.chance).toBeLessThan(0.7 * early.chance);
  expect(late.ask).toBeLessThan(0.7 * late.chance);

  await demo.getByRole('button', { name: 'Only random bounces' }).click();
  await expect(read('ask')).toHaveText('–');
  await expect.poll(passes, { timeout: 20_000 }).toBeGreaterThan(1);
});

test('path-tracing-paths: the bars are the light of the paths', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'path-tracing', 'path-tracing-paths');
  const check = async () => {
    const bars = (await demo.locator('.bar-value').allTextContents()).map(number);
    expect(bars).toHaveLength(8);
    const mean = bars.reduce((sum, v) => sum + v, 0) / 8;
    expect(Math.abs(mean - number(await read('mean').textContent()))).toBeLessThan(0.05 * mean + 0.01);
    await expect(read('dark')).toHaveText(`${bars.filter((v) => v === 0).length} of 8`);
    return bars;
  };
  const first = await check();
  await demo.getByRole('button', { name: 'Next 8 paths' }).click();
  await expect(demo.locator('.bars')).toContainText('Path 16');
  expect(await check()).not.toEqual(first);

  // A pixel in the middle of the lamp sees the lamp at once, with every path.
  await set(demo.getByLabel('Pixel from the left'), '100');
  await set(demo.getByLabel('Pixel from the top'), '24');
  const lamp = await check();
  expect(lamp[0]).toBeGreaterThan(5);
  expect(new Set(lamp).size).toBe(1);
  await expect(demo.locator('.caption')).toContainText('the lamp itself');
});

test('rasterizer: three numbers decide, and neighbors share no pixel', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rasterizer');
  const edges = async () => Promise.all([0, 1, 2].map(async (i) => number(await read(`edge-${i}`).textContent())));
  const inside = await edges();
  expect(inside.every((v) => v > 0)).toBe(true);
  // Twice the area of the triangle, and this is the same for every pixel.
  const sum = number(await read('sum').textContent());
  expect(sum).toBe(112);
  expect(inside.reduce((a, b) => a + b, 0)).toBe(sum);

  // Go to the side BC, and then one more to the right.
  const canvas = demo.locator('canvas').first();
  await canvas.focus();
  for (let i = 0; i < 4; i++) await page.keyboard.press('ArrowRight');
  await drawn(page);
  expect((await edges())[0]).toBe(0);
  await expect(demo.locator('.caption')).toContainText('its neighbor BDC does');
  await page.keyboard.press('ArrowRight');
  await drawn(page);
  expect((await edges())[0]).toBeLessThan(0);
  await expect(read('twice')).toHaveText('0');

  // B, C and D are fixed here, so moving A to the line through B and C leaves no triangle.
  await set(demo.getByLabel('Arrow keys move'), '0');
  await canvas.focus();
  for (let i = 0; i < 9; i++) await page.keyboard.press('ArrowUp');
  for (let i = 0; i < 5; i++) await page.keyboard.press('ArrowRight');
  await drawn(page);
  await expect(demo.locator('.caption')).toContainText('no area');
});

test('rasterizer-cube: the perspective changes the picture but not the depth', async ({ page }) => {
  const { demo } = await openDemo(page, 'rasterizer', 'rasterizer-cube');
  await demo.getByLabel('Turn').uncheck();
  await drawn(page);
  const depth = () => demo.locator('canvas').nth(1).evaluate((el: HTMLCanvasElement) => el.toDataURL());
  const before = [await snapshot(demo), await depth()];
  await demo.getByRole('button', { name: 'Without perspective' }).click();
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(before[0]);
  expect(await depth()).toBe(before[1]);
});

test('rasterizer-line: no pixel is more than half a pixel away', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rasterizer', 'rasterizer-line');
  const slider = demo.getByRole('slider', { name: 'Pixel' });
  await set(demo.getByLabel('Height of the right end'), '9');
  await expect(read('count')).toHaveText('20');
  for (let step = 0; step < 20; step++) {
    await set(slider, String(step));
    expect(number(await read('distance').textContent())).toBeLessThanOrEqual(0.5);
  }
  await expect(demo.locator('.caption')).toContainText('The end');
});

test('microfacet: plastic reflects 4% straight on, and metal reflects its color', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'microfacet');
  await expect(read('straight')).toHaveText('32% to 95%, by color');
  await set(demo.getByLabel('Metalness'), '0');
  await expect(read('straight')).toHaveText('4%');
  await expect.poll(async () => number(await read('samples').textContent()), { timeout: 20_000 }).toBeGreaterThan(3);
});

test('microfacet-lobe: rough surfaces lose light and look brightest from a flat direction', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'microfacet', 'microfacet-lobe');
  const value = async (name: string) => number(await read(name).textContent());
  expect(await value('best')).toBeGreaterThan((await value('mirror')) + 5);
  let last = 101;
  for (const roughness of ['0.1', '0.4', '0.7', '1']) {
    await set(demo.getByLabel('Roughness'), roughness);
    const back = await value('back');
    expect(back).toBeLessThan(last);
    last = back;
  }
  expect(last).toBeLessThan(50);
  // A smooth surface is almost a mirror.
  await set(demo.getByLabel('Roughness'), '0.1');
  expect(Math.abs((await value('best')) - 40)).toBeLessThanOrEqual(1);
  await expect(read('again')).toHaveText('0 of 26');
});
