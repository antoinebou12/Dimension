import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  'hdr-lighting': 'hdr-lighting',
  'hdr-lighting-ball': 'hdr-lighting',
  'hdr-lighting-harmonics': 'hdr-lighting',
  'hdr-lighting-sampling': 'hdr-lighting',
});

test('hdr-lighting: less exposure cuts off less light', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'hdr-lighting', 'hdr-lighting');
  expect(number(await read('peak').textContent())).toBeGreaterThan(1000);
  const cut = number(await read('cut').textContent());
  expect(cut).toBeGreaterThan(20);
  await set(demo.getByLabel('Exposure'), '-16');
  await expect(read('cut')).toHaveText('0 %');
});

test('hdr-lighting: an own file lights all demos', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'hdr-lighting', 'hdr-lighting');
  // Two pixels: red 1 and blue 4.
  const head = Buffer.from('#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n');
  const light = Buffer.from([128, 0, 0, 129, 0, 0, 128, 131]);
  const file = (buffer: Buffer) => ({ name: 'two.hdr', mimeType: 'image/vnd.radiance', buffer });
  await demo.locator('input[type=file]').setInputFiles(file(Buffer.concat([head, light])));
  await expect(demo.locator('.drop-file')).toContainText('two.hdr now lights');
  // Blue counts 7 % for the brightness.
  await expect(read('peak')).toHaveText('0.289 × white');
  await demo.locator('input[type=file]').setInputFiles(file(head));
  await expect(demo.locator('.drop-file')).toHaveAttribute('data-state', 'failed');
});

test('hdr-lighting-ball: paths add up', async ({ page }) => {
  const { read } = await openDemo(page, 'hdr-lighting', 'hdr-lighting-ball');
  await expect.poll(async () => number(await read('samples').textContent())).toBeGreaterThan(2);
});

test('hdr-lighting-harmonics: each band makes the error smaller', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'hdr-lighting', 'hdr-lighting-harmonics');
  const errors = [];
  for (const bands of ['1', '2', '3']) {
    await set(demo.getByRole('slider', { name: 'Bands' }), bands);
    errors.push(number(await read('mean').textContent()));
  }
  expect(errors[1]).toBeLessThan(0.6 * errors[0]);
  expect(errors[2]).toBeLessThan(0.6 * errors[1]);
});

test('hdr-lighting-sampling: rays to bright places have less noise', async ({ page }) => {
  test.slow();
  const { read } = await openDemo(page, 'hdr-lighting', 'hdr-lighting-sampling');
  await expect(read('error').first()).toHaveText(/%/, { timeout: 60_000 });
  const [random, bright] = (await read('error').allTextContents()).map(number);
  expect(random).toBeGreaterThan(2 * bright);
});
