import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'lubrication-3d': 'lubrication', lubrication: 'lubrication' });

test('lubrication-3d: a narrow pad carries less of the load and sinks deeper', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'lubrication', 'lubrication-3d');
  const settled = async (width: string) => {
    await set(demo.getByLabel('Width of the pad'), width);
    await page.waitForTimeout(1500);
    return [number(await read('share').textContent()), number(await read('gap').textContent())];
  };
  const [wide, high] = await settled('24');
  const [narrow, low] = await settled('4');
  expect(narrow).toBeLessThan(wide / 2);
  expect(low).toBeLessThan(high);
});

test('lubrication: speed lifts the pad from the bumps, and a gap that opens carries nothing', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'lubrication');
  await set(demo.getByLabel('Speed of the runner'), '1');
  await expect(async () => expect(number(await read('bumps').textContent())).toBeLessThan(1)).toPass();
  await set(demo.getByLabel('Tilt of the pad'), '-20');
  await expect(async () => {
    expect(number(await read('peak').textContent())).toBe(0);
    expect(number(await read('bumps').textContent())).toBeGreaterThan(99);
  }).toPass();
});
