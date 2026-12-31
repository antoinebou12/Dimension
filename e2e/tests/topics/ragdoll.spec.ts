import { test, expect } from '@playwright/test';
import { demos, number, openDemo } from '../pages';

demos({ ragdoll: 'ragdoll', 'ragdoll-map': 'ragdoll' });

test('ragdoll: it follows the animation until it is limp', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ragdoll');
  const off = async () => number(await read('off').textContent());
  await demo.getByRole('button', { name: 'Keyed' }).click();
  await expect.poll(off).toBeLessThan(3);
  await demo.getByRole('button', { name: 'Throw a ball' }).click();
  await expect.poll(async () => number(await read('hits').textContent())).toBeGreaterThan(0);
  expect(await off()).toBeLessThan(3);
  await demo.getByRole('button', { name: 'Limp' }).click();
  await expect.poll(off, { timeout: 15_000 }).toBeGreaterThan(50);
  await demo.getByRole('button', { name: 'Chased' }).click();
  await expect.poll(off, { timeout: 15_000 }).toBeLessThan(10);
});

test('ragdoll-map: the spine stays together in a fall', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ragdoll', 'ragdoll-map');
  await demo.getByRole('button', { name: 'Let it fall' }).click();
  await expect(demo.locator('.caption')).toContainText('The capsules fell');
  for (let i = 0; i < 6; i++) {
    await page.waitForTimeout(300);
    expect(number(await read('gap').textContent())).toBeLessThan(20);
  }
});
