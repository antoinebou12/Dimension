import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ 'slam-drive': 'slam', 'slam-match': 'slam', 'slam-loop': 'slam' });

/** Meters, from texts like `4 mm`, `5 cm` and `1.2 m`. */
const meters = (text: string | null) => number(text) * (text!.includes('mm') ? 0.001 : text!.includes('cm') ? 0.01 : 1);

test('slam-drive: after a lap, only the robot that closes loops knows where it is', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'slam', 'slam-drive');
  await demo.getByRole('button', { name: 'Pause' }).click();
  const lap = async (method: string) => {
    await demo.getByText(method, { exact: true }).click();
    await demo.getByRole('button', { name: 'Drive one lap' }).click();
    await drawn(page);
    return meters(await read('off').textContent());
  };
  expect(await lap('Wheels only')).toBeGreaterThan(1);
  expect(await lap('+ Closing loops')).toBeLessThan(0.3);
  expect(meters(await read('wheels').textContent())).toBeGreaterThan(1);
  expect(number(await read('loops').textContent())).toBeGreaterThan(0);
});

test('slam-match: a corridor tells nothing about the way along it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'slam', 'slam-match');
  const rounds = demo.getByRole('slider', { name: /^Round/ });
  const unsure = async () => {
    await set(rounds, (await rounds.getAttribute('max'))!);
    return [meters(await read('across').textContent()), meters(await read('along').textContent())];
  };
  const [across, along] = await unsure();
  expect(along).toBeLessThan(6 * across);
  await demo.getByText('A long corridor').click();
  const [narrow, long] = await unsure();
  expect(long).toBeGreaterThan(10 * narrow);
});

test('slam-loop: closing the loop spreads the error over all links', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'slam', 'slam-loop');
  const rounds = demo.getByRole('slider', { name: /^Round/ });
  const error = async () => number(await read('error').textContent());
  await set(rounds, '0');
  const [before, tension] = [await error(), number(await read('tension').textContent())];
  await set(rounds, '6');
  expect(await error()).toBeLessThan(0.4 * before);
  expect(number(await read('tension').textContent())).toBeLessThan(0.1 * tension);
  await demo.getByText('Loose end').click();
  await drawn(page);
  expect(await error()).toBeCloseTo(before, 1);
});
