import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'suction-cup-3d': 'suction-cup', 'suction-cup': 'suction-cup' });

for (const name of ['suction-cup-3d', 'suction-cup']) {
  test(`${name}: a pull above the limit takes the cup off, and pressing puts it on again`, async ({ page }) => {
    const { demo, read } = await openDemo(page, 'suction-cup', name);
    const pull = demo.getByRole('slider', { name: 'Pull', exact: true });
    const press = async () => {
      await set(pull, '0');
      await demo.getByRole('button', { name: 'Press it on again' }).click();
      return number(await read('limit').textContent());
    };
    const limit = await press();
    expect(limit).toBeGreaterThan(20);
    await set(pull, '700');
    await expect(read('limit')).toHaveText('–');
    expect(number(await read('suction').textContent())).toBe(0);
    expect(await press()).toBeGreaterThan(0.8 * limit);
  });
}
