import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'constraints-one': 'constraints', 'constraints-rounds': 'constraints', constraints: 'constraints' });

test('constraints-one: a push removes the wrong speed, and the floor does not pull', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'constraints', 'constraints-one');
  const slider = (name: RegExp) => demo.getByRole('slider', { name });
  // The numbers change with the next picture, so the tests wait for them.
  const push = async () => number(await read('push').textContent());
  // The bead: λ = −effective mass · speed of C.
  await set(slider(/^Mass/), '2');
  await expect(read('mass')).toHaveText('2 kg');
  const rate = number(await read('rate').textContent());
  expect(await push()).toBeCloseTo(-2 * rate, 1);
  await expect(read('after')).toHaveText('0 m/s');
  // Two balls of 1 kg feel like one of 0.5 kg.
  await demo.getByRole('button', { name: 'Two balls and a rod' }).click();
  await expect(read('mass')).toHaveText('0.5 kg');
  // The floor pushes a box that comes down, but does not hold one that goes up.
  await demo.getByRole('button', { name: 'Box on the floor' }).click();
  await expect.poll(push).toBeGreaterThan(0);
  await expect(read('after')).toHaveText('0 m/s');
  await set(slider(/^Speed upwards/), '3');
  await expect(read('push')).toHaveText('0 N s');
  await expect(read('after')).toHaveText('3 m/s');
});

test('constraints-rounds: a heavy weight needs many rounds, and the last pushes help', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'constraints', 'constraints-rounds');
  const weight = demo.getByRole('slider', { name: /^Mass of the weight/ });
  await set(weight, '0');
  // Seven rods and a weight of one rod, all of 1 kg.
  await expect(read('right')).toHaveText('78.5 N');
  const rounds = async () => number(await read('rounds').textContent());
  const light = await rounds();
  await set(weight, '4');
  await expect.poll(rounds).toBeGreaterThan(3 * light);
  const heavy = await rounds();
  await demo.getByRole('checkbox', { name: 'Start with the pushes of the last step' }).check();
  await expect.poll(rounds).toBeLessThan(heavy);
});

test('constraints: the warm start closes the gaps of a chain', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'constraints', 'constraints');
  const gap = async () => number(await read('error').textContent());
  await expect.poll(gap, { timeout: 30_000 }).toBeLessThan(0.5);
  await demo.getByRole('checkbox', { name: 'Start with the pushes of the last step' }).uncheck();
  await expect.poll(gap, { timeout: 30_000 }).toBeGreaterThan(5);
  await demo.getByRole('combobox', { name: 'Joints' }).selectOption('once');
  await expect.poll(gap, { timeout: 30_000 }).toBeLessThan(0.5);
});
