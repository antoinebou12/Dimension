import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'robot-sim': 'robot-sim', 'robot-sim-real': 'robot-sim', 'robot-sim-random': 'robot-sim' });

const row = (demo: Locator, name: string) => async () =>
  (await demo.getByRole('row', { name: new RegExp(`^${name}`) }).locator('td').allTextContents()).map(number);

test('robot-sim: the numbers of a step follow from each other', async ({ page }) => {
  const { demo } = await openDemo(page, 'robot-sim');
  const next = demo.getByRole('button', { name: 'Next part' });
  for (const text of ['Step', 'spring', 'motor', 'forward dynamics', 'New speed =', 'New angle =']) {
    await next.click();
    await expect(demo.locator('.caption')).toContainText(text);
  }
  const [speed, acceleration, newSpeed] = [await row(demo, 'Sensors: speed')(), await row(demo, 'Acceleration')(), await row(demo, 'New speed')()];
  // Steps of 2 ms, and the table shows one digit after the point.
  for (const i of [0, 1, 2]) expect(Math.abs(speed[i] + 0.002 * acceleration[i] - newSpeed[i])).toBeLessThan(0.11);
  await next.click();
  await expect(demo.locator('.caption')).toContainText('The sensors read');
  expect(await row(demo, 'Sensors: speed')()).toEqual(newSpeed);
});

test('robot-sim: without help against the weight, the arm hangs too low', async ({ page }) => {
  const { demo } = await openDemo(page, 'robot-sim');
  const angle = row(demo, 'New angle');
  await set(demo.getByRole('slider', { name: /^Goal of the shoulder/ }), '80');
  await set(demo.getByRole('slider', { name: /^Goal of the elbow/ }), '0');
  // The last fraction of a degree is dry friction.
  await expect.poll(async () => Math.abs((await angle())[1] - 80), { timeout: 15_000 }).toBeLessThan(1);
  await demo.getByRole('checkbox', { name: 'Motors hold the weight of the arm' }).uncheck();
  await expect.poll(async () => (await angle())[1] - 80, { timeout: 15_000 }).toBeGreaterThan(5);
});

test('robot-sim-real: the fit finds the hidden numbers', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'robot-sim', 'robot-sim-real');
  await expect(read('load')).toHaveText('hidden');
  const before = number(await read('error').textContent());
  await demo.getByRole('button', { name: 'Fit the model to the recording' }).click();
  await expect(demo.locator('.caption')).toContainText('Done.', { timeout: 20_000 });
  const after = number(await read('error').textContent());
  expect(before).toBeGreaterThan(3);
  expect(after).toBeLessThan(0.2);
  await demo.getByRole('checkbox', { name: /^Show the numbers/ }).check();
  const last = (await demo.locator('.fit-table tbody tr').last().locator('td').allTextContents()).map(number);
  const real = await Promise.all(['load', 'friction', 'delay'].map(async (name) => number(await read(name).textContent())));
  expect(Math.abs(last[1] - real[0])).toBeLessThan(0.03);
  expect(Math.abs(last[2] - real[1])).toBeLessThan(0.15);
  expect(Math.abs(last[3] - real[2])).toBeLessThan(1);
});

test('robot-sim-random: practice on random arms is better on new arms', async ({ page }) => {
  const { demo } = await openDemo(page, 'robot-sim', 'robot-sim-random');
  const bars = async () => (await demo.locator('.bar-value').allTextContents()).map(number);
  await expect.poll(async () => (await bars()).filter(Number.isFinite).length, { timeout: 40_000 }).toBe(2);
  const [one, many] = await bars();
  expect(many).toBeLessThan(0.8 * one);
  await set(demo.getByRole('slider', { name: /^How different/ }), '0');
  await expect(demo.locator('.caption')).toContainText('the same stiffness', { timeout: 20_000 });
});
