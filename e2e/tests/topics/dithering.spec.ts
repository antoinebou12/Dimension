import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ dithering: 'dithering' });

test('dithering: switches methods and reduces low-pass error below threshold', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'dithering');
  await set(demo.getByLabel('Quantization levels'), '2');
  await demo.getByRole('button', { name: 'Threshold (none)' }).click();
  await drawn(page);
  const threshErr = number(await read('lowpass').textContent());

  await demo.getByRole('button', { name: 'Floyd-Steinberg' }).click();
  await drawn(page);
  const fsErr = number(await read('lowpass').textContent());
  expect(fsErr).toBeLessThan(threshErr);

  await demo.getByRole('button', { name: 'Fractional IGN' }).click();
  await drawn(page);
  const ignErr = number(await read('lowpass').textContent());
  expect(ignErr).toBeLessThan(threshErr);
});
