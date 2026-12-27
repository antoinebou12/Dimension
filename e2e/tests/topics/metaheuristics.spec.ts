import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ metaheuristics: 'metaheuristics', 'metaheuristics-table': 'metaheuristics' });

test('metaheuristics: in a bowl, everybody but the guesser is quick', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'metaheuristics');
  await demo.getByRole('button', { name: 'Bowl' }).click();
  await set(demo.getByRole('slider', { name: 'Looks per second' }), '1000');
  await expect(demo).toContainText('Time is up', { timeout: 20_000 });
  await expect(read('looks')).toHaveText('2000');
  for (const id of ['climb', 'swarm', 'evolution']) await expect(read(id)).toContainText('✓');
});

test('metaheuristics: the search can wait', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'metaheuristics');
  await set(demo.getByRole('slider', { name: 'Looks per second' }), '0');
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect(read('looks')).toHaveText('30');
  await expect(demo).toContainText('a bowl full of dips');
});

test('metaheuristics-table: no method wins everywhere', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'metaheuristics', 'metaheuristics-table');
  await expect(demo).toContainText('No column is the best in all rows', { timeout: 30_000 });
  const share = async (id: string) => number(await read(id).textContent());
  expect(await share('evolution')).toBeGreaterThan(await share('guess'));
  await set(demo.getByRole('slider', { name: 'Numbers to find' }), '6');
  await expect(demo).toContainText('guessing finds nothing any more', { timeout: 30_000 });
});
