import { test, expect, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

// The start page: one panel per topic, one box per demo.

/** Topics in order, with the number of their boxes, as they stand in the file. */
const source = readFileSync(join(__dirname, '../../website/index.html'), 'utf8');
const TOPICS: Record<string, number> = Object.fromEntries(
  source.split('<section class="section topic"').slice(1).map((section) => [
    section.match(/<h2[^>]*>(?:<span[^>]*><\/span>)?([^<]+)<\/h2>/)![1].replace(/&amp;/g, '&'),
    section.split('class="box"').length - 1,
  ]));

/** The tests that visit every page are cut into parts, which run at the same time. */
const PARTS = [0, 1, 2, 3];
const share = (addresses: string[], part: number) =>
  [...new Set(addresses.map((address) => new URL(address).pathname))].filter((_, i) => i % PARTS.length === part);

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
  expect(Object.keys(TOPICS).length).toBeGreaterThan(10);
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

test('on a phone, a topic button leads down to its boxes', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 });
  await page.goto('/');
  await button(page, 'Matrices').click();
  await expect(topic(page, 'Matrices').getByRole('listitem').first()).toBeInViewport();
});

for (const part of PARTS) {
  test(`every box leads to a page and back to its topic, part ${part + 1}`, async ({ page }) => {
    test.slow();
    const all = await boxes(page);
    expect(new Set(all.map((b) => b.address)).size).toBe(all.length);
    const pages = share(all.map((b) => b.address), part);
    const titles = new Map<string, string>();
    for (const box of all.filter((b) => pages.includes(new URL(b.address).pathname))) {
      // From an empty page, because a change of the part after `#` alone loads nothing.
      await page.goto('about:blank');
      const response = await page.goto(box.address);
      expect(response?.status(), box.name).toBe(200);
      const back = page.getByRole('link', { name: 'All demos' });
      await expect(back, box.name).toHaveAttribute('href', new RegExp(`index\\.html#${box.topic}$`));
      const title = await page.title();
      // The six arm methods share a page, which marks the method instead. The Rust tests compare the
      // titles of different pages, here it is about the demos that share one.
      if (!box.address.includes('demos/ik/')) {
        expect(titles.get(title), `${box.name}: ${title}`).toBeUndefined();
        titles.set(title, box.name);
      }
    }
  });
}

test('the search finds a demo in any topic', async ({ page }) => {
  await page.goto('/#graphs');
  const field = page.getByRole('searchbox', { name: 'Find a demo' });
  await field.fill('avbd');
  await expect(topic(page, 'Rigid bodies').getByRole('listitem')).toHaveCount(1);
  await expect(topic(page, 'Graphs')).toBeHidden();
  await field.fill('nothing like this');
  await expect(page.getByRole('region')).toHaveCount(0);
  await expect(page.getByRole('status')).toContainText('No demo fits');
  // A click on the topic that is already in the address ends the search too.
  await button(page, 'Graphs').click();
  await expect(field).toHaveValue('');
  await expect(page.getByRole('region')).toHaveCount(1);
  await field.fill('cutting jelly');
  await field.press('Enter');
  await expect(page).toHaveURL(/demos\/soft-cutting\/$/);
});

