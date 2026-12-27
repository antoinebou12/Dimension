import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'vbd-moves': 'vbd', vbd: 'vbd' });

test('vbd-moves: no move makes the energy larger', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'vbd', 'vbd-moves');
  const move = demo.getByRole('slider', { name: /^Move/ });
  const last = Number(await move.getAttribute('max'));
  let energy = Infinity;
  for (let i = 0; i <= last; i += 7) {
    await set(move, String(i));
    const now = number(await read('energy').textContent());
    expect(now).toBeLessThanOrEqual(energy);
    energy = now;
  }
  await set(move, '0');
  expect(number(await read('energy').textContent())).toBeGreaterThan(3 * energy);
});

test('vbd: more rounds make the net stiffer', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'vbd', 'vbd');
  // The longest spring of the first two seconds.
  const hang = async (rounds: string) => {
    await set(demo.getByLabel('Rounds in each picture'), rounds);
    await demo.getByRole('button', { name: 'Start again' }).click();
    let most = 0;
    for (const end = Date.now() + 2000; Date.now() < end; ) most = Math.max(most, number(await read('stretch').textContent()));
    return most;
  };
  const [soft, stiff] = [await hang('1'), await hang('40')];
  expect(stiff).toBeGreaterThan(0);
  expect(soft).toBeGreaterThan(1.5 * stiff);
});
