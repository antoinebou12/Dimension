import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'sewn-clothes': 'sewn-clothes', 'sewn-clothes-strip': 'sewn-clothes', 'sewn-clothes-solver': 'sewn-clothes' });

test('sewn-clothes: the seams close and the skirt hangs on the form', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'sewn-clothes');
  await expect(read('state')).toHaveText('Two flat pieces');
  await demo.getByRole('button', { name: 'Sew' }).click();
  await expect(read('state')).toHaveText('Sewn', { timeout: 40_000 });
  await expect(demo.getByRole('button', { name: 'Turn the form' })).toBeEnabled();
  await expect.poll(async () => number(await read('hem').textContent()), { timeout: 20_000 }).toBeGreaterThan(38);
  expect(number(await read('hem').textContent())).toBeLessThan(60);
});

test('sewn-clothes-strip: the bias cut is much softer than the warp', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sewn-clothes', 'sewn-clothes-strip');
  const angle = demo.getByRole('slider', { name: /^Angle of the threads/ });
  const force = async () => number(await read('force').textContent());
  const bias = await force();
  await set(angle, '0');
  await expect.poll(force).toBeGreaterThan(5 * bias);
  const warp = await force();
  await set(angle, '45');
  await expect.poll(force).toBeLessThan(warp / 5);
});

test('sewn-clothes-solver: conjugate gradients with blocks are the fastest', async ({ page }) => {
  const { demo } = await openDemo(page, 'sewn-clothes', 'sewn-clothes-solver');
  await set(demo.getByRole('slider', { name: /^Round/ }), '180');
  await expect.poll(async () => {
    const errors = await demo.locator('[data-value="error"]').allTextContents();
    const [relaxed, , blocks] = errors.map((text) => number(text));
    return blocks / relaxed;
  }).toBeLessThan(0.01);
});
