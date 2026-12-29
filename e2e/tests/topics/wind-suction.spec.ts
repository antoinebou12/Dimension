import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ 'wind-suction': 'wind-suction', 'suction-cup': 'wind-suction' });

test('wind-suction: flag extends in strong wind', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wind-suction');
  await set(demo.getByLabel('Wind speed'), '12');
  await expect.poll(async () => number(await read('reach').textContent()), { timeout: 10_000 }).toBeGreaterThan(1.0);
});

test('suction-cup: pops off at steep peel angle and re-attaches', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wind-suction', 'suction-cup');
  await drawn(page);
  await expect(read('status')).toHaveText('SEALED');
  await set(demo.getByRole('slider', { name: /^Pull force/ }), '300');
  await set(demo.getByRole('slider', { name: /^Peel angle/ }), '70');
  await drawn(page);
  await expect(read('status')).toHaveText('POPPED OFF');
  await set(demo.getByRole('slider', { name: /^Pull force/ }), '50');
  await set(demo.getByRole('slider', { name: /^Peel angle/ }), '0');
  await demo.getByRole('button', { name: 'Re-attach cup' }).click();
  await expect(read('status')).toHaveText('SEALED');
});
