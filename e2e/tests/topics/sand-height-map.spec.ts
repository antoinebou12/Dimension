import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'sand-height-map': 'sand-height-map', 'sand-slope': 'sand-height-map' });

test('sand-height-map: a ball leaves a track, and only pouring adds sand', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'sand-height-map');
  const value = async (name: string) => number(await read(name).textContent());
  const box = (await demo.locator('canvas').boundingBox())!;
  const at = (x: number, y: number) => [box.x + x * box.width, box.y + y * box.height] as const;
  const before = await value('volume');
  const depths: number[] = [];
  for (const material of ['wood', 'steel']) {
    await demo.getByLabel('Ball of').selectOption(material);
    await page.mouse.move(...at(0.35, 0.35));
    await page.mouse.down();
    await page.mouse.move(...at(0.5, 0.45), { steps: 4 });
    await page.mouse.up();
    await page.waitForTimeout(300);
    await expect(read('speed')).toHaveText('0 m/s', { timeout: 30_000 });
    depths.push(await value('deep'));
  }
  expect(depths[1]).toBeGreaterThan(depths[0] + 3);
  expect(await value('volume')).toBe(before);

  await demo.getByRole('button', { name: 'Pour sand' }).click();
  await page.mouse.move(...at(0.4, 0.5));
  await page.mouse.down();
  await expect.poll(() => value('volume'), { timeout: 30_000 }).toBeGreaterThan(before + 0.03);
  await page.mouse.up();
  await expect(read('sliding')).toHaveText('0 cm³/s', { timeout: 30_000 });
  expect(await value('steepest')).toBeLessThanOrEqual(34);
});

test('sand-slope: a block slides until no pair is too steep, also after the angle gets smaller', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sand-height-map', 'sand-slope');
  const steepest = async () => number(await read('steepest').textContent());
  const volume = await read('volume').textContent();
  for (const angle of [32, 20]) {
    await set(demo.getByLabel('Angle of rest'), String(angle));
    await expect.poll(steepest, { timeout: 30_000 }).toBeLessThanOrEqual(angle + 2);
    await expect(read('pairs')).toHaveText('0');
  }
  await expect(read('volume')).toHaveText(volume!);
});
