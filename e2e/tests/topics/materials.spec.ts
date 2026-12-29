import { test, expect } from '@playwright/test';
import { demos, drawn, openDemo } from '../pages';

demos({ materials: 'materials' });

test('materials: renders showcase and switches to subsurface and dielectric presets', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'materials');
  await expect(read('passes')).toContainText('spp');
  await demo.getByRole('button', { name: 'Subsurface wax' }).click();
  await drawn(page);
  await expect(read('preset')).toHaveText('Subsurface wax');
  await demo.getByRole('button', { name: 'Frosted emerald' }).click();
  await drawn(page);
  await expect(read('preset')).toHaveText('Frosted emerald');
});
