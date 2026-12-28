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
export const number = (text: string | null) => Number.parseFloat((text ?? '').replace('−', '-'));

/** Waits until a number stays the same for half a second, and returns it. */
export async function settled(read: () => Promise<number>) {
  let last = Number.NaN;
  await expect.poll(async () => {
    const before = last;
    last = await read();
    return last === before;
  }, { timeout: 20_000, intervals: [500] }).toBe(true);
  return last;
}

/** A picture of the canvas as text, to see whether it changes. */
export const snapshot = (demo: Locator) =>
  demo.locator('canvas').first().evaluate((el: HTMLCanvasElement) => el.toDataURL());

/** The tests that every page needs. The table has the name of each demo and its page. */
export function demos(table: Readonly<Record<string, string>>) {
  for (const path of new Set(Object.values(table))) {
    test(`${path}: the page explains its demos and leads back`, async ({ page }) => {
      await page.goto(`/demos/${path}/`);
      for (const section of await page.locator('section:has([data-demo])').all()) {
        await expect(section.locator('p').first()).not.toBeEmpty();
      }
      for (const link of await page.locator('.neighbors a').all()) {
        const address = new URL((await link.getAttribute('href'))!, page.url());
        expect((await page.request.get(address.href)).status(), address.pathname).toBe(200);
      }
      // Leaving earlier would stop the download of the WASM file, and the page reports that.
      const first = page.locator('[data-demo]').first();
      await first.scrollIntoViewIfNeeded();
      await expect(first).toHaveAttribute('data-state', 'ready', { timeout: 30_000 });
      await page.getByRole('link', { name: 'All demos' }).click();
      await expect(page.getByRole('heading', { level: 1 })).toContainText('Dimension');
    });
  }

  for (const [name, path] of Object.entries(table)) {
    test(`${name}: starts and draws`, async ({ page }) => {
      const { demo } = await openDemo(page, path, name);
      const canvas = demo.locator('canvas, .chart svg').first();
      await expect(canvas).toBeVisible();
      // A stage that was never drawn has one color only.
      await expect
        .poll(() =>
          canvas.evaluate((el: HTMLCanvasElement | SVGElement) => {
            if (el instanceof SVGElement) return el.querySelectorAll('path, line, text').length;
            const { data } = el.getContext('2d')!.getImageData(0, 0, el.width, el.height);
            const seen = new Set<number>();
            for (let i = 0; i < data.length; i += 4 * 37) seen.add((data[i] << 16) | (data[i + 1] << 8) | data[i + 2]);
            return seen.size;
          }))
        .toBeGreaterThan(3);
      await expect(demo.locator('.failure')).toHaveCount(0);
    });

    test(`${name}: is not wider than a phone`, async ({ page }) => {
      await page.setViewportSize({ width: 375, height: 800 });
      await openDemo(page, path, name);
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      expect(overflow).toBeLessThanOrEqual(0);
    });
  }
}
