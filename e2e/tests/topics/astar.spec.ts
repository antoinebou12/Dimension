import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ astar: 'astar', 'astar-rules': 'astar', 'astar-guess': 'astar' });

test('astar: a guess saves work, and only the right rules find the shortest way', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'astar');
  const search = async (name: string) => {
    await demo.getByRole('button', { name, exact: true }).click();
    await drawn(page);
    return [number(await read('looked').textContent()), number(await read('cost').textContent())];
  };
  for (const map of ['trap', 'mud', 'rocks', 'walls', 'open']) {
    await set(demo.getByRole('combobox', { name: 'Map' }), map);
    const [all, best] = await search('Dijkstra');
    const [star, same] = await search('A*');
    const [, greedy] = await search('Only the guess');
    const [, double] = await search('Guess counts double');
    expect(star).toBeLessThan(all);
    expect(same).toBe(best);
    expect(greedy).toBeGreaterThanOrEqual(best);
    expect(double).toBeLessThanOrEqual(2 * best);
  }
});

test('astar: a painted wall makes the way longer', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'astar');
  await set(demo.getByRole('combobox', { name: 'Map' }), 'open');
  const before = number(await read('cost').textContent());
  const canvas = demo.locator('canvas');
  const box = (await canvas.boundingBox())!;
  // From the top of the map almost to the bottom, right through the middle.
  await page.mouse.move(box.x + box.width / 2, box.y + 8);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + 0.8 * box.height, { steps: 60 });
  await page.mouse.up();
  await drawn(page);
  expect(number(await read('cost').textContent())).toBeGreaterThan(before);
});
