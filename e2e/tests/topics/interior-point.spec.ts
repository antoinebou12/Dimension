import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'interior-point-barrier': 'interior-point', 'interior-point': 'interior-point', 'interior-point-walls': 'interior-point' });

test('interior-point-barrier: a weaker barrier lets the place come closer to the best one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'interior-point', 'interior-point-barrier');
  let last = Infinity;
  for (const power of ['1', '0', '-1', '-2', '-4']) {
    await set(demo.getByLabel('Weight of the barrier'), power);
    const above = number(await read('above').textContent());
    expect(above).toBeLessThan(last);
    expect(above).toBeLessThanOrEqual(1.01 * number(await read('bound').textContent()));
    last = above;
  }
});

test('interior-point: both walks arrive, and round walls have no corners', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'interior-point');
  const steps = demo.getByRole('slider', { name: 'Step' });
  await steps.press('End');
  await expect(read('corners')).toContainText('done after');
  expect(number(await read('gap').textContent())).toBeLessThan(1e-8);
  await demo.getByRole('button', { name: 'Round walls' }).click();
  await expect(read('corners')).toHaveText('no corners');
  await steps.press('End');
  await expect(demo).toContainText('the simplex method cannot be used');
  expect(number(await read('gap').textContent())).toBeLessThan(1e-8);
});

test('interior-point: the dial turns the direction', async ({ page }) => {
  const { demo } = await openDemo(page, 'interior-point');
  await demo.getByRole('button', { name: '2D' }).click();
  await page.waitForTimeout(1200);
  const box = (await demo.locator('canvas').first().boundingBox())!;
  await page.mouse.move(box.x + 46, box.y + 46);
  await page.mouse.down();
  await page.mouse.move(box.x + 46, box.y + 75, { steps: 3 });
  await page.mouse.up();
  await expect(demo.getByLabel('Direction where it gets cheaper')).toHaveValue('270');
});

test('interior-point-walls: only the walk along the corners gets longer', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'interior-point', 'interior-point-walls');
  const count = async (walls: string) => {
    await set(demo.getByLabel('Number of walls'), walls);
    return [number(await read('inside').textContent()), number(await read('corners').textContent())];
  };
  const [few, many] = [await count('0'), await count('13')];
  expect(many[0]).toBeLessThan(3 * few[0]);
  expect(many[1]).toBeGreaterThan(20 * Math.max(1, few[1]));
});