test('the bar leads to any demo, to the next one and back', async ({ page }) => {
  const all = await boxes(page);
  await page.goto('/demos/bvh/');
  const menu = page.getByRole('dialog', { name: 'All demos' });
  await expect(menu).toBeHidden();

  // The menu opens at the topic of this demo and marks it.
  await page.getByRole('button', { name: 'choose another demo' }).click();
  await expect(menu.getByRole('button', { name: 'Collision' })).toHaveAttribute('aria-pressed', 'true');
  await expect(menu.getByRole('link', { name: 'Boxes in a tree' })).toHaveAttribute('aria-current', 'page');
  await menu.getByRole('button', { name: 'Graphs' }).click();
  await expect(menu.getByRole('listitem')).toHaveCount(TOPICS.Graphs);
  await page.keyboard.press('Escape');
  await expect(menu).toBeHidden();

  // The search opens with a key. Enter takes the best match: a name wins over a description.
  await page.keyboard.press('/');
  await page.keyboard.type('water');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/demos\/fluid\/$/);

  // Next goes through all demos in the order of the start page. Kinematics shares one page.
  const first = all.findIndex((box) => box.address.includes('demos/ik/'));
  await page.goto(all[first].address);
  for (const box of all.slice(first + 1, first + 4)) {
    await page.getByRole('link', { name: `Next: ${box.name}` }).click();
    await expect(page).toHaveURL(box.address);
    await expect(page.getByRole('button', { name: `Kinematics, ${box.name}:` })).toBeVisible();
  }
  await page.getByRole('link', { name: 'All demos' }).click();
  await expect(page).toHaveURL(/#kinematics$/);
  await expect(page.getByRole('region')).toHaveCount(1);
});

test('without the start page, a demo still has its link back', async ({ page }) => {
  await page.route((url) => ['/', '/index.html'].includes(url.pathname), (route) => route.fulfill({ status: 404 }));
  await page.goto('/demos/bvh/');
  await expect(page.getByRole('link', { name: 'All demos' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Toggle dark mode' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'choose another demo' })).toBeHidden();
});

test('an old address leads to the page that took its place', async ({ page }) => {
  await page.goto('/');
  for (const [old, now] of [
    ['/learn/bvh/', '/demos/bvh/'],
    ['/demos/text-tools/', '/demos/edit-distance/'],
    ['/learn/text-tools/', '/demos/edit-distance/'],
    ['/learn/rods', '/demos/rods/'],
    ['/learn/ik/#fabrik', '/demos/ik/#fabrik'],
    ['/learn/ik/index.html?x=1#ccd', '/demos/ik/index.html?x=1#ccd'],
    ['/demos/wind-suction/', '/demos/wind/'],
  ]) {
    await page.goto(old);
    await expect(page).toHaveURL(now);
    await expect(page.getByRole('link', { name: 'All demos' })).toBeVisible();
  }
  // The start page of the old folder.
  await page.goto('/learn/');
  await expect(page).toHaveURL(/\/index\.html#collision$/);
  // The back button does not stop at the old address, or it would lead forward again.
  await page.goto('/#physics');
  await page.goto('/learn/bvh/');
  await expect(page).toHaveURL('/demos/bvh/');
  await page.goBack();
  await expect(page).toHaveURL('/#physics');
  expect((await page.request.get('/learn/no-such-page/')).status()).toBe(404);
});

test('every picture loads', async ({ page }) => {
  await page.goto('/');
  const pictures = page.locator('.box img');
  expect(await pictures.count()).toBe(Object.values(TOPICS).reduce((a, b) => a + b));
  // They only load when they come into view. All at once is much faster than scrolling to each one.
  const broken = await pictures.evaluateAll((all) => Promise.all((all as HTMLImageElement[]).map(async (img) => {
    img.loading = 'eager';
    return img.decode().then(() => '', () => img.getAttribute('src'));
  })));
  expect(broken.filter(Boolean)).toEqual([]);
});

test('the dark mode button works and stays on', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Toggle dark mode' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.goto('/mathlib/graph/#sec-graph');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
});

for (const part of PARTS) {
  test(`no page is wider than a phone, part ${part + 1}`, async ({ page }) => {
    test.slow();
    await page.setViewportSize({ width: 375, height: 800 });
    const all = await boxes(page);
    const wide: string[] = [];
    for (const address of share([page.url(), ...all.map((b) => b.address)], part)) {
      await page.goto(address, { waitUntil: 'networkidle' });
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      if (overflow > 0) wide.push(`${address}: ${overflow} px too wide`);
    }
    expect(wide).toEqual([]);
  });
}
