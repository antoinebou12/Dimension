import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ pgs: 'pgs', 'pgs-stack': 'pgs' });

test('pgs: the search ends at the lowest allowed point', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'pgs');
  await set(demo.getByRole('slider', { name: /^Move/ }), '24');
  await expect(read('best')).toHaveText(/, 0\)$/);
  await expect(read('found')).toHaveText((await read('best').textContent())!);
  const moves = async () => number(await read('moves').textContent());
  const alone = await moves();
  await demo.getByRole('checkbox', { name: 'Move both at the same time' }).check();
  expect(await moves()).toBeGreaterThan(alone);
});

test('pgs-stack: order, overshoot, a heavy box and a loose one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'pgs', 'pgs-stack');
  const sweeps = async () => number(await read('sweeps').textContent());
  const slider = (name: RegExp) => demo.getByRole('slider', { name });
  const order = demo.getByLabel('Order');
  expect(await sweeps()).toBe(114);
  await set(order, 'down');
  expect(await sweeps()).toBe(114);
  await set(order, 'together');
  expect(await sweeps()).toBeGreaterThan(200);
  await expect(slider(/^Overshoot/)).toBeDisabled();
  await set(order, 'up');
  await set(slider(/^Overshoot/), '1.7');
  expect(await sweeps()).toBe(13);
  await set(slider(/^Overshoot/), '1');
  await set(slider(/^Weight/), '20');
  expect(await sweeps()).toBeGreaterThan(500);
  await set(slider(/^Weight/), '1');
  await set(slider(/^Pull/), '3');
  await expect(demo).toContainText('so it comes off');
});

test('pgs-stack: the last answer is a good start', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'pgs', 'pgs-stack');
  const sweeps = async () => number(await read('sweeps').textContent());
  await set(demo.getByRole('slider', { name: /^Weight/ }), '1.2');
  const cold = await sweeps();
  // The same boxes again, but from the forces of the boxes before.
  await demo.getByRole('checkbox', { name: 'Start from the last answer' }).check();
  expect(await sweeps()).toBeLessThan(cold / 2);
  await set(demo.getByRole('slider', { name: /^Weight/ }), '1.3');
  expect(await sweeps()).toBeLessThan(cold / 2);
});
