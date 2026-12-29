import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ filters: 'filters', 'filters-response': 'filters', 'sound-wavelet': 'filters' });

test('filters: above half of the rate, you hear a slower tone', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'filters');
  for (const [tone, heard] of [['3000', '3,000 Hz'], ['5000', '3,000 Hz'], ['7800', '200 Hz'], ['8000', '0 Hz']]) {
    await set(demo.getByLabel('Tone', { exact: false }).first(), tone);
    await expect(read('heard')).toHaveText(heard);
  }
});

test('filters: each bit makes the noise 6 decibels quieter', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'filters');
  for (const bits of ['3', '8', '16']) {
    await set(demo.getByLabel('Bits for each sample'), bits);
    const [measured, rule] = [number(await read('measured').textContent()), number(await read('rule').textContent())];
    expect(Math.abs(measured - rule)).toBeLessThan(1);
  }
});

test('filters-response: each filter lets its tones through', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'filters', 'filters-response');
  const gains = async () => [number(await read('low').textContent()), number(await read('high').textContent())];
  let [low, high] = await gains();
  expect(low).toBeCloseTo(0, 0);
  expect(high).toBeLessThan(-18);
  const picture = await snapshot(demo);
  await demo.getByRole('button', { name: 'High-pass' }).click();
  await drawn(page);
  [low, high] = await gains();
  expect(low).toBeLessThan(-25);
  expect(high).toBeCloseTo(0, 0);
  expect(await snapshot(demo)).not.toBe(picture);
  // A hundred factors are far steeper than five.
  await demo.getByRole('button', { name: 'Windowed sinc' }).click();
  await drawn(page);
  [low, high] = await gains();
  expect(low).toBeCloseTo(0, 1);
  expect(high).toBeLessThan(-70);
  expect(number(await read('work').textContent())).toBe(101);
});

test('filters-response: the corner can be dragged', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'filters', 'filters-response');
  const canvas = demo.locator('canvas').first();
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  // The dot at 1,000 Hz: the axis goes from 50 to 8,000 Hz on a logarithmic scale.
  const x = box.x + 44 + ((box.width - 58) * Math.log(1000 / 50)) / Math.log(8000 / 50);
  const y = box.y + 24 + ((box.height - 60) * 33) / 110;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 60, y - 30, { steps: 4 });
  await page.mouse.up();
  await drawn(page);
  expect(Number(await demo.getByLabel('Frequency').inputValue())).toBeGreaterThan(1500);
  expect(number(await read('corner').textContent())).toBeGreaterThan(3);
});

test('filters: plays the sound only after a click', async ({ page }) => {
  await page.addInitScript(() => {
    const own = window as unknown as { sounds: number };
    own.sounds = 0;
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...when) {
      own.sounds += 1;
      return start.apply(this, when);
    };
  });
  const { demo } = await openDemo(page, 'filters', 'filters-response');
  const sounds = () => page.evaluate(() => (window as unknown as { sounds: number }).sounds);
  expect(await sounds()).toBe(0);
  await demo.getByRole('button', { name: 'Listen after' }).click();
  expect(await sounds()).toBe(1);
});

test('sound-wavelet: rock riff scalogram and Haar denoising work', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'filters', 'sound-wavelet');
  await drawn(page);
  await expect(read('gain')).toContainText('dB');
  await demo.getByRole('button', { name: 'Kick & hat' }).click();
  await drawn(page);
  await expect(read('snrOut')).toContainText('dB');
});
