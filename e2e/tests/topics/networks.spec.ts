import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  packets: 'packets',
  'packets-checksum': 'packets',
  routing: 'routing',
  'routing-news': 'routing',
  tcp: 'tcp',
  'tcp-sharing': 'tcp',
  'udp-stream': 'udp',
  'udp-delay': 'udp',
  'nat-table': 'nat-traversal',
  'nat-punch': 'nat-traversal',
  gossip: 'p2p',
  'gossip-size': 'p2p',
  'dht-distance': 'dht',
  'dht-lookup': 'dht',
  'dht-store': 'dht',
  'dht-size': 'dht',
  torrent: 'torrent',
});

/** Stops the player at a step, or at the last one. */
async function goTo(demo: Locator, step?: number) {
  const slider = demo.locator('.player input');
  await set(slider, String(step ?? (await slider.getAttribute('max'))));
}

test('packets: each check notices the bits that it covers', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'packets');
  const verdicts = async () => [await read('ethernet').textContent(), await read('ipv4').textContent(), await read('inner').textContent()];
  const flipFirstBit = async (field: string) => {
    const last = Number(await demo.locator('.player input').getAttribute('max'));
    for (let step = 1; step <= last; step++) {
      await goTo(demo, step);
      if ((await read('field').textContent()) === field) break;
    }
    await expect(read('field')).toHaveText(field);
    await demo.getByRole('button', { name: /^Bit 1 of/ }).click();
  };
  expect(await verdicts()).toEqual(['matches', 'matches', 'matches']);
  await flipFirstBit('Destination port');
  expect(await verdicts()).toEqual(['wrong', 'matches', 'wrong']);
  await demo.getByRole('button', { name: 'Repair the bits' }).click();
  await flipFirstBit('Time to live');
  expect(await verdicts()).toEqual(['wrong', 'wrong', 'matches']);
  await demo.getByRole('button', { name: 'Repair the bits' }).click();
  await flipFirstBit('Source address');
  expect(await verdicts()).toEqual(['wrong', 'wrong', 'wrong']);
});

test('packets: a longer text makes a longer packet, and wrong input gets a message', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'packets');
  // 14 + 20 + 8 bytes of headers, 30 of text, and 4 for the check.
  await demo.getByLabel('Text', { exact: true }).fill('x'.repeat(30));
  await expect(read('length')).toHaveText('76 bytes');
  await expect(read('inner')).toHaveText('matches');
  await demo.getByLabel('To address').fill('198.51.100.300');
  await expect(demo.locator('.problem')).not.toBeEmpty();
});

test('packets-checksum: gives the sum of the example in RFC 1071, and zero for the receiver', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'packets', 'packets-checksum');
  await demo.getByRole('button', { name: 'Example of RFC 1071' }).click();
  await goTo(demo);
  await expect(read('sum')).toHaveText('ddf2');
  await expect(read('result')).toHaveText('220d');
  await demo.getByLabel('Swap two words').check();
  await goTo(demo);
  await expect(read('result')).toHaveText('220d');
  await demo.getByLabel('Test it like the receiver').check();
  await goTo(demo);
  await expect(read('result')).toHaveText('0000');
});

test('routing: the longest prefix wins', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'routing');
  await goTo(demo);
  await expect(read('best')).toHaveText('198.51.100.192/26');
  await demo.getByRole('button', { name: 'Remove the route 198.51.100.192/26' }).click();
  await goTo(demo);
  await expect(read('best')).toHaveText('198.51.100.128/25');
  // The field already holds the /32 of this address.
  await demo.getByRole('button', { name: 'Add', exact: true }).click();
  await goTo(demo);
  await expect(read('best')).toHaveText('198.51.100.200/32');
  await expect(read('depth')).toHaveText('32');
  await demo.getByLabel('Address of the packet').fill('10.1.2.3');
  await goTo(demo);
  await expect(read('best')).toHaveText('0.0.0.0/0');
  await demo.getByLabel('Address of the packet').fill('10.1.2');
  await expect(demo.locator('.problem')).not.toBeEmpty();
});

test('routing-news: bad news needs many rounds with distances, and few with a map', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'routing', 'routing-news');
  const rounds: Record<string, number> = {};
  for (const method of ['Distance vector', 'With poisoned reverse', 'Link state']) {
    await demo.getByRole('button', { name: method }).click();
    await demo.getByRole('button', { name: 'Cut A–B' }).click();
    rounds[method] = number(await read('rounds').textContent());
    await goTo(demo);
    // Nobody reaches A any more: the last column only has dashes.
    await expect(demo.locator('tbody td:last-child')).toHaveText(['–', '–', '–', '–', '–']);
  }
  expect(rounds['Distance vector']).toBeGreaterThanOrEqual(14);
  expect(rounds['With poisoned reverse']).toBeLessThan(rounds['Distance vector']);
  expect(rounds['Link state']).toBeLessThanOrEqual(4);
});

test('tcp: everything arrives in spite of losses', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tcp');
  for (const loss of ['6', '15', '0']) {
    await set(demo.getByLabel('Lost on the way'), loss);
    await goTo(demo);
    await expect(read('arrived')).toHaveText('40 of 40');
    const again = number(await read('again').textContent());
    if (loss === '0') expect(again).toBe(0);
    else expect(again).toBeGreaterThan(0);
  }
  // Without losses, the window and the round trip decide.
  const wide = number(await read('speed').textContent());
  expect(wide).toBeLessThanOrEqual(number(await read('limit').textContent()));
  await set(demo.getByLabel('Window of the receiver'), '2');
  await goTo(demo);
  expect(number(await read('speed').textContent())).toBeLessThan(wide / 2);
});

