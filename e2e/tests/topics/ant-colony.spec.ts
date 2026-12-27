import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'ant-bridge': 'ant-colony', 'ant-colony': 'ant-colony', 'ant-rules': 'ant-colony' });

test('ant-bridge: the colony finds the short way', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ant-colony', 'ant-bridge');
  await set(demo.getByRole('slider', { name: 'Ants' }), '150');
  await set(demo.getByRole('slider', { name: 'Speed' }), '6');
  await expect.poll(async () => number(await read('chance').textContent()), { timeout: 20_000 }).toBeGreaterThan(90);
  expect(number(await read('lower').textContent())).toBeGreaterThan(number(await read('upper').textContent()));
  await expect(demo).toContainText(/In the end, (9\d|100) colonies use the short way/, { timeout: 15_000 });
});

test('ant-bridge: a short way that opens late is ignored', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ant-colony', 'ant-bridge');
  await demo.getByRole('button', { name: 'The short way opens late' }).click();
  await set(demo.getByRole('slider', { name: 'Speed' }), '6');
  await expect(demo).toContainText('still closed');
  await expect(demo).toContainText('stays with its old habit', { timeout: 15_000 });
  expect(number(await read('chance').textContent())).toBeLessThan(10);
});

test('ant-colony: with few cities, it finds the best tour', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ant-colony', 'ant-colony');
  await expect(read('exact')).toHaveText('unknown');
  await set(demo.getByRole('slider', { name: 'Cities' }), '9');
  await set(demo.getByRole('slider', { name: 'Rounds per second' }), '30');
  await expect(demo).toContainText('is the best of all tours', { timeout: 15_000 });
  expect(number(await read('best').textContent())).toBeCloseTo(number(await read('exact').textContent()), 2);
  expect(number(await read('now').textContent())).toBeGreaterThanOrEqual(number(await read('best').textContent()));
});

test('ant-colony: a click adds a city, and one round is one round', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ant-colony', 'ant-colony');
  await demo.getByRole('button', { name: 'Circle' }).click();
  await set(demo.getByRole('slider', { name: 'Rounds per second' }), '0');
  const count = demo.getByRole('slider', { name: 'Cities' });
  await set(count, '6');
  await expect(read('rounds')).toHaveText('0');
  const canvas = demo.locator('canvas').first();
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await expect(count).toHaveValue('7');
  await demo.getByRole('button', { name: 'One round' }).click();
  await expect(read('rounds')).toHaveText('1');
});

test('ant-rules: scent and distances together win', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ant-colony', 'ant-rules');
  await expect(demo).toContainText('both kinds of knowledge win', { timeout: 20_000 });
  const [scent, near, both] = await Promise.all(['scent', 'nearness', 'both'].map(async (id) => number(await read(id).textContent())));
  expect(both).toBeLessThan(near);
  expect(near).toBeLessThan(scent);
});
