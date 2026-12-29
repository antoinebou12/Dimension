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
  'nat-punch': 'udp',
  'p2p-dht': 'p2p',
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

test('udp and p2p: NAT rules, Kademlia DHT, and BitTorrent swarm work', async ({ page }) => {
  const nat = await openDemo(page, 'udp', 'nat-punch');
  await expect(nat.read('path')).toHaveText('Direct P2P (UDP)');
  await nat.demo.getByRole('group', { name: 'Peer A NAT' }).getByRole('button', { name: 'Symmetric' }).click();
  await nat.demo.getByRole('group', { name: 'Peer B NAT' }).getByRole('button', { name: 'Symmetric' }).click();
  await expect(nat.read('path')).toHaveText('Relayed via TURN');

  const dht = await openDemo(page, 'p2p', 'p2p-dht');
  await expect(dht.read('metric2')).toHaveText('Exact match');
  await dht.demo.getByRole('button', { name: 'Gossip' }).click();
  await expect(dht.read('metric2')).toContainText('peers');

  const tor = await openDemo(page, 'torrent', 'torrent');
  await tor.demo.getByRole('button', { name: 'Inject corrupt piece' }).click();
  await expect.poll(async () => number(await tor.read('dropped').textContent())).toBeGreaterThanOrEqual(1);
});
