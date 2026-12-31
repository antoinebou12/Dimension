import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ character: 'character', 'character-slide': 'character' });

test('character: walks with the keys and jumps', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'character');
  await demo.locator('canvas').focus();
  await page.keyboard.down('ArrowRight');
  await expect.poll(async () => number(await read('speed').textContent())).toBeGreaterThan(2);
  await page.keyboard.up('ArrowRight');
  await expect(read('speed')).toHaveText('0 m/s');
  await page.keyboard.down('Space');
  await expect(read('state')).toHaveText('In the air');
  await page.keyboard.up('Space');
  await expect(read('state')).toHaveText('Walks');
});

test('character-slide: a corner stops the character, a wall only turns it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'character', 'character-slide');
  const lost = async () => number(await read('lost').textContent());
  const corner = await lost();
  await demo.getByRole('button', { name: 'A wall' }).click();
  await expect.poll(lost).toBeLessThan(corner);
  const last = demo.getByRole('slider', { name: /^Step/ });
  await set(last, (await last.getAttribute('max'))!);
  const [wished, went] = [number(await read('wished').textContent()), number(await read('went').textContent())];
  expect(went).toBeLessThan(wished);
  expect(went).toBeGreaterThan(0.6 * wished);
});
