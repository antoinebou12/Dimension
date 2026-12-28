import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  statistics: 'statistics',
  'statistics-intervals': 'statistics',
  'statistics-regression': 'statistics',
  markov: 'markov',
  'markov-text': 'markov',
  'markov-metropolis': 'markov',
  pagerank: 'pagerank',
  'pagerank-large': 'pagerank',
});

test('statistics: averages of more throws spread less, as the theory says', async ({ page }) => {
  test.slow(); // the averages arrive one after the other
  const { demo, read } = await openDemo(page, 'statistics');
  const averages = async () => number((await read('averages').textContent())!.replace(',', ''));
  for (const throws of ['4', '25']) {
    await set(demo.getByLabel('Throws in each average'), throws);
    await expect.poll(averages, { timeout: 30_000 }).toBeGreaterThan(1000);
    const [spread, theory] = [number(await read('spread').textContent()), number(await read('theory').textContent())];
    expect(Math.abs(spread / theory - 1)).toBeLessThan(0.15);
  }
  expect(Math.abs(number(await read('mean').textContent()) - number(await read('truth').textContent()))).toBeLessThan(0.1);
});

test('statistics-intervals: about 95 of 100 contain the truth, and fewer with the wrong curve', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'statistics', 'statistics-intervals');
  const share = async () => {
    await demo.getByRole('button', { name: 'Repeat 100 times' }).click();
    await expect(read('total')).toHaveText(/ of 10,100$/, { timeout: 15_000 });
    return number(await read('share').textContent());
  };
  expect(Math.abs((await share()) - 95)).toBeLessThan(1);
  await set(demo.getByLabel('Computed with'), 'normal');
  expect(await share()).toBeLessThan(90);
});

test('statistics-regression: a clear trend has a high r², and no trend a slope of about 0', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'statistics', 'statistics-regression');
  expect(number(await read('squared').textContent())).toBeGreaterThan(0.7);
  await demo.getByRole('button', { name: 'No trend' }).click();
  await drawn(page);
  expect(number(await read('squared').textContent())).toBeLessThan(0.1);
  expect(await read('interval').textContent()).toMatch(/^−.* to [^−]/);
});

test('markov: the shares settle at the computed numbers, from each first day', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'markov');
  await set(demo.getByLabel('Days per second'), '5');
  for (const day of ['0', '2']) {
    await set(demo.getByLabel('First day'), day);
    expect(number(await read('final-0').textContent())).toBe(46.2);
    await expect.poll(async () => Math.abs(number(await read('counted-0').textContent()) - 46.2), { timeout: 30_000 }).toBeLessThan(1);
    expect(number(await read('today-0').textContent())).toBe(46.2);
  }
});

test('markov: a chain in two parts remembers its start, and a circle never settles', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'markov');
  await demo.getByRole('button', { name: 'Two parts' }).click();
  await drawn(page);
  expect(number(await read('final-2').textContent())).toBe(0);
  await set(demo.getByLabel('First day'), '2');
  expect(number(await read('final-2').textContent())).toBe(100);
  await demo.getByRole('button', { name: 'In a circle' }).click();
  await drawn(page);
  await expect(read('final-0')).toHaveText('never settles');
  // One slider changes, and the others in its row make room.
  await demo.getByRole('button', { name: 'Weather' }).click();
  await set(demo.getByLabel('Chance from Sunny to Rainy'), '55');
  await expect(demo.getByLabel('Chance from Sunny to Sunny')).toHaveValue('35');
  await expect(demo.getByLabel('Chance from Sunny to Cloudy')).toHaveValue('10');
});

test('markov-text: learns from the text of the reader', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'markov', 'markov-text');
  await demo.getByLabel('The text to learn from').fill('abcabcabc');
  await drawn(page);
  expect(number(await read('states').textContent())).toBe(3);
  expect(number(await read('choices').textContent())).toBe(1);
  await expect.poll(async () => (await demo.locator('.written').textContent())!.length).toBeGreaterThan(8);
  expect('abcabcabcabcabcabcabc'.repeat(10)).toContain((await demo.locator('.written').textContent())!);
  // Nothing to learn is not an error.
  await demo.getByLabel('The text to learn from').fill('');
  await drawn(page);
  await expect(read('states')).toHaveText('–');
});

test('markov-metropolis: the histogram comes close to the curve', async ({ page }) => {
  test.slow();
  const { read } = await openDemo(page, 'markov', 'markov-metropolis');
  await expect.poll(async () => number((await read('steps').textContent())!.replace(',', '')), { timeout: 40_000 }).toBeGreaterThan(20_000);
  expect(number(await read('error').textContent())).toBeLessThan(5);
});

test('pagerank: the ranks add up to 1, and a link from Home helps', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'pagerank');
  const rank = async () => number(await demo.getByRole('button', { name: /^Fan page/ }).first().textContent().then((t) => t!.replace(/^\D+/, '')));
  await demo.getByRole('slider', { name: 'Round' }).fill('20');
  await drawn(page);
  await expect(read('sum')).toHaveText('1.000000');
  const before = await rank();
  await set(demo.getByLabel('Link from'), '0');
  await set(demo.getByLabel('to', { exact: true }), '6');
  await demo.getByRole('button', { name: 'Add this link' }).click();
  await drawn(page);
  expect(await rank()).toBeGreaterThan(1.8 * before);
  await expect(read('sum')).toHaveText('1.000000');
  await expect(demo.getByRole('button', { name: 'Remove this link' })).toBeVisible();
});

test('pagerank: the surfer visits each page as often as its rank says', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'pagerank');
  await expect.poll(async () => number((await read('visits').textContent())!.replace(',', '')), { timeout: 40_000 }).toBeGreaterThan(5000);
  await demo.getByRole('slider', { name: 'Round' }).fill('30');
  await drawn(page);
  const shares = (await demo.locator('text=/^\\d+\\.\\d%$/').allTextContents()).map(number);
  expect(shares).toHaveLength(14);
  for (let i = 0; i < 7; i++) expect(Math.abs(shares[i] - shares[i + 7])).toBeLessThan(3);
});

test('pagerank-large: ranks 100,000 pages', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'pagerank', 'pagerank-large');
  await expect(read('top')).toHaveText(/\d+%/, { timeout: 30_000 });
  await expect(read('matrix')).toHaveText('80 GB');
  const rounds = number(await read('rounds').textContent());
  expect(rounds).toBeGreaterThan(20);
  const picture = await snapshot(demo);
  await set(demo.getByLabel('Follows a link'), '0.5');
  await expect(read('top')).toHaveText(/\d+%/, { timeout: 30_000 });
  expect(number(await read('rounds').textContent())).toBeLessThan(rounds);
  expect(await snapshot(demo)).not.toBe(picture);
});
