import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ 'ogc-3d': 'ogc', ogc: 'ogc', 'ogc-limits': 'ogc' });

for (const [name, shake] of [['ogc-3d', 'Shake the cloth'], ['ogc', 'Shake the box']]) {
  test(`${name}: nothing ever crosses, however hard you shake, until the limits are off`, async ({ page }) => {
    test.slow();
    const { demo, read } = await openDemo(page, 'ogc', name);
    await set(demo.getByRole('slider', { name: 'How hard' }), '30');
    for (let i = 0; i < 6; i++) {
      await demo.getByRole('button', { name: shake }).click();
      await page.waitForTimeout(150);
      await expect(read('crossings')).toHaveText('0');
    }
    expect(number(await read('gap').textContent())).toBeGreaterThan(0);
    await demo.getByRole('button', { name: 'Only the push' }).click();
    await expect(async () => {
      await demo.getByRole('button', { name: shake }).click();
      await drawn(page);
      expect(number(await read('crossings').textContent())).toBeGreaterThan(0);
    }).toPass();
  });
}

test('ogc-limits: one limit stops everybody, and circles only stop who is close', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ogc', 'ogc-limits');
  await expect(read('free')).toHaveText('16 of 20');
  await demo.getByRole('button', { name: 'One limit for all' }).click();
  await drawn(page);
  await expect(read('free')).toHaveText('0 of 20');
  await expect(read('mean')).toHaveText((await read('least').textContent())!);
  // Such a short way is safe for all.
  await set(demo.getByLabel('Wanted way'), '0.02');
  await expect(read('free')).toHaveText('20 of 20');
});
