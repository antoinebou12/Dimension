import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ journal: 'lubrication', 'lubrication-3d': 'lubrication', lubrication: 'lubrication' });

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

test('journal: a slow shaft touches the wall, and a fast one swims', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'lubrication', 'journal');
  await expect(read('regime')).toHaveText('Full film');
  const thin = number(await read('gap').textContent());
  await set(demo.getByRole('slider', { name: 'Speed' }), '4');
  await expect.poll(async () => number(await read('gap').textContent()), { timeout: 20_000 }).toBeGreaterThan(1.3 * thin);
  await set(demo.getByRole('slider', { name: 'Speed' }), '0.3');
  await expect(read('regime')).toHaveText('Boundary', { timeout: 30_000 });
  // It sinks further until the bumps carry most of the load.
  await expect.poll(async () => number(await read('bumps').textContent()), { timeout: 20_000 }).toBeGreaterThan(50);
  expect(number(await read('friction').textContent())).toBeGreaterThan(0.05);
});
