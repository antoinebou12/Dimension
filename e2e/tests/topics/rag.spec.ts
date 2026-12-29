import { test, expect } from '@playwright/test';
import { demos, openDemo } from '../pages';

demos({ rag: 'rag', recommender: 'rag' });

test('rag: retrieves relevant citations and recommender lists unrated items', async ({ page }) => {
  const r = await openDemo(page, 'rag', 'rag');
  await expect(r.read('topSource')).toContainText('Physics Solvers');
  await r.demo.getByRole('button', { name: '2D FFT' }).click();
  await expect(r.read('topSource')).toContainText('Rendering');

  const rec = await openDemo(page, 'rag', 'recommender');
  await expect(rec.read('pred')).toContainText('/ 5');
  await rec.demo.getByRole('button', { name: 'Item-based CF' }).click();
  await expect(rec.read('reason')).toContainText('Similar to');
});
