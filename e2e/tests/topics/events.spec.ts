import { test, expect } from '@playwright/test';
import { demos, number, openDemo } from '../pages';

demos({ events: 'events' });

test('events: what goes through the gate ends in the bin', async ({ page }) => {
  const { read } = await openDemo(page, 'events');
  const value = async (name: string) => number(await read(name).textContent());
  await expect.poll(() => value('passed'), { timeout: 20_000 }).toBeGreaterThan(3);
  await expect.poll(() => value('inside'), { timeout: 20_000 }).toBeGreaterThan(3);
  expect(await value('loudest')).toBeGreaterThan(1);
});
