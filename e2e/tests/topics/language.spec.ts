import { expect, test, type Locator } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  'bm25-search': 'bm25',
  'bm25-curves': 'bm25',
  'bm25-index': 'bm25',
  'language-model-train': 'language-model',
  'language-model-inside': 'language-model',
  'attention-steps': 'attention',
  'attention-softmax': 'attention',
  'attention-rotary': 'attention',
  'tokenizer-train': 'tokenizer',
  'tokenizer-encode': 'tokenizer',
  'text-tools-distance': 'text-tools',
  'text-tools-classifier': 'text-tools',
  'text-tools-ngrams': 'text-tools',
  'word-vectors-train': 'word-vectors',
  'word-vectors-pair': 'word-vectors',
  'word-vectors-counts': 'word-vectors',
});

/** Moves the steps of a player to the end. */
const finish = async (demo: Locator) => {
  const slider = demo.locator('.player input[type=range]');
  await slider.fill((await slider.getAttribute('max'))!);
};

test('bm25: nine fish do not beat a text with both words', async ({ page }) => {
  const { demo } = await openDemo(page, 'bm25', 'bm25-search');
  const first = demo.locator('.hits li').first();
  await expect(first).toContainText('Cat and fish');
  // 20.5 / 6.5 + 1 inside of the logarithm, 19 words, 24.7 on average: computed by hand.
  await expect(first).toContainText('3.66');
  await demo.getByRole('button', { name: /TF-IDF/ }).click();
  await expect(first).toContainText('Fish market');
  await demo.getByRole('button', { name: 'BM25', exact: true }).click();
  // With k1 = 0, copies do not count, and both words are equally rare. So the best two are equal.
  await set(demo.getByLabel(/^k1/), '0');
  const scores = await demo.locator('.hit-score').allTextContents();
  expect(number(scores[0])).toBeCloseTo(2.85, 2);
  expect(scores[1]).toBe(scores[0]);
});

test('bm25: any text is a safe search', async ({ page }) => {
  const { demo } = await openDemo(page, 'bm25', 'bm25-search');
  const field = demo.getByRole('textbox', { name: 'Search' });
  await field.fill('<img src=x onerror=alert(1)>');
  await expect(demo.locator('.hits')).toContainText('No text');
  expect(await demo.locator('img').count()).toBe(0);
  await field.fill('');
  await expect(demo.locator('.hits')).toContainText('No text');
  await field.fill('RIVER, river!');
  await expect(demo.locator('.hits li button')).toHaveCount(6);
});

test('bm25: the weight of a word levels off', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'bm25', 'bm25-curves');
  await set(demo.getByRole('slider', { name: /^Length of the text/ }), '40');
  await set(demo.getByRole('slider', { name: /^Copies/ }), '1');
  await expect(read('weight')).toHaveText('1.00');
  await set(demo.getByRole('slider', { name: /^Copies/ }), '20');
  // 20 · 2.2 / 21.2 = 2.075
  await expect(read('weight')).toHaveText('2.08');
  await expect(read('limit')).toHaveText('2.20');
});

test('bm25: the index finds the same best texts as the search', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'bm25', 'bm25-index');
  await finish(demo);
  await expect(read('read')).toHaveText('12 of 12');
  // Cat and fish, Salmon and Fish market are texts 2, 4 and 5.
  await expect(read('best')).toHaveText('2, 4, 5');
});

test('language model: the training makes it better than counting pairs', async ({ page }) => {
  test.setTimeout(120_000);
  const { demo, read } = await openDemo(page, 'language-model', 'language-model-train');
  await expect(read('weights')).toHaveText((await page.locator('[data-count=weights]').textContent())!);
  await expect.poll(async () => number(await read('step').textContent()), { timeout: 90_000 }).toBeGreaterThan(150);
  await demo.getByRole('button', { name: 'Pause' }).click();
  // A guess has ln 39 = 3.66, and the table of pairs 1.94.
  expect(number(await read('unseen').textContent())).toBeLessThan(1.8);
  await expect(demo.locator('.samples li').first()).toContainText('Step');
  await expect(read('formula').first()).toContainText('so its loss is');
});

test('language model: temperature, top-k and top-p change the next letter', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'language-model', 'language-model-inside');
  await expect(read('possible')).toHaveText(/\d/);
  const field = demo.getByLabel('Text', { exact: true });
  await field.fill('The ');
  await set(demo.getByLabel(/^Top-k/), '3');
  await expect(read('possible')).toHaveText('3');
  await set(demo.getByLabel(/^Temperature/), '0');
  await expect(read('possible')).toHaveText('1');
  await demo.getByRole('button', { name: 'Write one letter' }).click();
  expect(await field.inputValue()).toMatch(/^The [a-z]$/);
  // The model has learned its story, so the best letters make known words.
  await field.fill('The cat sat on the wa');
  await expect(read('picked')).toHaveText('“l”');
});

test('attention: positions tell two colors apart', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'attention', 'attention-steps');
  await finish(demo);
  await expect(read('formula')).toContainText('(0.00, 0.00)');
  await demo.getByLabel('Turn by position').check();
  // Now “plants” takes the value of “green”, which is −1.
  const answer = async () => number((await read('formula').locator('b').last().textContent())!.replace('(', ''));
  await expect.poll(answer).toBeLessThan(-0.8);
  // Without a value for red and green, there is no answer.
  await demo.getByLabel('Value matrix: hue, 1').fill('0');
  await expect.poll(answer).toBeCloseTo(0, 5);
});

