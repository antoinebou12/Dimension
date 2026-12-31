import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ mud: 'mud', 'mud-slope': 'mud', 'mud-yield': 'mud' });

test('mud: a boot sticks in mud and not in sand, and slurry runs out of a tilted box', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'mud');
  const value = async (name: string) => number(await read(name).textContent());
  const canvas = demo.locator('canvas');
  const pull = async (water: number) => {
    await set(demo.getByLabel('Water'), String(water));
    await demo.getByRole('button', { name: 'Start again' }).click();
    await expect(read('thing')).toHaveText('–');
    await canvas.scrollIntoViewIfNeeded();
    const box = (await canvas.boundingBox())!;
    // The boot stands for a fixed time in the simulation, so the speed of the computer does not matter.
    await page.mouse.click(box.x + 0.5 * box.width, box.y + 0.5 * box.height);
    await expect(read('thing')).toHaveText(/ N$/, { timeout: 30_000 });
    return value('thing');
  };
  const [sand, mud] = [await pull(0), await pull(57)];
  expect(mud).toBeGreaterThan(4 * sand);

  await set(demo.getByLabel('Water'), '75');
  await set(demo.getByLabel('Tilt the box'), '20');
  await expect(demo.locator('.caption')).toContainText('over the edge', { timeout: 30_000 });
});

test('mud-slope: a thick layer flows where a thin one stays, and sand does not care', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'mud', 'mud-slope');
  const limit = async (name: string) => number(await read(name).textContent());
  await set(demo.getByRole('slider', { name: 'Thickness' }), '6');
  const [sand, thin] = [await limit('sand'), await limit('mud')];
  await expect(read('plug')).toHaveText('all of it, at rest');
  await set(demo.getByRole('slider', { name: 'Thickness' }), '20');
  expect(await limit('sand')).toBe(sand);
  expect(await limit('mud')).toBeLessThan(0.6 * thin);
  await expect.poll(() => limit('speed'), { timeout: 30_000 }).toBeGreaterThan(1);
});

test('mud-yield: pressure makes sand stronger and leaves mud as it is', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'mud', 'mud-yield');
  const limit = async (name: string) => {
    await demo.getByRole('button', { name, exact: true }).click();
    await drawn(page);
    return number(await read('limit').textContent());
  };
  const plane = demo.locator('canvas').first();
  const box = (await plane.boundingBox())!;
  const drag = (x: number) => plane.click({ position: { x: x * box.width, y: 0.2 * box.height } });
  await drag(0.55);
  const before = [await limit('Dry sand'), await limit('Mud')];
  await drag(0.85);
  const after = [await limit('Dry sand'), await limit('Mud')];
  expect(after[0]).toBeGreaterThan(1.5 * before[0]);
  expect(after[1]).toBe(before[1]);
  await expect(read('rate')).toContainText('per second');
});
