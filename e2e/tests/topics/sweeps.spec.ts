import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ sweeps: 'sweeps', 'sweeps-world': 'sweeps' });

test('sweeps: every jump is safe, and a turn needs more of them', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sweeps');
  const step = demo.getByRole('slider', { name: /^Step/ });
  const count = async () => Number(await step.getAttribute('max'));
  await set(demo.getByLabel('Turns on the way'), '1');
  const turning = await count();
  let before = Infinity;
  for (let i = 0; i <= turning; i++) {
    await set(step, String(i));
    const gap = number(await read('gap').textContent());
    expect(gap).toBeGreaterThanOrEqual(0);
    before = gap;
  }
  expect(before).toBeLessThan(0.2);
  await demo.getByLabel('Grow the rock instead').check();
  await expect.poll(count).toBeLessThan(turning);
});

test('sweeps-world: the ray slips through where the plank gets stuck', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sweeps', 'sweeps-world');
  const canvas = demo.locator('canvas');
  const box = (await canvas.boundingBox())!;
  // The ball, seen between the poles.
  await canvas.hover({ position: { x: 0.592 * box.width, y: 0.47 * box.height } });
  await demo.getByRole('button', { name: 'Ray' }).click();
  await canvas.hover({ position: { x: 0.592 * box.width, y: 0.471 * box.height } });
  const way = async () => number(await read('way').textContent());
  await expect(read('hit')).not.toHaveText('nothing');
  const ray = await way();
  await demo.getByRole('button', { name: 'Sweep', exact: true }).click();
  await canvas.hover({ position: { x: 0.592 * box.width, y: 0.47 * box.height } });
  await expect.poll(way).toBeLessThan(ray);
  await expect(read('hit')).toHaveText('The pole');
});
