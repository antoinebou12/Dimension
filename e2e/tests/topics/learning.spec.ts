import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({
  'q-learning': 'q-learning',
  'q-learning-update': 'q-learning',
  'q-learning-cliff': 'q-learning',
  'policy-gradient': 'policy-gradient',
  'policy-gradient-log': 'policy-gradient',
  'policy-gradient-episode': 'policy-gradient',
  'policy-gradient-step': 'policy-gradient',
});

test('q-learning: it learns the exact value of the start, and a wall changes it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'q-learning');
  const value = async (name: string) => number(await read(name).textContent());
  await set(demo.getByRole('slider', { name: /^Speed/ }), '0');
  await set(demo.getByRole('combobox', { name: 'Map' }), 'open');
  // Nine steps in a straight line, and every step but the last one costs a tenth.
  expect(await value('exact')).toBeCloseTo(0.9 ** 8, 3);
  await set(demo.getByRole('slider', { name: /^Random steps/ }), '30');
  for (let i = 0; i < 3; i++) await demo.getByRole('button', { name: '100 episodes' }).click();
  await drawn(page);
  expect(await value('worth')).toBeCloseTo(0.9 ** 8, 2);
  await expect(read('way')).toHaveText('9 steps');
  // The space bar paints a wall to the right of the start, so the way gets two steps longer.
  const canvas = demo.locator('canvas').first();
  await canvas.press('ArrowRight');
  await canvas.press('Space');
  await drawn(page);
  expect(await value('exact')).toBeCloseTo(0.9 ** 10, 3);
});

test('q-learning-update: the numbers of an update fit together', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'q-learning', 'q-learning-update');
  await demo.getByRole('button', { name: 'Next surprise' }).click();
  await drawn(page);
  // The first surprise is a goal or a pit: half of the way from 0 to the reward.
  await expect(read('New number')).toHaveText(/= −?0\.500$/);
  await expect(demo).toContainText('The number moves toward the target');
});

test('q-learning-cliff: Sarsa earns more, and Q-learning knows the shorter way', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'q-learning', 'q-learning-cliff');
  const value = async (name: string) => number(await read(name).textContent());
  await expect(read('ways')).toHaveText(/^13 and 1\d$/, { timeout: 30_000 });
  expect(await value('sarsa')).toBeGreaterThan((await value('q')) + 10);
  await set(demo.getByRole('slider', { name: /^Random steps/ }), '0');
  await expect(demo).toContainText('nobody falls by accident', { timeout: 30_000 });
  await expect(read('ways')).toHaveText('13 and 13');
});

test('policy-gradient: PPO learns to hold the pole', async ({ page }) => {
  test.setTimeout(120_000);
  const { demo, read } = await openDemo(page, 'policy-gradient');
  await demo.getByRole('slider', { name: /^Practice/ }).fill('6');
  await expect(read('learned')).toHaveText(/^\d[\d,]* s$/, { timeout: 100_000 });
  await expect(demo).toContainText('Learned after');
});

test('policy-gradient: the reader can drive', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'policy-gradient');
  await demo.getByRole('checkbox', { name: 'You drive the large cart' }).check();
  await expect(demo).toContainText('Hold the arrow keys');
  await demo.locator('canvas').nth(1).press('ArrowRight');
  await expect.poll(async () => number(await read('record').textContent())).toBeGreaterThan(0.1);
});

test('policy-gradient-log: a baseline makes the darts agree', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'policy-gradient', 'policy-gradient-log');
  const value = async (name: string) => number(await read(name).textContent());
  const [slope, wrong] = [await value('exact'), await value('wrong')];
  await demo.getByRole('checkbox', { name: 'Take the mean reward off first' }).check();
  await drawn(page);
  expect(await value('exact')).toBe(slope);
  expect(await value('wrong')).toBeLessThan(0.5 * wrong);
});

test('policy-gradient-episode: advantages blame the last action, and returns praise it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'policy-gradient', 'policy-gradient-episode');
  await expect(demo).toContainText('The pole fell after', { timeout: 30_000 });
  const last = demo.getByRole('slider', { name: /^Step/ });
  await last.fill((await last.getAttribute('max'))!);
  await drawn(page);
  expect(number(await read('weight').textContent())).toBeLessThan(0);
  await demo.getByRole('button', { name: 'All that was earned after it' }).click();
  await drawn(page);
  await expect(demo).toContainText('Every reward is positive');
  // Only the reward of the last step itself is left.
  await expect(read('weight')).toHaveText('1.0');
});

test('policy-gradient-step: a long step promises much and breaks the network', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'policy-gradient', 'policy-gradient-step');
  await expect(demo).toContainText('The longest step breaks the network', { timeout: 60_000 });
  const length = demo.getByRole('slider', { name: /^Length/ });
  await set(length, '1');
  const value = async (name: string) => number(await read(name).textContent());
  expect(await value('plain')).toBeGreaterThan(await value('clipped'));
  const far = await value('real');
  await set(length, '0');
  expect(await value('plain')).toBe(0);
  expect(await value('real')).toBeGreaterThan(far);
});
