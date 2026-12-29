import { test, expect } from '@playwright/test';
import { demos, drawn, openDemo } from '../pages';

demos({ dag: 'dag' });

test('dag: computes critical path and detects injected cycles', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'dag');
  await drawn(page);
  await expect(read('status')).toHaveText('Valid DAG');
  await demo.getByLabel(/Inject cycle edge/).check();
  await drawn(page);
  await expect(read('status')).toHaveText('CYCLE DETECTED');
});