test('attention: softmax only sees differences', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'attention', 'attention-softmax');
  await expect(read('best')).toHaveText('0.63');
  await expect(read('sum')).toHaveText('1.00');
  await demo.getByRole('button', { name: 'Add 1 to all scores' }).click();
  await expect(read('best')).toHaveText('0.63');
  await set(demo.getByLabel(/^Temperature/), '0.1');
  await expect(read('best')).toHaveText('1.00');
});

test('attention: rotary scores depend only on the distance', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'attention', 'attention-rotary');
  const before = await read('score').textContent();
  await set(demo.getByLabel(/^Position of the key/), '150');
  await expect(read('query')).toHaveText('153');
  await expect(read('score')).toHaveText(before!);
  await set(demo.getByLabel(/^Words between/), '0');
  await expect(read('score')).toHaveText((await read('still').textContent())!);
});

test('tokenizer: the example with aaabdaaabac', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tokenizer', 'tokenizer-train');
  await demo.getByRole('button', { name: 'aaabdaaabac' }).click();
  await finish(demo);
  // aaab d aaab a c, after three joins.
  await expect(read('tokens')).toHaveText('5');
  await expect(read('vocabulary')).toHaveText('259');
});

test('tokenizer: every text comes back', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tokenizer', 'tokenizer-encode');
  for (const name of ['Japanese', 'Emoji', 'Code', 'French']) {
    await demo.getByRole('button', { name }).click();
    await expect(read('back')).toHaveText('yes');
  }
  await demo.getByLabel('Your text').fill('🐟');
  await expect(read('bytes')).toHaveText('4');
  await expect(read('tokens')).toHaveText('4');
  await demo.getByLabel('Your text').fill('');
  await expect(read('tokens')).toHaveText('0');
});

test('text tools: kitten and sitting', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'text-tools', 'text-tools-distance');
  await expect(demo.locator('[data-value=near] button')).toContainText(['water', 'later']);
  await demo.getByRole('button', { name: 'kitten, sitting' }).click();
  await finish(demo);
  await expect(read('distance')).toHaveText('3');
  await expect(demo.locator('.edits li')).toHaveText(['replace k by s', 'keep i', 'keep t', 'keep t', 'replace e by i', 'keep n', 'insert g']);
  await demo.getByLabel('From').fill('');
  await expect(read('distance')).toHaveText('7');
});

test('text tools: a word pushes the classifier', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'text-tools', 'text-tools-classifier');
  await demo.getByRole('button', { name: 'Click now to win free money' }).click();
  await expect(read('verdict')).toHaveText('Advertisement');
  const message = demo.getByRole('textbox', { name: 'Message' });
  await message.fill('are you home');
  await expect(read('verdict')).toHaveText('Friend');
  // A message without any known word stays in the middle.
  await message.fill('xylophone');
  await expect(read('probability')).toHaveText('50.0%');
  await expect(read('unknown')).toHaveText('xylophone');
});

test('text tools: rows of words', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'text-tools', 'text-tools-ngrams');
  await demo.getByLabel('Text', { exact: true }).fill('the cat and the dog and the cat <b>');
  await expect(read('all')).toHaveText('8');
  // “the” is there three times, and “cat” follows twice.
  await expect(read('formula')).toContainText('2 / 3 = 0.67');
  await demo.getByRole('button', { name: 'Rows of letters' }).click();
  await set(demo.getByLabel(/^Length/), '1');
  await expect(read('all')).toHaveText('35');
});

test('word vectors: animals end up together', async ({ page }) => {
  test.setTimeout(90_000);
  const { demo, read } = await openDemo(page, 'word-vectors', 'word-vectors-train');
  await expect.poll(async () => number(await read('same').textContent()), { timeout: 60_000 }).toBeGreaterThan(25);
  const best = await demo.locator('.bars .bar-name').allTextContents();
  expect(best.slice(0, 3).sort()).toEqual(['cat', 'cow', 'horse']);
  // A guess would have 6 · ln 2 = 4.16. The training goes on, so a slow computer only takes longer.
  await expect.poll(async () => number(await read('loss').textContent()), { timeout: 20_000 }).toBeLessThan(2.5);
});

test('word vectors: one step makes the loss smaller', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'word-vectors', 'word-vectors-pair');
  // σ(1.3 · −0.2 + 0.4 · 1.4) = σ(0.3) = 0.574
  await expect(read('real')).toHaveText('0.57');
  const before = number(await read('loss').textContent());
  await demo.getByRole('button', { name: 'One step' }).click();
  await expect(read('steps')).toHaveText('1');
  expect(number(await read('loss').textContent())).toBeLessThan(before);
});

test('word vectors: the rows of animals are similar', async ({ page }) => {
  const { read } = await openDemo(page, 'word-vectors', 'word-vectors-counts');
  await expect(read('similar')).toContainText('horse');
  await expect(read('similar')).toContainText('cat');
  await expect(read('similar')).toContainText('cow');
});
