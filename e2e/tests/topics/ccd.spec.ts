import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ ccd: 'ccd', 'ccd-edge': 'ccd', 'ccd-box': 'ccd' });

test('ccd: fast balls only escape from the room that looks after each step', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ccd');
  await set(demo.getByLabel('Speed'), '40');
  await expect.poll(async () => number(await read('lostAfter').textContent())).toBeGreaterThan(20);
  await expect(read('lostAlong')).toHaveText('0 of 40');
  expect(number(await read('hits').textContent())).toBeGreaterThan(40);
});

test('ccd-edge: being in line is not enough for a hit', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ccd', 'ccd-edge');
  await expect(read('hit')).toHaveText((await read('roots').textContent())!);
  await demo.getByRole('button', { name: 'In line, but beside it' }).click();
  await drawn(page);
  expect(number(await read('roots').textContent())).toBeGreaterThan(0);
  expect(number(await read('hit').textContent())).toBeNaN();
  await demo.getByRole('button', { name: 'In line twice' }).click();
  await drawn(page);
  expect((await read('roots').textContent())!.match(/0\.\d+/g)).toHaveLength(2);
});

test('ccd-box: the jumps end at the wall and never behind it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ccd', 'ccd-box');
  const jump = demo.getByRole('slider', { name: /^Jump/ });
  await set(demo.getByLabel('Turns in the step'), '2');
  const last = Number(await jump.getAttribute('max'));
  let before = Infinity;
  for (let i = 0; i <= last; i++) {
    await set(jump, String(i));
    const gap = number(await read('gap').textContent());
    expect(gap).toBeGreaterThanOrEqual(0);
    before = gap;
  }
  expect(before).toBeLessThan(1);
});
