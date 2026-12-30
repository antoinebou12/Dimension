import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({
  'q-learning-robot': 'q-learning',
  'q-learning-table': 'q-learning',
  'q-learning-update': 'q-learning',
  'q-learning-news': 'q-learning',
  'q-learning-explore': 'q-learning',
  'q-learning-rate': 'q-learning',
  'q-learning-discount': 'q-learning',
  'q-learning': 'q-learning',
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
  // On slippery ground, the best way keeps away from the pits.
  await set(demo.getByRole('combobox', { name: 'Map' }), 'short');
  await demo.getByRole('button', { name: 'What is true' }).click();
  await expect(read('way')).toHaveText('12 steps');
  await set(demo.getByRole('slider', { name: /^Slippery ground/ }), '10');
  await expect(read('way')).toHaveText('16 steps');
});

test('q-learning-robot: the reader finds the goal, and the pit', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'q-learning', 'q-learning-robot');
  const press = async (...names: string[]) => {
    for (const name of names) await demo.getByRole('button', { name }).click();
  };
  const last = demo.locator('.q-diary tbody tr').first();
  // To the right of the start, up is the wall.
  await press('Right', 'Up');
  await expect(last).toHaveText('Cell 7↑ up0Cell 7');
  await press('Left', 'Up', 'Up', 'Right', 'Right', 'Right');
  await expect(last).toHaveText('Cell 3→ right+1The end');
  await expect(read('goals')).toHaveText('1');
  await expect(read('steps')).toHaveText('8');
  // The next step begins at the start again. The arrow keys work, too.
  const canvas = demo.locator('canvas');
  for (const key of ['ArrowUp', 'ArrowUp', 'ArrowRight', 'ArrowRight', 'ArrowDown', 'ArrowRight']) await canvas.press(key);
  await expect(last).toHaveText('Cell 5→ right−1The end');
  await expect(demo).toContainText('That was a pit');
  await expect(read('goals')).toHaveText('1');
});

test('q-learning-table: the largest numbers lead to the goal', async ({ page }) => {
  const { demo } = await openDemo(page, 'q-learning', 'q-learning-table');
  const rows = demo.locator('.q-table tbody tr');
  const numbers = async (row: number) => (await rows.nth(row).locator('td').allTextContents()).map(number);
  // Right next to the goal, one step before it, and so on: each step costs a tenth.
  for (const [row, value] of [[2, 1], [1, 0.9], [0, 0.81]] as const) expect((await numbers(row))[1]).toBeCloseTo(value, 2);
  expect((await numbers(3))[0]).toBeCloseTo(0.73, 2);
  // Cell 5 is left of the pit.
  expect((await numbers(4))[1]).toBeCloseTo(-1, 2);
  await demo.getByRole('button', { name: 'Follow the largest numbers' }).click();
  await expect(demo).toContainText('one look into the table was enough', { timeout: 15_000 });
  await demo.getByRole('button', { name: 'Before the first step' }).click();
  await drawn(page);
  for (let row = 0; row < 9; row++) expect(await numbers(row)).toEqual([0, 0, 0, 0]);
  await rows.nth(4).getByRole('button', { name: 'Cell 5' }).click();
  await expect(demo).toContainText('Cell 5: all four numbers are 0.00');
});

test('q-learning-update: the five parts add up', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'q-learning', 'q-learning-update');
  const end = async (name: string) => {
    await demo.getByRole('button', { name }).click();
    await demo.getByRole('slider', { name: /^Part/ }).fill('5');
    await drawn(page);
  };
  await end('The first goal');
  await expect(read('What it believes now')).toHaveText('+1 + 0.9 × 0.00 = 1.00');
  await expect(read('Learn')).toHaveText('0.00 + 0.5 × (1.00 − 0.00) = 0.50');
  // The neighbor of a cell learns from its number, without a reward.
  await end('One cell before it');
  await expect(read('Move')).toHaveText('Reward: 0');
  const best = number((await read('Look ahead').textContent())!.split(': ')[1]);
  expect(best).toBeGreaterThan(0);
  const text = (await read('Learn').textContent())!;
  expect(number(text.split(' = ')[1])).toBeCloseTo(0.5 * 0.9 * best, 2);
  await end('Into the pit');
  await expect(read('Learn')).toHaveText(/= −0\.50$/);
  await end('Nothing new');
  await expect(read('Learn')).toHaveText('0.00 + 0.5 × (0.00 − 0.00) = 0.00');
});

