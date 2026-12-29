import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ rag: 'rag', 'rag-test': 'rag', 'rag-parts': 'rag' });

test('rag: the diagram follows the steps from a question to an answer with its source', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rag');
  const step = demo.getByRole('slider', { name: 'Step' });
  const question = demo.getByRole('textbox', { name: 'Your question' });
  const running = demo.locator('.uml [aria-current="step"]');
  for (const [i, name] of ['Documents', 'Cut', 'Build', 'Question', 'Find', 'Merge', 'Write', 'Answer'].entries()) {
    await set(step, String(i));
    await expect(running.first()).toContainText(name);
  }
  await set(question, 'When does the last bus leave?');
  await expect(read('answer')).toContainText('The last bus from Oberried leaves at 18:40');
  await expect(read('answer')).toContainText(/\[[123]\]/);
  await set(question, 'Who won the football match?');
  await expect(read('answer')).toContainText('do not say anything');

  await demo.locator('.uml').getByText('Merge').click();
  await expect(step).toHaveValue('5');
  await set(question, 'Can we bring our dog?');
  // The points must follow from the places in the same row: 1/(60 + place) for each ranking.
  const row = demo.locator('table.compare tbody tr').first();
  const places = (await row.locator('td').allTextContents()).slice(0, 2).map((text) => Number(text) || Infinity);
  await expect(row).toContainText(`= ${places.reduce((sum, place) => sum + 1 / (60 + place), 0).toFixed(4)}`);

  await demo.getByText('Use your own documents').click();
  const own = demo.getByRole('textbox', { name: /^Text/ });
  await set(own, '# Garden\nThe red key opens the shed. Roses need water in the evening.');
  await set(question, 'What opens the shed?');
  await set(step, '7');
  await expect(read('answer')).toContainText('The red key opens the shed.');
  await set(own, '');
  await expect(read('chunks')).toHaveText('0');
});

test('rag: small chunks without overlap lose answers', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rag', 'rag-test');
  const found = async () => number(await read('ranks').textContent());
  await set(demo.getByRole('slider', { name: 'Chunks in the prompt' }), '3');
  const whole = await found();
  expect(whole).toBeGreaterThanOrEqual(10);
  await set(demo.getByRole('slider', { name: 'Words in a chunk' }), '10');
  await set(demo.getByRole('slider', { name: 'Shared with the next chunk' }), '0');
  expect(await found()).toBeLessThan(whole);
});
