import { test, expect } from '@playwright/test';
import { demos, drawn, openDemo } from '../pages';

demos({
  'fracture-2d': 'fracture',
  'fracture-shear': 'fracture',
});

test('fracture: switches between load modes and updates bonds', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'fracture', 'fracture-2d');
  await demo.getByRole('button', { name: 'Sideways shear' }).click();
  await drawn(page);
  await expect(read('broken')).toContainText('/');
  await expect(demo.locator('.caption')).toContainText('sideways');

  await demo.getByRole('button', { name: 'Notched plate' }).click();
  await drawn(page);
  await expect(demo.locator('.caption')).toContainText('notch');

  await demo.getByRole('button', { name: 'Shatter drop' }).click();
  await drawn(page);
  await expect(demo.locator('.caption')).toContainText('drops freely');
});
