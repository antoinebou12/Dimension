import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo } from '../pages';

demos({ restitution: 'restitution' });

test('restitution: runs balls across floor map and switches presets', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'restitution');
  await drawn(page);
  await expect(read('balls')).toHaveText('4');
  expect(number(await read('maxE').textContent())).toBeGreaterThan(50);
  await demo.getByRole('button', { name: 'Checker' }).click();
  await drawn(page);
  await expect(read('balls')).toHaveText('4');
});
