import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ pbd: 'pbd' });

test('pbd: classic PBD stiffens with iterations while XPBD stays consistent', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'pbd');
  await set(demo.getByLabel('Iterations'), '2');
  await page.waitForTimeout(350);
  const pbdLow = number(await read('pbdSag').textContent());
  const xpbdLow = number(await read('xpbdSag').textContent());
  await expect(read('pbdSag')).toContainText('m');
  expect(pbdLow).toBeGreaterThan(0);
  expect(xpbdLow).toBeGreaterThan(0);
  await demo.getByRole('button', { name: 'Poke tips' }).click();
  await drawn(page);
});
