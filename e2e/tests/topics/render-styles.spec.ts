import { test, expect } from '@playwright/test';
import { demos, openDemo, set, snapshot } from '../pages';

demos({ 'render-styles': 'render-styles', 'render-styles-tones': 'render-styles' });

test('render-styles: each style has its own picture and slider', async ({ page }) => {
  const { demo } = await openDemo(page, 'render-styles');
  const seen = new Set([await snapshot(demo)]);
  for (const [name, slider] of [
    ['Cartoon', 'Steps of light'],
    ['Printed dots', 'Space between dots'],
    ['Oil paint', 'Size of the brush'],
  ]) {
    await demo.getByRole('button', { name }).click();
    await expect(demo.getByLabel(slider)).toBeVisible();
    // After a short rest, the picture gets all of its pixels.
    await expect(demo.locator('[data-value="size"]')).toHaveText('800 × 450');
    await expect.poll(async () => seen.has(await snapshot(demo))).toBe(false);
    seen.add(await snapshot(demo));
  }
  await expect(demo.getByLabel('Steps of light')).toBeHidden();
  const before = await snapshot(demo);
  await set(demo.getByLabel('Place of the lamp'), '90');
  await expect.poll(() => snapshot(demo)).not.toBe(before);
});
