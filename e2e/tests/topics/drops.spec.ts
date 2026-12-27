import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({ drops: 'drops', 'drops-pressure': 'drops', 'drops-steps': 'drops' });

/** Which part of the picture is water, in a range of its width. */
const wet = (demo: Locator, from = 0, to = 1) =>
  demo.locator('canvas').first().evaluate((el: HTMLCanvasElement, [from, to]) => {
    const [left, width] = [Math.round(from * el.width), Math.max(1, Math.round((to - from) * el.width))];
    const { data } = el.getContext('2d')!.getImageData(left, 0, width, el.height);
    let count = 0;
    for (let i = 0; i < data.length; i += 4) count += Number(data[i + 2] > data[i] + 120);
    return count / (data.length / 4);
  }, [from, to]);

test('drops: a click adds water, and a pause stops it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'drops');
  const canvas = demo.locator('canvas').first();
  const before = await wet(demo);
  expect(before).toBeGreaterThan(0.08);
  await canvas.click({ position: { x: 60, y: 60 } });
  await expect.poll(() => wet(demo)).toBeGreaterThan(before + 0.008);
  await demo.getByRole('button', { name: 'Pause' }).click();
  await page.waitForTimeout(100);
  const still = await snapshot(demo);
  await page.waitForTimeout(300);
  expect(await snapshot(demo)).toBe(still);
  // 4 mm in 160 cells.
  await expect(read('cell')).toHaveText('0.025 mm');
});

test('drops: water climbs higher in a thinner tube', async ({ page }) => {
  test.setTimeout(60_000);
  const { demo } = await openDemo(page, 'drops');
  await demo.getByRole('button', { name: 'Thin tubes' }).click();
  // The insides of the tubes with a gap of 5, 10 and 20 cells, out of 160.
  const inside = (from: number, to: number) => wet(demo, from / 160, to / 160);
  await expect.poll(async () => (await inside(67, 75)) - (await inside(108, 124)), { timeout: 40_000 }).toBeGreaterThan(0.04);
  await expect.poll(async () => (await inside(35, 38)) - (await inside(67, 75)), { timeout: 40_000 }).toBeGreaterThan(0.04);
});

test('drops: mist turns into drops by itself', async ({ page }) => {
  const { demo } = await openDemo(page, 'drops');
  await demo.getByRole('button', { name: 'Mist' }).click();
  await expect.poll(() => wet(demo), { timeout: 25_000 }).toBeGreaterThan(0.12);
});

test('drops-pressure: without enough attraction there is no water', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'drops', 'drops-pressure');
  expect(number(await read('ratio').textContent())).toBe(22);
  const pull = demo.getByRole('slider');
  await set(pull, '3.9');
  await expect(read('water')).toHaveText('–');
  await expect(demo).toContainText('has to be above 4');
  await set(pull, '4.5');
  expect(number(await read('ratio').textContent())).toBeGreaterThan(1.5);
});

test('drops-steps: nothing gets lost, and the bump spreads', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'drops', 'drops-steps');
  const step = demo.getByRole('slider', { name: /step/ });
  await set(step, '1');
  await expect(read('middle')).toHaveText('1.800');
  await set(step, '2');
  // The part that rests is 4/9, so 4/9 of the extra 0.8 stays.
  await expect(read('middle')).toHaveText('1.356');
  for (const half of ['5', '10', '16']) {
    await set(step, half);
    await expect(read('total')).toHaveText('45.800');
  }
});
