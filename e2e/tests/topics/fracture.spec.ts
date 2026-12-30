import { test, expect } from '@playwright/test';
import { demos, openDemo } from '../pages';

demos({
  'fracture-3d': 'fracture',
  'fracture-2d': 'fracture',
  'fracture-shear': 'fracture',
});

test('fracture: a ball shatters a glass vase, and the same vase of aluminium holds', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'fracture', 'fracture-3d');
  await demo.getByRole('button', { name: 'Throw the ball' }).click();
  await expect(demo.locator('.caption')).toContainText('The first hit used', { timeout: 60_000 });
  expect(Number(await read('parts').textContent())).toBeGreaterThan(5);

  await demo.getByLabel('Material').selectOption('metal');
  await expect(read('parts')).toHaveText('1');
  await demo.getByRole('button', { name: 'Throw the ball' }).click();
  await expect(demo.locator('.caption')).toContainText('It holds', { timeout: 60_000 });
  await expect(read('parts')).toHaveText('1');
});

test('fracture: a notch makes a bar weaker than the height that is left', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'fracture', 'fracture-2d');
  const strongest = async () => {
    await expect(demo.locator('.caption')).toContainText('Broken', { timeout: 60_000 });
    return parseFloat((await read('peak').textContent()) ?? '');
  };
  await demo.getByRole('button', { name: 'Pull' }).click();
  const whole = await strongest();
  await demo.getByLabel('Notch').fill('40');
  await expect(read('parts')).toHaveText('1');
  expect(await strongest()).toBeLessThan(0.6 * whole);
});
