import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ 'qr-code': 'qr-code', 'qr-code-repair': 'qr-code', 'qr-code-masks': 'qr-code' });

test('qr-code: the reader repairs a few wrong bytes, and gives up at too many', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'qr-code');
  await demo.getByLabel('Your text').fill('Hello');
  await drawn(page);
  await demo.getByRole('button', { name: 'Clean it' }).click();
  await drawn(page);
  expect(number(await read('wrong').textContent())).toBe(0);
  await expect(read('read')).toContainText('Hello');
  const most = number((await read('wrong').textContent())!.replace(/.*at most /, ''));
  for (let i = 0; i < 40; i++) {
    await demo.getByRole('button', { name: 'Add a stain' }).click();
    await drawn(page);
    if (number(await read('wrong').textContent()) > most) break;
    await expect(read('read')).toContainText('Hello');
  }
  expect(number(await read('wrong').textContent())).toBeGreaterThan(most);
  await expect(read('read')).not.toContainText('Hello');
});

test('qr-code-repair: two checks repair one byte, but not two', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'qr-code', 'qr-code-repair');
  await expect(read('place')).toHaveText('3');
  await demo.getByRole('button', { name: 'Make it right again' }).click();
  await drawn(page);
  await expect(read('first')).toHaveText('0');
  await expect(read('second')).toHaveText('0');
  await demo.getByRole('button', { name: 'Two wrong bytes' }).click();
  await expect(demo.getByText('two checks are not enough')).toBeVisible();
});

test('qr-code-masks: the points add up', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'qr-code', 'qr-code-masks');
  for (const text of ['1111111111111111', '!']) {
    await set(demo.getByRole('combobox', { name: 'Text' }), text);
    const parts = [];
    for (const name of ['long', 'blocks', 'marks', 'balance']) parts.push(number(await read(name).textContent()));
    expect(parts.reduce((a, b) => a + b)).toBe(number(await read('sum').textContent()));
  }
});
