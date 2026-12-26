import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  jpeg: 'jpeg',
  'jpeg-block': 'jpeg',
  'jpeg-patterns': 'jpeg',
  'jpeg-color': 'jpeg',
  edges: 'edges',
  'edges-canny': 'edges',
});

test('jpeg: the browser reads files of every size and sees the same picture', async ({ page }) => {
  await openDemo(page, 'jpeg');
  const errors = await page.evaluate(async () => {
    // The page has already started this module.
    const address = '/learn/pkg/learn.js';
    const { testPicture, jpegEncode, shrinkChannels } = await import(address);
    const results: { size: string; found: string; error: number; smallColors: number }[] = [];
    // The average error in steps of 255.
    const distance = (a: Uint8Array, b: Uint8Array) =>
      Math.sqrt(a.reduce((sum, value, i) => sum + (value - b[i]) ** 2, 0) / a.length);
    for (const [width, height] of [[1, 1], [7, 9], [16, 16], [256, 192]]) {
      for (const quarter of [false, true]) {
        const original: Uint8Array = testPicture(width, height);
        const image = new Image();
        image.src = URL.createObjectURL(new Blob([jpegEncode(original, width, 95, quarter)], { type: 'image/jpeg' }));
        await image.decode();
        const context = new OffscreenCanvas(width, height).getContext('2d')!;
        context.drawImage(image, 0, 0);
        const { data } = context.getImageData(0, 0, width, height);
        const seen = original.map((_, i) => data[Math.floor(i / 3) * 4 + (i % 3)]);
        results.push({
          size: `${width} × ${height}`,
          found: `${image.naturalWidth} × ${image.naturalHeight}`,
          error: distance(original, seen),
          smallColors: distance(original, shrinkChannels(original, width, 1, quarter ? 2 : 1)),
        });
      }
    }
    return results;
  });
  expect(errors).toHaveLength(8);
  for (const { size, found, error, smallColors } of errors) {
    expect(found).toBe(size);
    // Colors with half the width and height lose something before the encoder even starts. The rest
    // of the way adds little at this quality.
    expect(error, size).toBeLessThan(smallColors + 5);
  }
});

test('jpeg: more quality costs more bytes and looks better', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'jpeg');
  const seen: [number, number][] = [];
  for (const quality of ['5', '20', '75', '100']) {
    const old = await read('size').textContent();
    await set(demo.getByLabel('Quality'), quality);
    if (quality !== '20' || seen.length) await expect(read('size')).not.toHaveText(old!);
    seen.push([number(await read('size').textContent()), number(await read('similar').textContent())]);
  }
  for (let i = 1; i < seen.length; i++) {
    expect(seen[i][0]).toBeGreaterThan(seen[i - 1][0]);
    expect(seen[i][1]).toBeGreaterThan(seen[i - 1][1]);
  }
  // Three bytes for each of 256 × 192 pixels.
  await expect(read('raw')).toHaveText('147.5 kB');
});

test('jpeg-block: the sky needs few bits, and the best quality keeps the pixels', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'jpeg', 'jpeg-block');
  const edges = number(await read('bits').textContent());
  // The bits in the list are the ones that the readout counts.
  const bits = (await demo.locator('.symbols b').allTextContents()).join('');
  expect(bits).toMatch(/^[01]+$/);
  expect(bits.length).toBe(edges);
  const canvas = demo.locator('canvas').first();
  await canvas.focus();
  for (let i = 0; i < 4; i++) await page.keyboard.press('ArrowUp');
  await drawn(page);
  expect(number(await read('bits').textContent())).toBeLessThan(edges / 4);
  await set(demo.getByLabel('Quality'), '100');
  expect(number(await read('error').textContent())).toBeLessThan(3);
});

test('jpeg-patterns: all 64 patterns together are the block', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'jpeg', 'jpeg-patterns');
  const slider = demo.getByRole('slider', { name: 'Patterns' });
  const error = async (count: string) => {
    await set(slider, count);
    return number(await read('error').textContent());
  };
  const [one, half, all] = [await error('1'), await error('32'), await error('64')];
  expect(half).toBeLessThan(one / 2);
  expect(all).toBeLessThan(0.01);
});

test('jpeg-color: coarse colors hurt less than coarse brightness', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'jpeg', 'jpeg-color');
  for (const factor of ['1', '3']) {
    await set(demo.getByRole('slider'), factor);
    expect(number(await read('kept-color').textContent())).toBeLessThan(number(await read('kept-light').textContent()));
    expect(number(await read('similar-color').textContent())).toBeGreaterThan(number(await read('similar-light').textContent()) + 3);
  }
});

test('edges: a pixel is the sum that the picture shows, and two passes cost less', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'edges');
  await demo.getByLabel('Noise').uncheck();
  await set(demo.getByRole('slider', { name: 'Pixel' }), '200');
  await expect(read('square')).toHaveText('5 × 5 = 25');
  await expect(read('twice')).toHaveText('5 + 5 = 10');
  await demo.getByRole('button', { name: 'Median' }).click();
  await drawn(page);
  await expect(read('square')).toHaveText('none, it sorts');

  // A square on the left end of a bright bar: brighter on the right, so the sum is positive.
  await demo.getByRole('button', { name: 'Sobel →' }).click();
  await set(demo.getByRole('slider', { name: 'Pixel' }), String(9 * 24 + 6));
  expect(number(await read('result').textContent())).toBeGreaterThan(100);
  await expect(demo.locator('.caption')).toContainText('brighter on the right');
});

test('edges-canny: the thresholds decide which lines stay', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'edges', 'edges-canny');
  const numbers = async () => {
    const [edges, strong, linked, dropped] = await Promise.all(
      ['edges', 'strong', 'linked', 'dropped'].map(async (name) => number(await read(name).textContent())),
    );
    expect(edges).toBe(strong + linked);
    return { edges, dropped };
  };
  const first = await numbers();
  expect(first.edges).toBeGreaterThan(1000);
  expect(first.dropped).toBeGreaterThan(100);
  await set(demo.getByLabel('High threshold'), '30');
  const strict = await numbers();
  expect(strict.edges).toBeLessThan(first.edges / 2);
  // With equal thresholds, no pixel is weak.
  await set(demo.getByLabel('Low threshold'), '30');
  expect((await numbers()).dropped).toBe(0);

  const picture = await snapshot(demo);
  await demo.getByRole('button', { name: 'Next' }).click();
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(picture);
});
