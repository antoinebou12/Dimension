import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  sha256: 'sha256',
  'sha256-avalanche': 'sha256',
  blockchain: 'blockchain',
  'blockchain-genesis': 'blockchain',
  'blockchain-merkle': 'blockchain',
  'blockchain-fork': 'blockchain',
  raft: 'raft',
});

/** Stops the player at the last step. */
async function goToEnd(demo: Locator) {
  const slider = demo.locator('.player input');
  await set(slider, (await slider.getAttribute('max'))!);
}

test('sha256: gives the published hashes', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sha256');
  await expect(read('digest')).toHaveText('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
  const text = demo.getByLabel('Text', { exact: true });
  await text.fill('');
  await expect(read('digest')).toHaveText('e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855');
  await text.fill('abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq');
  await expect(read('digest')).toHaveText('248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1');
  await expect(read('blocks')).toHaveText('2');
});

test('sha256-avalanche: one letter changes about half of the bits', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sha256', 'sha256-avalanche');
  await goToEnd(demo);
  await expect(read('input')).toHaveText('1');
  const changed = number(await read('now').textContent());
  expect(changed).toBeGreaterThan(95);
  expect(changed).toBeLessThan(161);
  const average = number(await read('average').textContent());
  expect(Math.abs(average - 128)).toBeLessThan(4);
  await demo.getByLabel('Second text').fill(await demo.getByLabel('First text').inputValue());
  await goToEnd(demo);
  await expect(read('now')).toHaveText('0');
});

test('blockchain: a changed block breaks all later ones until they are mined again', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'blockchain');
  await set(demo.getByLabel('Zero bits that a hash needs'), '10');
  const states = demo.locator('.blocks h3 span');
  await expect(states).toHaveText(['valid', 'valid', 'valid', 'valid'], { timeout: 30_000 });
  await expect(read('expected')).toHaveText('1,024');
  await demo.getByLabel('Text of block 2').fill('Tuesday: snow');
  await expect(states).toHaveText(['valid', 'broken', 'broken', 'broken']);
  await demo.getByRole('button', { name: 'Mine the broken blocks' }).click();
  await expect(states).toHaveText(['valid', 'valid', 'valid', 'valid'], { timeout: 30_000 });
});

test('blockchain-genesis: hashes the first Bitcoin block to its famous hash', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'blockchain', 'blockchain-genesis');
  const famous = '000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f';
  await expect(read('genesis')).toHaveText(famous);
  await expect(read('solved')).toHaveText('yes');
  await demo.getByRole('button', { name: 'Add 1 second' }).click();
  await expect(read('meaning')).toContainText('3 January 2009');
  await expect(read('genesis')).not.toHaveText(famous);
  await expect(read('solved')).toHaveText('no');
  await demo.getByRole('button', { name: 'Original' }).click();
  await expect(read('genesis')).toHaveText(famous);
});

test('blockchain-merkle: a proof fits to its entry only, and the last entry can be there twice', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'blockchain', 'blockchain-merkle');
  await expect(read('hashes')).toHaveText('3');
  await expect(read('result')).toHaveText('yes');
  const root = (await read('root').textContent())!;
  await demo.getByLabel('Write the last entry twice').check();
  await expect(read('root')).toHaveText(root);
  await demo.getByLabel('Lie about this entry').check();
  await expect(read('result')).toHaveText('no');
});

test('blockchain-fork: slow news costs blocks', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'blockchain', 'blockchain-fork');
  const lost = async (delay: string) => {
    await set(demo.getByLabel('Delay of the news'), delay);
    return number(await read('long').textContent());
  };
  expect(await lost('0')).toBe(0);
  const few = await lost('5');
  expect(few).toBeGreaterThan(0);
  expect(await lost('100')).toBeGreaterThan(5 * few);
});

test('raft: a majority goes on without the others, and a minority commits nothing', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'raft');
  const committed = async () => number(await read('committed').textContent());
  const more = async (than: number) => expect.poll(committed, { timeout: 30_000 }).toBeGreaterThan(than);
  await set(demo.getByLabel('Milliseconds in one second'), '400');
  await more(3);

  // The other side needs a new leader before it can commit again.
  const term = number(await read('term').textContent());
  await demo.getByRole('button', { name: 'Cut the network' }).click();
  await expect.poll(async () => number(await read('term').textContent()), { timeout: 30_000 }).toBeGreaterThan(term);
  await more((await committed()) + 3);
  await demo.getByRole('button', { name: 'Repair the network' }).click();

  // Three of five stop, so the last two have no majority.
  for (const id of [1, 2, 3]) await demo.getByRole('button', { name: `Computer ${id}` }).click();
  await expect(demo.locator('.caption')).toContainText('Only 2 of 5 computers run');
  const before = await committed();
  await page.waitForTimeout(2000);
  expect(await committed()).toBe(before);
  await demo.getByRole('button', { name: 'Computer 1' }).click();
  await more(before);
});
