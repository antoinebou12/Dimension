import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ arbitrage: 'arbitrage', 'arbitrage-trade': 'arbitrage', 'arbitrage-odds': 'arbitrage' });

test('arbitrage: a fee takes the loop away', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'arbitrage', 'arbitrage');
  await expect(read('loop')).toHaveText('Acorn → Button → Cork → Acorn');
  // The table and the readout tell the same story.
  let product = 100;
  for (const cell of ['rate-0-1', 'rate-1-2', 'rate-2-0']) product *= number(await read(cell).textContent());
  expect(number(await read('gain').textContent())).toBeCloseTo(product, 0);
  await set(demo.getByLabel('Fee for each trade'), '3');
  await expect(read('loop')).toHaveText('none');
  await expect(demo).toContainText('no loop pays');
});

test('arbitrage: prices that agree have no loop, and one wrong price makes one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'arbitrage', 'arbitrage');
  await set(demo.getByLabel('Fee for each trade'), '0');
  await demo.getByRole('button', { name: 'Prices that agree' }).click();
  await expect(read('loop')).toHaveText('none');
  await set(demo.getByLabel('Price of 1 Cork in Drops'), '10');
  await expect(read('loop')).toContainText('Cork → Drop');
});

test('arbitrage-trade: trades end the loop', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'arbitrage', 'arbitrage-trade');
  const best = number(await read('profit').textContent());
  await demo.getByRole('button', { name: 'Trade the best amount' }).click();
  expect(number(await read('traded').first().textContent())).toBeCloseTo(best, 1);
  await expect
    .poll(async () => {
      const button = demo.getByRole('button', { name: 'Trade the best amount' });
      if (await button.isEnabled()) await button.click();
      return demo.textContent();
    })
    .toContain('No loop pays any more');
  await expect(read('best')).toHaveText('–');
  await demo.getByRole('button', { name: 'New prices' }).click();
  await expect(read('traded')).toHaveCount(0);
});

test('arbitrage-odds: all results pay the same', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'arbitrage', 'arbitrage-odds');
  for (const row of [0, 1, 2]) await expect(read(`pays-${row}`)).toHaveText('104.55');
  await set(demo.getByLabel('Shop 1 pays for Red wins'), '2');
  expect(number(await read('profit').textContent())).toBeLessThan(0);
  await expect(demo).toContainText('no sure gain');
});
