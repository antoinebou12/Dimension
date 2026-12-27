import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'dem-3d': 'dem-3d', 'dem-3d-touch': 'dem-3d', 'dem-3d-hourglass': 'dem-3d', 'dem-3d-shaker': 'dem-3d' });

test('dem-3d: grains with corners form a steeper heap', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'dem-3d');
  const heap = async () => {
    await expect(read('state')).toHaveText('At rest', { timeout: 60_000 });
    return number(await read('angle').textContent());
  };
  const round = await heap();
  expect(round).toBeGreaterThan(18);
  expect(round).toBeLessThan(31);
  await set(demo.getByLabel('Corners'), '0.3');
  await expect(read('state')).toHaveText('Fall into the tube');
  expect(await heap()).toBeGreaterThan(round + 2);
});

test('dem-3d-touch: the force has the length that friction allows, in every direction', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'dem-3d', 'dem-3d-touch');
  const force = async (name: string) => number(await read(name).textContent());
  await demo.getByRole('button', { name: 'Lift the grain' }).click();
  await expect(read('state')).toHaveText('Sticks');
  await expect(read('sideways')).toHaveText('0 N');
  const map = demo.locator('canvas').nth(1);
  const box = (await map.boundingBox())!;
  const at = (x: number, y: number) => [box.x + (0.5 + x) * box.width, box.y + (0.5 + y) * box.height] as const;
  // A tiny pull is held by the spring, and a long one slips.
  await page.mouse.move(...at(0, 0));
  await page.mouse.down();
  await page.mouse.move(...at(0.02, 0.02));
  await expect(read('state')).toHaveText('Sticks');
  expect(await force('sideways')).toBeGreaterThan(0);
  expect(await force('sideways')).toBeLessThan(await force('limit'));
  for (const [x, y] of [[0.3, 0.3], [-0.3, 0.1], [0, -0.35]]) {
    await page.mouse.move(...at(x, y), { steps: 5 });
    await expect(read('state')).toHaveText('Slips');
    expect(await force('sideways')).toBe(await force('limit'));
  }
  await page.mouse.up();
});

test('dem-3d-hourglass: a wide neck lets everything through, and a narrow one jams', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'dem-3d', 'dem-3d-hourglass');
  await expect(read('state')).toHaveText('Everything is through', { timeout: 60_000 });
  expect(await read('flow').textContent().then(number)).toBeGreaterThan(120);
  await demo.getByRole('button', { name: 'Turn it over' }).click();
  await expect(read('passed')).toHaveText(/^\d{1,2} of 600$/);
  await set(demo.getByRole('slider', { name: 'Neck' }), '1.5');
  await expect(read('state')).toHaveText('Jammed', { timeout: 60_000 });
  await expect(read('flow')).toHaveText('0');
});

test('dem-3d-shaker: the large ball comes up when the box shakes', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'dem-3d', 'dem-3d-shaker');
  await expect(read('state')).toHaveText('At the top', { timeout: 80_000 });
  await set(demo.getByLabel('Strength'), '0');
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect(read('state')).toHaveText('At the bottom');
  await page.waitForTimeout(3000);
  await expect(read('state')).toHaveText('At the bottom');
});
