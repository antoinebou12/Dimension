import { test, expect, type Locator } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ fem: 'fem', 'fem-mesh': 'fem' });

/** Pixels of a place in meters. The picture shows 0.272 m of width around (0.106, 0). */
async function pixels(canvas: Locator, x: number, y: number) {
  const { width, height } = (await canvas.boundingBox())!;
  const scale = Math.min(width / 0.272, height / 0.286);
  return { x: width / 2 + (x - 0.106) * scale, y: height / 2 - y * scale };
}

/** Waits until a number stays the same for half a second, and returns it. */
async function settled(read: () => Promise<number>) {
  let last = Number.NaN;
  await expect.poll(async () => {
    const before = last;
    last = await read();
    return last === before;
  }, { timeout: 20_000, intervals: [500] }).toBe(true);
  return last;
}

test('fem: the bar follows the hand and comes back', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'fem');
  const tip = async () => number(await read('tip').textContent());
  await expect.poll(tip).toBeGreaterThan(60);
  await set(demo.getByLabel('Force down'), '5');
  await expect.poll(tip).toBeGreaterThan(80);
  // The whole force has at most 5 N, so the other slider gives way.
  await set(demo.getByLabel('Force along the bar'), '5');
  await expect(demo.getByLabel('Force down')).toHaveValue('0');
  await demo.getByRole('button', { name: 'Let go' }).click();
  await expect.poll(tip, { timeout: 15_000 }).toBeLessThan(0.01);
  expect(number(await read('most').textContent())).toBeLessThan(0.1);

  // Now with the pointer.
  const canvas = demo.locator('canvas').first();
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  const [from, to] = [await pixels(canvas, 0.2, 0), await pixels(canvas, 0.2, -0.07)];
  await page.mouse.move(box.x + from.x, box.y + from.y);
  await page.mouse.down();
  await page.mouse.move(box.x + to.x, box.y + to.y, { steps: 5 });
  await expect.poll(tip).toBeGreaterThan(50);
  // The end comes to rest between its old place and the pointer, and the spring of the hand, with
  // 1 N for 4.5 mm, pulls it the rest of the way.
  const rest = await settled(tip);
  expect(rest).toBeGreaterThan(50);
  expect(rest).toBeLessThan(60);
  const force = async () => Number(await demo.getByLabel('Force down').inputValue());
  expect(await force()).toBeCloseTo((70 - rest) / 4.5, 0);
  // It keeps its force when the pointer lets go, so nothing moves.
  const held = await force();
  await page.mouse.up();
  await page.waitForTimeout(500);
  expect(await force()).toBe(held);
  expect(Math.abs((await tip()) - rest)).toBeLessThan(1.5);
});

test('fem: a click picks a triangle, and the upper side is pulled', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'fem');
  await expect.poll(async () => number(await read('tip').textContent())).toBeGreaterThan(60);
  const title = demo.getByRole('heading', { level: 3 });
  await expect(title).toHaveText('Triangle 1 of 160');
  const stretch = async () => number((await read('short').textContent())!.split(': ')[1]);
  expect(await stretch()).toBeLessThan(-5);

  // At the wall, next to the upper side.
  const canvas = demo.locator('canvas').first();
  await canvas.click({ position: await pixels(canvas, 0.007, 0.017) });
  await drawn(page);
  await expect(title).not.toHaveText('Triangle 1 of 160');
  expect(number((await read('long').textContent())!.split(': ')[1])).toBeGreaterThan(5);
});

test('fem-mesh: smaller triangles get closer to beam theory', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'fem', 'fem-mesh');
  let before = 0;
  for (const [count, part] of [[10, 29], [40, 62], [160, 86], [640, 96], [2560, 98]]) {
    await demo.getByRole('button', { name: `${count} triangles`, exact: true }).click();
    await expect(read('part')).toHaveText(`${part}%`);
    const [tip, theory] = [number(await read('tip').textContent()), number(await read('theory').textContent())];
    expect(tip).toBeGreaterThan(before);
    expect(Math.abs((100 * tip) / theory - part)).toBeLessThan(1);
    before = tip;
  }
});
