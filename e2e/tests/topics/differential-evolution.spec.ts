import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  'differential-evolution': 'differential-evolution',
  'differential-evolution-cloud': 'differential-evolution',
  'differential-evolution-mixing': 'differential-evolution',
});

test('differential-evolution: a trial has five steps', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'differential-evolution');
  const step = demo.getByRole('slider', { name: 'Step', exact: false }).first();
  await set(step, '0');
  await expect(read('member')).toHaveText('1 of 14');
  await expect(read('trial')).toHaveText('–');
  await set(step, '2');
  await expect(demo).toContainText('is added to the third member');
  await set(step, '4');
  const [old, trial] = [number(await read('old').textContent()), number(await read('trial').textContent())];
  await expect(demo).toContainText(trial <= old ? 'The new place is lower' : 'The new place is higher');
  await demo.getByRole('button', { name: 'Next member' }).click();
  await expect(read('member')).toHaveText('2 of 14');
});

test('differential-evolution-cloud: the group closes in on the lowest point', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'differential-evolution', 'differential-evolution-cloud');
  await set(demo.getByRole('slider', { name: 'Rounds per second' }), '30');
  await expect.poll(async () => number(await read('width').textContent()), { timeout: 15_000 }).toBeLessThan(0.1);
  expect(Number(await read('best').textContent().then((text) => text!.replace('−', '-')))).toBeLessThan(0.01);
});

test('differential-evolution-cloud: one number at a time is slow in the canyon', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'differential-evolution', 'differential-evolution-cloud');
  await set(demo.getByRole('slider', { name: 'Chance to take a new number' }), '0');
  await demo.getByRole('button', { name: 'Start again' }).click();
  await set(demo.getByRole('slider', { name: 'Rounds per second' }), '30');
  await expect.poll(async () => number(await read('rounds').textContent()), { timeout: 15_000 }).toBeGreaterThan(40);
  expect(number(await read('width').textContent())).toBeGreaterThan(0.5);
});

test('differential-evolution-mixing: the terrains want the opposite', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'differential-evolution', 'differential-evolution-mixing');
  await expect(demo).toContainText('No setting is good for both', { timeout: 30_000 });
  expect(number(await read('canyon').textContent())).toBeGreaterThanOrEqual(70);
  expect(number(await read('eggs').textContent())).toBeLessThanOrEqual(20);
});