test('tcp-sharing: two equal senders share fairly, and a distant one gets less', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tcp', 'tcp-sharing');
  await goTo(demo);
  expect(number(await read('fairness').textContent())).toBeGreaterThan(0.97);
  expect(number(await read('used').textContent())).toBeGreaterThan(90);
  await demo.getByLabel('The first sender is three times as far away').check();
  await goTo(demo);
  expect(number(await read('fairness').textContent())).toBeLessThan(0.95);
});

test('udp-stream: a lost message holds back the others in TCP only', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'udp', 'udp-stream');
  await set(demo.getByLabel('Some need longer'), '0');
  await goTo(demo);
  // Message 8 is lost: 3 intervals and 3 ways later, its copy is there. The line may be busy for 8 ms.
  await expect(read('udp')).toHaveText('17 of 18');
  await expect(read('tcp')).toHaveText('18 of 18');
  await expect(read('udpAge')).toHaveText('60 ms');
  await expect(read('tcpAge')).toHaveText(/^24\d ms$/);
  // In between, messages have arrived and wait.
  await goTo(demo, 180);
  expect(number(await read('held').textContent())).toBeGreaterThanOrEqual(4);
  await demo.getByRole('button', { name: 'Lose message 3', exact: true }).click();
  await goTo(demo);
  await expect(read('udp')).toHaveText('16 of 18');
  await demo.getByRole('button', { name: 'Lose nothing' }).click();
  await goTo(demo);
  await expect(read('udp')).toHaveText('18 of 18');
});

test('nat-table: only the strict routers throw strangers away', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'nat-traversal', 'nat-table');
  // Lines in the table, letters that came in, and letters that were thrown away.
  const expected: [string, string, string, string][] = [
    ['Full cone', '2', '3', '0'],
    ['Restricted', '2', '2', '1'],
    ['Port restricted', '2', '1', '2'],
    ['Symmetric', '3', '1', '2'],
  ];
  for (const [name, lines, inside, refused] of expected) {
    await demo.getByRole('button', { name, exact: true }).click();
    await goTo(demo);
    await expect(read('lines')).toHaveText(lines);
    await expect(read('inside')).toHaveText(inside);
    await expect(read('refused')).toHaveText(refused);
    await expect(demo.locator('tbody tr')).toHaveCount(Number(lines));
  }
});

test('nat-punch: three pairs of routers need the relay', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'nat-traversal', 'nat-punch');
  await expect(demo.locator('[data-way="relay"]')).toHaveCount(3);
  await expect(read('way')).toHaveText('Direct');
  await goTo(demo);
  await expect(read('refused')).toHaveText('1');
  await demo.getByRole('button', { name: 'Router A Symmetric, router B Port restricted: relay' }).click();
  await goTo(demo);
  await expect(read('way')).toHaveText('Over the relay');
  await expect(read('refused')).toHaveText('4');
  await demo.getByRole('button', { name: 'Router A Symmetric, router B Full cone: direct' }).click();
  await goTo(demo);
  await expect(read('refused')).toHaveText('0');
});

test('gossip: the news reaches everybody who is there', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'p2p', 'gossip');
  await goTo(demo);
  await expect(read('informed')).toHaveText('80 of 80');
  const rounds = number(await read('rounds').textContent());
  expect(rounds).toBeLessThan(12);
  await set(demo.getByLabel('Each one tells'), '5');
  expect(number(await read('rounds').textContent())).toBeLessThan(rounds);
  await demo.getByRole('button', { name: 'A third of the peers leave' }).click();
  await goTo(demo);
  await expect(read('informed')).toHaveText('54 of 54');
});

test('dht-lookup: each round leaves fewer peers and more equal bits', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'dht', 'dht-lookup');
  const needed = number(await read('needed').textContent());
  expect(needed).toBeGreaterThanOrEqual(2);
  expect(needed).toBeLessThanOrEqual(5);
  let [before, bits] = [28, -1];
  for (let step = 0; step <= needed; step++) {
    await goTo(demo, step);
    const left = number(await read('left').textContent());
    const same = number(await read('bits').textContent());
    expect(left).toBeLessThanOrEqual(before);
    expect(same).toBeGreaterThan(bits);
    [before, bits] = [left, same];
  }
  expect(before).toBe(1);
  await expect(read('bits')).toHaveText('8 of 8');
});

test('dht-store: names can be found until all copies are gone', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'dht', 'dht-store');
  await expect(read('found')).toHaveText('6 of 6');
  await expect(read('copies')).toHaveText('3');
  await demo.getByLabel('Another name').fill('cat.png');
  await demo.getByRole('button', { name: 'Store it' }).click();
  await expect(read('found')).toHaveText('7 of 7');
  await demo.getByRole('button', { name: 'Find cat.png' }).click();
  await expect(demo.locator('.caption')).toContainText('found “cat.png”');
  // 28, 19, 13, 9, 6, 4, 3, 2, 1
  for (let i = 0; i < 8; i++) await demo.getByRole('button', { name: 'A third of the peers leave' }).click();
  await expect(read('here')).toHaveText('1 of 28');
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect(read('found')).toHaveText('6 of 6');
});

test('torrent: a corrupt piece is thrown away', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'torrent', 'torrent');
  await demo.getByRole('button', { name: 'Inject corrupt piece' }).click();
  await expect.poll(async () => number(await read('dropped').textContent())).toBeGreaterThanOrEqual(1);
});
