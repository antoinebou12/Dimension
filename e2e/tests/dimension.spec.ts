import { test, expect, type Page } from '@playwright/test';

// The start page: one panel per topic, one box per demo.

/** Topics in order, with the number of their boxes. */
const TOPICS = {
  Collision: 7, Physics: 7, Kinematics: 7, Meshes: 6, Graphs: 4, 'Machine learning': 6, Optimization: 5,
  Matrices: 9, 'Solving equations': 6, Numerical: 5, 'Signals and noise': 3, '3D': 6,
} as const;

const topic = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const button = (page: Page, name: string) =>
  page.getByRole('navigation', { name: 'Topics' }).getByRole('link', { name, exact: true });

/** Name, address and topic of every box. */
async function boxes(page: Page) {
  await page.goto('/');
  return page.locator('.box').evaluateAll((all) =>
    all.map((a) => ({
      name: a.querySelector('strong')!.textContent!,
      address: (a as HTMLAnchorElement).href,
      topic: a.closest('section')!.id,
    })));
}

test('the start page shows all topics', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Dimension');
  await expect(page.getByRole('region')).toHaveCount(Object.keys(TOPICS).length);
  for (const [name, count] of Object.entries(TOPICS)) {
    await expect(topic(page, name).getByRole('listitem')).toHaveCount(count);
  }
});

test('a topic button shows this topic only', async ({ page }) => {
  await page.goto('/');
  for (const name of Object.keys(TOPICS)) {
    await button(page, name).click();
    await expect(page.getByRole('region')).toHaveCount(1);
    await expect(topic(page, name)).toBeInViewport();
    await expect(button(page, name)).toHaveAttribute('aria-current', 'true');
  }
  await button(page, 'All').click();
  await expect(page.getByRole('region')).toHaveCount(Object.keys(TOPICS).length);
  // The address of a topic works on its own, and so does the back button.
  await page.goto('/#scenes');
  await expect(page.getByRole('region')).toHaveCount(1);
  await expect(topic(page, '3D')).toBeVisible();
});

test('every box has its own address and leads back to its topic', async ({ page }) => {
  test.slow();
  const all = await boxes(page);
  expect(new Set(all.map((b) => b.address)).size).toBe(all.length);
  const titles = new Map<string, string>();
  for (const box of all) {
    // From an empty page, because a change of the part after `#` alone loads nothing.
    await page.goto('about:blank');
    const response = await page.goto(box.address);
    expect(response?.status(), box.name).toBe(200);
    const back = page.getByRole('link', { name: 'All demos' });
    await expect(back, box.name).toHaveAttribute('href', new RegExp(`index\\.html#${box.topic}$`));
    const title = await page.title();
    // The six arm methods share a page, which marks the method instead.
    if (!box.address.includes('learn/ik/')) {
      expect(titles.get(title), `${box.name}: ${title}`).toBeUndefined();
      titles.set(title, box.name);
    }
  }
});

test('every picture loads', async ({ page }) => {
  await page.goto('/');
  const pictures = page.locator('.box img');
  expect(await pictures.count()).toBe(Object.values(TOPICS).reduce((a, b) => a + b));
  for (const picture of await pictures.all()) {
    await picture.scrollIntoViewIfNeeded();
    await expect
      .poll(() => picture.evaluate((img: HTMLImageElement) => img.naturalWidth), { message: (await picture.getAttribute('src'))! })
      .toBeGreaterThan(0);
  }
});

test('the dark mode button works and stays on', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Toggle dark mode' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.goto('/mathlib/graph/#sec-graph');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
});

test('no page is wider than a phone', async ({ page }) => {
  test.slow();
  await page.setViewportSize({ width: 375, height: 800 });
  const pages = new Set(['/', ...(await boxes(page)).map((b) => new URL(b.address).pathname)]);
  const wide: string[] = [];
  for (const address of pages) {
    await page.goto(address, { waitUntil: 'networkidle' });
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    if (overflow > 0) wide.push(`${address}: ${overflow} px too wide`);
  }
  expect(wide).toEqual([]);
});
