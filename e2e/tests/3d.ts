import { expect, test, type Page } from '@playwright/test';

/** Mean color of a share of the canvas, from its upper left corner. */
export async function meanColor(page: Page, share = 1) {
  const photo = (await page.locator('#canvas').screenshot()).toString('base64');
  return page.evaluate(async ([photo, share]) => {
    const image = new Image();
    image.src = `data:image/png;base64,${photo}`;
    await image.decode();
    const [width, height] = [image.width, image.height].map((side) => Math.ceil(share * side));
    const context = new OffscreenCanvas(width, height).getContext('2d')!;
    context.drawImage(image, 0, 0);
    const { data } = context.getImageData(0, 0, width, height);
    return [0, 1, 2].map((c) => {
      let sum = 0;
      for (let i = c; i < data.length; i += 4) sum += data[i];
      return Math.round((4 * sum) / data.length);
    });
  }, [photo, share] as const);
}

/** Number of different colors in a photo of the canvas. */
export async function colors(page: Page) {
  const photo = (await page.locator('#canvas').screenshot()).toString('base64');
  return page.evaluate(async (photo) => {
    const image = new Image();
    image.src = `data:image/png;base64,${photo}`;
    await image.decode();
    const canvas = new OffscreenCanvas(image.width, image.height);
    const context = canvas.getContext('2d')!;
    context.drawImage(image, 0, 0);
    const { data } = context.getImageData(0, 0, image.width, image.height);
    const seen = new Set<number>();
    for (let i = 0; i < data.length; i += 4) {
      seen.add(((data[i] >> 4) << 8) | ((data[i + 1] >> 4) << 4) | (data[i + 2] >> 4));
    }
    return seen.size;
  }, photo);
}

/** Opens a 3D demo and waits until it draws. Skips the test if the browser has no WebGPU adapter. */
export async function open3d(page: Page, address: string) {
  const problems: string[] = [];
  page.on('pageerror', (e) => problems.push(e.message));
  await page.goto(address);
  const error = page.locator('#error');
  // An empty canvas shows the background, and the edges of the page around its round corners.
  await expect.poll(async () => (await error.isVisible()) || (await colors(page)) > 4, { timeout: 30_000 }).toBe(true);
  if (await error.isVisible()) {
    // Then the page has to say what it needs.
    await expect(error).toContainText('WebGPU');
    test.skip(true, 'this browser has no WebGPU adapter');
  }
  return { problems };
}
