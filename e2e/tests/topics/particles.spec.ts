import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ particles: 'particles', 'particles-layers': 'particles' });

test('particles: each kind moves, and each stage changes the picture', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'particles');
  await set(demo.getByRole('slider', { name: /^Particles/ }), '12');
  const rate = () => read('rate').textContent().then((text) => number((text ?? '').replace(/[^\d.]/g, '')));
  const fire = await rate();
  expect(fire).toBeGreaterThan(100);
  await demo.getByRole('button', { name: 'Snow' }).click();
  await drawn(page);
  expect(await rate()).not.toBe(fire);

  await demo.getByRole('button', { name: 'Pause or go on' }).click();
  await expect.poll(async () => (await snapshot(demo)) === (await snapshot(demo))).toBe(true);
  const still = await snapshot(demo);
  const stage = demo.getByLabel('Pictures', { exact: true });
  await stage.click();
  await expect.poll(() => snapshot(demo)).not.toBe(still);
});

test('particles-layers: the order of see-through cards matters, unless they add light', async ({ page }) => {
  const { demo } = await openDemo(page, 'particles', 'particles-layers');
  const order = async (name: string) => {
    await demo.getByRole('button', { name }).click();
    await drawn(page);
  };
  // The first canvas shows the cards from the side, where the order changes nothing.
  const eye = demo.locator('div:has(> canvas[aria-label^="What the eye sees"])');
  const far = await snapshot(eye);
  await order('Near ones first');
  expect(await snapshot(eye)).not.toBe(far);
  await demo.getByLabel('Glow: add the light').check();
  await drawn(page);
  const near = await snapshot(eye);
  await order('Far ones first');
  expect(await snapshot(eye)).toBe(near);
});
