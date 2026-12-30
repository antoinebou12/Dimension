import { test, expect } from '@playwright/test';
import { demos, number, openDemo } from '../pages';

demos({ 'sound-wavelet': 'sound-wavelet', 'sound-wavelet-step': 'sound-wavelet', 'sound-wavelet-flow': 'sound-wavelet' });

test('sound-wavelet: wavelets win for clicks, and the filter wins for a melody', async ({ page }) => {
  await page.addInitScript(() => {
    const own = window as unknown as { sounds: number };
    own.sounds = 0;
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...when) {
      own.sounds += 1;
      return start.apply(this, when);
    };
  });
  const { demo, read } = await openDemo(page, 'sound-wavelet');
  const ratio = async (name: string) => number(await read(name).textContent());
  expect(await ratio('after')).toBeGreaterThan((await ratio('before')) + 9);
  expect(await ratio('after')).toBeGreaterThan((await ratio('filter')) + 3);
  await demo.getByRole('button', { name: 'Melody' }).click();
  expect(await ratio('filter')).toBeGreaterThan((await ratio('after')) + 2);

  const sounds = () => page.evaluate(() => (window as unknown as { sounds: number }).sounds);
  expect(await sounds()).toBe(0);
  await demo.getByRole('button', { name: 'Listen' }).click();
  expect(await sounds()).toBe(1);

  // The same with the best settings of both.
  const test = page.locator('[data-demo="sound-wavelet-test"]');
  await test.scrollIntoViewIfNeeded();
  await expect(test.locator('[aria-current]')).toContainText(['Wavelets', 'Low-pass', '']);
});

test('sound-wavelet-step: Daubechies 4 finds no details in a line, and Haar does', async ({ page }) => {
  const { demo } = await openDemo(page, 'sound-wavelet', 'sound-wavelet-step');
  await expect(demo).toContainText('0 of 8 details are nearly 0');
  await demo.getByRole('button', { name: 'Daubechies 4' }).click();
  // Only the last detail is left, because it also sees the start of the line.
  await expect(demo).toContainText('7 of 8 details are nearly 0');
});
