import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ vehicle: 'vehicle' });

test('vehicle: gas makes it faster, and ice takes the grip away', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'vehicle');
  const speed = async () => number(await read('speed').textContent());
  /** The speed after three seconds of gas from a standing start. */
  const race = async (road: string) => {
    await demo.getByRole('button', { name: 'Start again' }).click();
    await set(demo.getByLabel('Road'), road);
    await demo.locator('canvas').first().focus();
    await page.keyboard.down('ArrowUp');
    await page.waitForTimeout(3000);
    const now = await speed();
    await page.keyboard.up('ArrowUp');
    return now;
  };
  const dry = await race('1');
  expect(dry).toBeGreaterThan(20);
  expect(await race('0.1')).toBeLessThan(0.7 * dry);
});

for (const kind of ['Tank', 'Motorcycle']) {
  test(`vehicle: the ${kind.toLowerCase()} drives alone and stays upright`, async ({ page }) => {
    const { demo, read } = await openDemo(page, 'vehicle');
    await demo.getByRole('button', { name: kind }).click();
    await page.waitForTimeout(5000);
    expect(number(await read('speed').textContent())).toBeGreaterThan(8);
  });
}
