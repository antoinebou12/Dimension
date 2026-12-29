import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ recommender: 'recommender', 'recommender-test': 'recommender', 'recommender-steps': 'recommender' });

test('recommender: the formula gives the guess, which never sees the rating of its own cell', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'recommender');
  await set(demo.getByRole('combobox', { name: 'Food' }), '0');
  for (const method of ['Similar people', 'Similar ratings', 'Same tags']) {
    await demo.getByRole('button', { name: method }).click();
    await set(demo.getByRole('slider', { name: 'Stars in this cell' }), '5');
    const guess = await read('guess').textContent();
    const shown = (await demo.locator('.formula').first().textContent())!.split('=').at(-1)!;
    expect(Math.abs(number(shown) - number(guess))).toBeLessThanOrEqual(0.051);
    await set(demo.getByRole('slider', { name: 'Stars in this cell' }), '1');
    await expect(read('real')).toHaveText('1');
    await expect(read('guess')).toHaveText(guess!);
  }
});

test('recommender: only the tags know a food that nobody has rated', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'recommender');
  const person = demo.getByRole('combobox', { name: 'Person' });
  await set(demo.getByRole('combobox', { name: 'Food' }), '6');
  for (let i = 0; i < 8; i++) {
    await set(person, String(i));
    await set(demo.getByRole('slider', { name: 'Stars in this cell' }), '0');
  }
  // Dan loves spicy food, and this one is spicy.
  await set(person, '3');
  const average = await read('average').textContent();
  await expect(read('guess')).toHaveText(average!);
  await demo.getByRole('button', { name: 'Same tags' }).click();
  expect(number(await read('guess').textContent())).toBeGreaterThan(number(average) + 0.5);
});
