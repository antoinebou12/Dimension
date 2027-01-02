import { test, expect } from '@playwright/test';
import { demos } from '../pages';

demos({ excavation: 'excavation' });

test('excavation controls the running Studio in both dimensions', async ({ page }) => {
  test.slow();
  await page.goto('/demos/excavation/');
  const bench = page.locator('[data-demo="excavation"]');
  const state = () => bench.locator('iframe').evaluate((el: HTMLIFrameElement) =>
    (el.contentWindow as any).DimensionStudio?.state());
  let firstCanvas;
  for (const space of ['2d', '3d']) {
    if (space === '3d') await bench.locator('[data-space="excavation"]').click();
    await expect(bench).toHaveAttribute('data-state', 'ready', { timeout: 30000 });
    await expect.poll(async () => (await state()).space).toBe(space);
    await bench.locator('[data-tool="sculpt"]').click();
    await expect.poll(async () => (await state()).tool).toBe('sculpt');
    await bench.locator('[data-tool="field"]').click();
    await expect.poll(async () => (await state()).tool).toBe('field');
    await bench.getByLabel('Local field').selectOption('probe');
    const frame = bench.frameLocator('iframe');
    const canvas = frame.getByTestId('canvas');
    if (firstCanvas) expect(await canvas.evaluate((el, first) => el === first, firstCanvas)).toBe(true);
    else firstCanvas = await canvas.elementHandle();
    await canvas.hover();
    await expect(frame.getByTestId('readout')).toContainText(/Probe found|No dynamic body/);
    await bench.locator('[data-action="play"]').click();
    await expect.poll(async () => (await state()).playing).toBe(true);
    for (const tool of ['grab', 'select']) {
      await bench.locator(`[data-tool="${tool}"]`).click();
      await expect.poll(async () => (await state()).tool).toBe(tool);
      await expect.poll(async () => (await state()).playing).toBe(true);
    }
    await bench.locator('[data-action="pause"]').click();
  }
});
