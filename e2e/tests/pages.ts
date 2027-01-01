import { test, expect, type Locator, type Page } from '@playwright/test';

// What the tests of all algorithm pages (demos/wasm-demo) share.

const problems: string[] = [];

test.beforeEach(({ page }) => {
  problems.length = 0;
  page.on('console', (m) => m.type() === 'error' && problems.push(m.text()));
  page.on('pageerror', (e) => problems.push(e.message));
});

test.afterEach(() => {
  expect(problems).toEqual([]);
});

/** Waits until the demos have drawn what the controls say. They do that once per frame. */
export const drawn = (page: Page) =>
  page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))));

/** Scrolls to a demo and waits until it runs and has written its first numbers. */
export async function openDemo(page: Page, path: string, name = path, hash = '') {
  await page.goto(`/demos/${path}/${hash}`);
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true');
  const demo = page.locator(`[data-demo="${name}"]`);
  await demo.scrollIntoViewIfNeeded();
  await expect(demo).toHaveAttribute('data-state', 'ready', { timeout: 30_000 });
  // A demo above that grew while it loaded can have pushed this one out of view, where it does not draw.
  await demo.scrollIntoViewIfNeeded();
  await drawn(page);
  const read = (value: string) => demo.locator(`[data-value="${value}"]`);
  return { demo, read };
}

/** Moves a slider or picks from a list, and waits for the new numbers. */
export async function set(control: Locator, value: string) {
  const list = await control.evaluate((el) => el.tagName === 'SELECT');
  await (list ? control.selectOption(value) : control.fill(value));
  await drawn(control.page());
}

/** The first number in a text like `12.5 mm`. */
export const number = (text: string | null) =>
  Number.parseFloat((text ?? '').replace('−', '-').replace(/,(?=\d{3})/g, ''));

/** A picture of the canvas as text, to see whether it changes. */
export const snapshot = (demo: Locator) =>
  demo.locator('canvas').first().evaluate((el: HTMLCanvasElement) => el.toDataURL());

/** How many colors or SVG marks a stage has after it has drawn. */
const marks = (canvas: Locator) =>
  canvas.evaluate((el: HTMLCanvasElement | SVGElement) => {
    if (el instanceof SVGElement) return el.querySelectorAll('path, line, text').length;
    const { data } = el.getContext('2d')!.getImageData(0, 0, el.width, el.height);
    const seen = new Set<string>();
    // With the opacity: black points on a clear stage differ in nothing else.
    for (let i = 0; i < data.length; i += 4 * 37) seen.add(data.subarray(i, i + 4).join());
    return seen.size;
  });

/** Waits until one demo of an open page runs, then checks that it drew. */
async function drawnDemo(page: Page, name: string) {
  const demo = page.locator(`[data-demo="${name}"]`);
  await demo.scrollIntoViewIfNeeded();
  await expect(demo).toHaveAttribute('data-state', 'ready', { timeout: 30_000 });
  // A demo above that grew while it loaded can have pushed this one out of view, where it does not draw.
  await demo.scrollIntoViewIfNeeded();
  await drawn(page);
  if (name === 'excavation') {
    await expect(demo.frameLocator('iframe').getByTestId('canvas')).toBeVisible();
    return;
  }
  const canvas = demo.locator('canvas, .chart svg').first();
  await expect(canvas).toBeVisible();
  // A stage that was never drawn has one color only.
  await expect.poll(() => marks(canvas)).toBeGreaterThan(3);
  await expect(demo.locator('.failure')).toHaveCount(0);
}

/** The tests that every page needs. The table has the name of each demo and its page. */
export function demos(table: Readonly<Record<string, string>>) {
  const byPage = new Map<string, string[]>();
  for (const [name, path] of Object.entries(table)) {
    const names = byPage.get(path) ?? [];
    names.push(name);
    byPage.set(path, names);
  }

  for (const [path, names] of byPage) {
    test(`${path}: the page explains its demos, they draw, and it leads back`, async ({ page }) => {
      test.setTimeout(Math.max(60_000, 20_000 + names.length * 15_000));
      await page.goto(`/demos/${path}/`);
      await expect(page.locator('html')).toHaveAttribute('data-ready', 'true');
      for (const section of await page.locator('section:has([data-demo])').all()) {
        await expect(section.locator('p').first()).not.toBeEmpty();
      }
      for (const link of await page.locator('.neighbors a').all()) {
        const address = new URL((await link.getAttribute('href'))!, page.url());
        expect((await page.request.get(address.href)).status(), address.pathname).toBe(200);
      }
      for (const name of names) await drawnDemo(page, name);
      // Leaving earlier would stop the download of the WASM file, and the page reports that.
      await page.getByRole('link', { name: 'All demos' }).click();
      await expect(page.getByRole('heading', { level: 1 })).toContainText('Dimension');
    });

    test(`${path}: is not wider than a phone`, async ({ page }) => {
      test.setTimeout(Math.max(60_000, 20_000 + names.length * 10_000));
      await page.setViewportSize({ width: 375, height: 800 });
      await page.goto(`/demos/${path}/`);
      await expect(page.locator('html')).toHaveAttribute('data-ready', 'true');
      for (const name of names) {
        const demo = page.locator(`[data-demo="${name}"]`);
        await demo.scrollIntoViewIfNeeded();
        await expect(demo).toHaveAttribute('data-state', 'ready', { timeout: 30_000 });
      }
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      expect(overflow).toBeLessThanOrEqual(0);
    });
  }
}
