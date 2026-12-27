import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ memory: 'memory', 'memory-test': 'memory' });

test('memory: the computer finds the pattern of a person', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'memory');
  await demo.getByRole('button', { name: 'You', exact: true }).click();
  await expect(read('count')).toHaveText('0');
  // Left, left, right, again and again, which nobody would call random.
  for (let i = 0; i < 40; i++) await demo.getByRole('button', { name: i % 3 === 2 ? 'Right ▶' : '◀ Left' }).click();
  await expect(read('count')).toHaveText('40');
  expect(number(await read('right').textContent())).toBeGreaterThan(70);
  // Right never came twice.
  await expect(read('right-1')).toHaveText('0');
  await expect(demo).toContainText('more than luck can explain');
  await page.keyboard.press('ArrowLeft');
  await expect(read('count')).toHaveText('41');
});

test('memory: a nervous person is easy to guess, and a coin is not', async ({ page }) => {
  test.setTimeout(90_000);
  const { demo, read } = await openDemo(page, 'memory');
  const count = async () => number(await read('count').textContent());
  await expect.poll(count, { timeout: 40_000 }).toBeGreaterThan(400);
  expect(number(await read('right').textContent())).toBeGreaterThan(60);
  await demo.getByRole('button', { name: 'A fair coin' }).click();
  await expect.poll(count, { timeout: 40_000 }).toBeGreaterThan(400);
  const right = number(await read('right').textContent());
  expect(right).toBeGreaterThan(38);
  expect(right).toBeLessThan(62);
});

test('memory-test: 5% false alarms, and more data finds a weak memory', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'memory', 'memory-test');
  const found = async () => number(await read('found').textContent());
  const stay = demo.getByRole('slider', { name: /^True chance/ });
  const length = demo.getByRole('slider', { name: /^Length/ });
  await set(stay, '50');
  for (const step of ['2', '4', '6']) {
    await set(length, step);
    expect(await found()).toBeGreaterThan(20);
    expect(await found()).toBeLessThan(85);
  }
  await expect(demo).toContainText('each alarm is a false one');
  await set(stay, '55');
  expect(await found()).toBeGreaterThan(950);
  await set(length, '2');
  expect(await found()).toBeLessThan(300);
});
