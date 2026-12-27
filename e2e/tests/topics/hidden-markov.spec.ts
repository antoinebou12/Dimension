import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'hidden-markov': 'hidden-markov', 'hidden-markov-learn': 'hidden-markov' });

test('hidden-markov: hindsight is right more often', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'hidden-markov');
  const share = async (name: string) => number(await read(name).textContent());
  let [now, later] = [0, 0];
  for (let i = 0; i < 25; i++) {
    now += await share('now');
    later += await share('later');
    await demo.getByRole('button', { name: 'New throws' }).click();
  }
  expect(later).toBeGreaterThan(now);
  // With a die that always shows a six, any other number proves the fair one.
  await set(demo.getByRole('slider', { name: /^Sixes/ }), '100');
  expect(await share('later')).toBeGreaterThan(90);
  await set(demo.getByRole('slider', { name: /^Sixes/ }), '17');
  await expect(demo).toContainText('Both dice are the same now');
});

test('hidden-markov: pointing at a throw reads it', async ({ page }) => {
  const { demo } = await openDemo(page, 'hidden-markov');
  await demo.locator('canvas').first().hover();
  await expect(demo.locator('.caption')).toContainText(/^Throw \d+ shows a [1-6]/);
});

test('hidden-markov-learn: the dice come out of the numbers', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'hidden-markov', 'hidden-markov-learn');
  const round = demo.getByRole('slider', { name: /^Round/ });
  const value = async (name: string) => number(await read(name).textContent());
  await set(demo.getByRole('slider', { name: /^Throws/ }), '3');
  await set(round, '0');
  expect(await value('cheat')).toBeGreaterThan(20);
  await set(round, '200');
  expect(Math.abs((await value('cheat')) - 5)).toBeLessThan(2);
  expect(Math.abs((await value('stop')) - 10)).toBeLessThan(3);
  await expect(demo).toContainText('Nobody told it');
});
