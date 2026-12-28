import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo } from '../pages';

demos({ 'stencil-buffer': 'stencil' });

test('stencil: switches effects and pipeline stages with live mask stats', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'stencil', 'stencil-buffer');
  for (const eff of ['Selection outline', 'Doorway portal', 'Planar mirror', 'Shadow volume']) {
    await demo.getByRole('button', { name: eff }).click();
    await drawn(page);
    expect(number(await read('nonzero').textContent())).toBeGreaterThan(0);
  }
  await demo.getByRole('button', { name: 'Pass 1 (write mask)' }).click();
  await drawn(page);
  expect(number(await read('nonzero').textContent())).toBeGreaterThan(0);
});