test('q-learning-news: each episode brings the reward one cell further back', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'q-learning', 'q-learning-news');
  const episode = demo.getByRole('slider', { name: /^Episode/ });
  for (const count of [1, 4, 7]) {
    await episode.fill(String(count));
    await expect(read('known')).toHaveText(`${count} of 7`, { timeout: 10_000 });
  }
  await episode.fill('16');
  await expect(demo).toContainText('the robot takes 7 steps instead of', { timeout: 10_000 });
  await expect(read('steps')).toHaveText('7');
});

test('q-learning-explore: too few random steps miss the prize, and too many waste it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'q-learning', 'q-learning-explore');
  await expect(read('prize')).toHaveText('the small prize');
  const random = demo.getByRole('slider', { name: /^Random steps/ });
  const at = async (share: string) => {
    await set(random, share);
    return [number(await read('knows').textContent()), number(await read('earned').textContent())];
  };
  await expect(demo).toHaveAttribute('data-done', 'true', { timeout: 60_000 });
  const [none, some, all] = [await at('0'), await at('30'), await at('100')];
  expect(none[0]).toBeLessThan(40);
  expect(some[0]).toBeGreaterThan(65);
  expect(all[0]).toBe(100);
  expect(some[1]).toBeGreaterThan(none[1]);
  expect(none[1]).toBeGreaterThan(all[1]);
  // Among the next robots without random steps, one keeps a detour, and one knows a short way.
  await set(random, '0');
  const learned = new Set<string | null>();
  for (let i = 0; i < 6; i++) {
    await demo.getByRole('button', { name: 'Another robot' }).click();
    await drawn(page);
    learned.add(await read('prize').textContent());
  }
  expect([...learned].sort()).toEqual(['a detour', 'the large prize', 'the small prize']);
});

test('q-learning-rate: a small rate is calm, and firm ground needs no patience', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'q-learning', 'q-learning-rate');
  const error = async (name: string) => {
    await demo.getByRole('button', { name, exact: true }).click();
    await drawn(page);
    return number(await read('off').textContent());
  };
  const [slow, good, wild] = [await error('1%'), await error('10%'), await error('100%')];
  expect(good).toBeLessThan(slow);
  expect(good).toBeLessThan(wild);
  await demo.getByRole('checkbox', { name: 'Slippery ground' }).uncheck();
  expect(await error('100%')).toBe(0);
});

test('q-learning-discount: the robot changes its mind where the curves cross', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'q-learning', 'q-learning-discount');
  const discount = demo.getByRole('slider', { name: /^Discount/ });
  await expect(read('far')).toHaveText((0.9 ** 6).toFixed(2));
  await expect(read('near')).toHaveText('0.27');
  for (const [value, prize] of [['79', 'the large prize'], ['78', 'the small prize'], ['50', 'the small prize'], ['99', 'the large prize']]) {
    await set(discount, value);
    await expect(read('way')).toHaveText(prize);
  }
});

test('q-learning-cliff: Sarsa earns more, and Q-learning knows the shorter way', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'q-learning', 'q-learning-cliff');
  const value = async (name: string) => number(await read(name).textContent());
  await expect(read('ways')).toHaveText(/^13 and 1\d$/, { timeout: 30_000 });
  expect(await value('sarsa')).toBeGreaterThan((await value('q')) + 10);
  await set(demo.getByRole('slider', { name: /^Random steps/ }), '0');
  await expect(demo).toContainText('nobody falls by accident', { timeout: 30_000 });
  await expect(read('ways')).toHaveText('13 and 13');
  await expect(read('falls')).toHaveText('0 and 0');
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
