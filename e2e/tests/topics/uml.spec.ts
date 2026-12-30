import { test, expect, type Page } from '@playwright/test';
import { openDemo, set } from '../pages';

const PAGES: Record<string, string[]> = {
  tcp: ['tcp-states', 'tcp-loss'],
  raft: ['raft-states', 'raft-entry'],
  torrent: ['torrent-round'],
  gjk: ['gjk-flow'],
  circuit: ['circuit-step'],
  'language-model': ['language-model-flow'],
  rag: ['rag-parts'],
  recommender: ['recommender-steps'],
  'sound-wavelet': ['sound-wavelet-flow'],
};

/** Texts of a diagram that touch each other, or that stick out of it. */
const flaws = (page: Page, name: string) =>
  page.locator(`[data-demo="${name}"] svg[role="img"]`).evaluate((svg) => {
    const frame = svg.parentElement!.getBoundingClientRect();
    const texts = [...svg.querySelectorAll('text')].map((t) => ({ text: t.textContent, box: t.getBoundingClientRect() }));
    return texts.flatMap(({ text, box: a }, i) => [
      ...(a.left < frame.left || a.right > frame.right ? [`cut: ${text}`] : []),
      ...texts.slice(i + 1)
        .filter(({ box: b }) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 3)
        .map((other) => `${text} touches ${other.text}`),
    ]);
  });

test('all diagrams can be read on a phone', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 });
  for (const [path, names] of Object.entries(PAGES)) {
    for (const name of names) {
      const { demo } = await openDemo(page, path, name);
      await expect(demo.getByRole('img')).toHaveAttribute('aria-label', /^Diagram/);
      expect(await flaws(page, name), name).toEqual([]);
    }
  }
});

test('the diagrams light up what the demo does', async ({ page }) => {
  const marked = (name: string) => page.locator(`[data-demo="${name}"] [aria-current="step"]`);

  const tcp = await openDemo(page, 'tcp');
  const time = tcp.demo.locator('.player input');
  await page.locator('[data-demo="tcp-states"]').scrollIntoViewIfNeeded();
  await expect(marked('tcp-states')).toContainText('Slow start');
  const seen = new Set<string>();
  for (let step = 0; step <= Number(await time.getAttribute('max')); step += 20) {
    await set(time, String(step));
    seen.add((await marked('tcp-states').textContent())!.match(/Slow start|Congestion|Fast/)![0]);
  }
  expect([...seen].sort()).toEqual(['Congestion', 'Fast', 'Slow start']);

  const gjk = await openDemo(page, 'gjk');
  await page.locator('[data-demo="gjk-flow"]').scrollIntoViewIfNeeded();
  await gjk.demo.getByRole('button', { name: 'Show an overlap' }).click();
  await gjk.demo.scrollIntoViewIfNeeded();
  const step = gjk.demo.locator('.player input');
  await set(step, (await step.getAttribute('max'))!);
  await expect(marked('gjk-flow')).toHaveText('Depth');
});
