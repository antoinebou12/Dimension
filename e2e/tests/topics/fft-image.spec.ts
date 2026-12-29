import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo } from '../pages';

demos({ 'fft-image': 'fft-image' });

test('fft-image: notch filter removes periodic noise and preserves high PSNR', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'fft-image');
  await drawn(page);
  expect(number(await read('psnr').textContent())).toBeGreaterThan(20);
  await demo.getByRole('button', { name: 'Low-pass' }).click();
  await drawn(page);
  await expect(read('filter')).toHaveText('lowpass');
});
