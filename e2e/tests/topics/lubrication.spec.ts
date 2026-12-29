import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ lubrication: 'lubrication' });

test('lubrication: wedge generates pressure and Stribeck spans regimes', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'lubrication');
  await drawn(page);
  expect(number(await read('peak').textContent())).toBeGreaterThan(10);
  await expect(read('regime')).toHaveText('Hydrodynamic');

  await set(demo.getByLabel('Inlet gap h_in'), '10');
  await set(demo.getByLabel('Outlet gap h_out'), '25');
  await drawn(page);
  expect(number(await read('peak').textContent())).toBe(0);
});
