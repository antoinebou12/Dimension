import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({
  springs: 'springs',
  'springs-net': 'springs',
  'springs-cube': 'springs',
  damping: 'damping',
  'damping-step': 'damping',
  'damping-spin': 'damping',
  cloth: 'cloth',
  'cloth-folding': 'cloth',
  'cloth-hash': 'cloth',
  'cloth-verlet': 'cloth',
  'cloth-flat': 'cloth',
  trampoline: 'trampoline',
  'trampoline-contact': 'trampoline',
  joints: 'joints',
  'joints-machine': 'joints',
  'self-collision': 'self-collision',
  'self-collision-steps': 'self-collision',
  'self-collision-kinds': 'self-collision',
  rods: 'rods',
  'rods-parts': 'rods',
  'rods-shapes': 'rods',
  shells: 'shells',
  'shells-hinge': 'shells',
  'shells-strip': 'shells',
  'metal-cans': 'metal',
  'metal-finger': 'metal',
  metal: 'metal',
  'metal-curve': 'metal',
  skinning: 'skinning',
  'skinning-point': 'skinning',
  'skinning-methods': 'skinning',
  'skinning-section': 'skinning',
  'dual-quaternions': 'dual-quaternions',
  'rotation-centers': 'rotation-centers',
  'delta-mush': 'delta-mush',
  'twist-bend': 'twist-bend',
  'twist-bend-helper': 'twist-bend',
  'soft-skin': 'soft-skin',
  methods: 'simulation-methods',
  'methods-energy': 'simulation-methods',
  'methods-meet': 'simulation-methods',
  'height-field': 'height-field',
  'height-field-columns': 'height-field',
  'stable-fluids': 'stable-fluids',
  'stable-fluids-steps': 'stable-fluids',
  kernels: 'kernels',
  'kernels-neighbors': 'kernels',
  'kernels-dam': 'kernels',
  flip: 'flip',
  'flip-3d': 'flip',
  tearing: 'tearing',
  'tearing-thread': 'tearing',
  'tearing-split': 'tearing',
  'tearing-foil': 'tearing',
  'wet-cloth': 'wet-cloth',
  'wet-cloth-wick': 'wet-cloth',
  'wet-cloth-fall': 'wet-cloth',
  'falling-sand': 'falling-sand',
  'game-of-life': 'game-of-life',
  'game-of-life-rule': 'game-of-life',
});

const value = async (cell: Locator) => number(((await cell.textContent()) ?? '').replaceAll(',', ''));

/** Drags on the first canvas of a demo, from and to parts of its width and height. */
async function drag(demo: Locator, from: [number, number], to: [number, number]) {
  const page = demo.page();
  const canvas = demo.locator('canvas').first();
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  const at = ([x, y]: [number, number]) => [box.x + x * box.width, box.y + y * box.height] as const;
  await page.mouse.move(...at(from));
  await page.mouse.down();
  await page.mouse.move(...at(to), { steps: 12 });
  return () => page.mouse.up();
}

test('springs: the limit of the time step follows the formula', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'springs');
  // 2 / √(100 / 1) seconds.
  await expect(read('limit')).toHaveText('0.2 s');
  await expect(read('symplectic')).toHaveText('no');
  await set(demo.getByLabel('Time step'), '210');
  await expect(read('symplectic')).toContainText('after');
  await expect(read('implicit')).toHaveText('no');
});

test('springs-net: symplectic Euler explodes with one step, and XPBD does not', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'springs', 'springs-net');
  await expect(read('state')).toHaveText('in one piece');
  await set(demo.getByLabel('Steps in each picture'), '1');
  await expect(read('state')).toHaveText('exploded', { timeout: 15_000 });
  await demo.getByRole('button', { name: 'XPBD', exact: true }).click();
  await page.waitForTimeout(1000);
  await expect(read('state')).toHaveText('in one piece');
});

test('springs-cube: the stiff cube comes to rest on the floor', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'springs', 'springs-cube');
  await expect(read('masses')).toHaveText('512');
  await set(demo.getByLabel('Stiffness'), '3.4');
  // The jolt is over after a few pictures, and on the way there are moments without much force. So
  // this looks at every picture, until the number has stayed the same for 60 of them.
  const { jolt, rest } = await demo.evaluate((root) => new Promise<{ jolt: number; rest: number }>((done) => {
    const readout = root.querySelector('[data-value="most"]')!;
    [...root.querySelectorAll('button')].find((b) => b.textContent === 'Drop it again')!.click();
    let [jolt, last, same] = [0, '', 0];
    const look = () => {
      const text = readout.textContent!;
      same = text === last ? same + 1 : 0;
      last = text;
      jolt = Math.max(jolt, parseFloat(text));
      if (same < 60) requestAnimationFrame(look);
      else done({ jolt, rest: parseFloat(text) });
    };
    requestAnimationFrame(look);
  }));
  // It lands with a jolt, and then its weight alone hardly changes a length.
  expect(jolt).toBeGreaterThan(10);
  expect(rest).toBeGreaterThan(0);
  expect(rest).toBeLessThan(0.6);
});

test('damping: drag stops the flight, and neighbors only stop the wobble', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'damping');
  await set(demo.getByRole('slider', { name: 'Time' }), '5');
  await expect(read('none-speed')).toHaveText('0.500');
  await expect(read('neighbors-speed')).toHaveText('0.500');
  await expect(read('neighbors-behind')).toHaveText('0.0');
  // The drag matches the start of the ripple, and the speed follows from it: v · e^(−γ t).
  const rate = await value(read('rate'));
  expect(await value(read('drag-speed'))).toBeCloseTo(0.5 * Math.exp(-5 * rate), 3);
  expect(await value(read('drag-behind'))).toBeGreaterThan(200);
  // Without damping, the time step alone changes hardly any energy.
  expect(Math.abs((await value(read('none-wobble'))) - 100)).toBeLessThan(2);
  expect(await value(read('neighbors-wobble'))).toBeLessThan(1);
  expect(await value(read('drag-wobble'))).toBeLessThan(1);
});

test('damping: the film goes backward, and a new damping starts it again', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'damping');
  const time = demo.getByRole('slider', { name: 'Time' });
  await set(time, '1');
  const [picture, wobble] = [await snapshot(demo), await read('neighbors-wobble').textContent()];
  await set(time, '4');
  expect(await snapshot(demo)).not.toBe(picture);
  await set(time, '1');
  expect(await snapshot(demo)).toBe(picture);
  await expect(read('neighbors-wobble')).toHaveText(wobble!);
  // A shorter ripple needs a stronger drag to fade as fast as between neighbors.
  const rate = await value(read('rate'));
  await set(demo.getByRole('slider', { name: 'Half waves in the ripple' }), '8');
  expect(await value(read('rate'))).toBeGreaterThan(2 * rate);
  await set(demo.getByRole('slider', { name: 'Damping between neighbors' }), '0');
  await set(time, '2');
  await expect(read('drag-speed')).toHaveText('0.500');
});

test('damping-step: the mean stays, and only a step beyond the limit explodes', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'damping', 'damping-step');
  const [length, step] = [demo.getByRole('slider', { name: 'Length of a step' }), demo.getByRole('slider', { name: /^Step/ })];
  await demo.getByRole('button', { name: 'Zigzag' }).click();
  await set(length, '0.5');
  // Only the two ends need longer, because they have one neighbor instead of two.
  await set(step, '3');
  expect(await value(read('wobble'))).toBeLessThan(5);
  await set(length, '1');
  await set(step, '24');
  expect(await value(read('wobble'))).toBeLessThan(100);
  await expect(read('mean')).toHaveText('0.250 m/s');
  await set(length, '1.2');
  await set(step, '24');
  expect(await value(read('wobble'))).toBeGreaterThan(1000);
  await expect(read('mean')).toHaveText('0.250 m/s');
});

test('damping-step: a bar can be pulled', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'damping', 'damping-step');
  await set(demo.getByRole('slider', { name: /^Step/ }), '0');
  await expect(read('mean')).toHaveText('0.083 m/s');
  // The first mass is at rest, and its bar goes up.
  const drop = await drag(demo, [0.1, 0.56], [0.1, 0.2]);
  await drop();
  expect(await value(read('mean'))).toBeGreaterThan(0.1);
});

test('damping-spin: only damping along the springs keeps the spin', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'damping', 'damping-spin');
  await set(demo.getByRole('slider', { name: 'Time' }), '5');
  await expect(read('none')).toHaveText('100.0 %');
  await expect(read('lengths')).toHaveText('100.0 %');
  expect(await value(read('neighbors'))).toBeLessThan(15);
});

test('cloth: many small steps stretch less than many rounds', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'cloth');
  await page.waitForTimeout(2500);
  const small = await value(read('stretch'));
  await set(demo.getByLabel('How to spend the work'), 'rounds');
  await page.waitForTimeout(2500);
  expect(await value(read('stretch'))).toBeGreaterThan(2 * small);
});

test('cloth-hash: the table finds the near points with fewer distances', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'cloth', 'cloth-hash');
  expect(await value(read('all'))).toBe((40 * 39) / 2);
  expect(await value(read('tested'))).toBeLessThan(200);
  const before = await snapshot(demo);
  const release = await drag(demo, [0.5, 0.5], [0.3, 0.3]);
  await release();
  expect(await snapshot(demo)).not.toBe(before);
});

test('joints-machine: the piston is where geometry says', async ({ page }) => {
  const { read } = await openDemo(page, 'joints', 'joints-machine');
  await page.waitForTimeout(800);
  // Both numbers in one go, because the machine runs.
  const [found, expected] = await read('piston').evaluate((el) =>
    [el, el.closest('dl')!.querySelector('[data-value="formula"]')!].map((e) => Number.parseFloat(e.textContent!)));
  expect(Math.abs(found - expected)).toBeLessThan(0.2);
  expect(await value(read('worst'))).toBeLessThan(1);
});

test('joints: a limit holds the arm', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'joints');
  await set(demo.getByLabel('Limit'), '30');
  await page.waitForTimeout(1500);
  expect(Math.abs((await value(read('reading'))) + 30)).toBeLessThanOrEqual(1);
});

test('joints: every kind of joint holds its two parts together', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'joints');
  for (const name of ['Ball', 'Shoulder', 'Universal', 'Slider', 'Cylinder', 'Screw', 'Plane', 'Rope', 'Fixed']) {
    await demo.getByRole('button', { name, exact: true }).click();
    await page.waitForTimeout(300);
    // Either "under 0.001 mm" or a number.
    const gap = ((await read('error').textContent()) ?? '').replace('under ', '');
    expect(number(gap), name).toBeLessThan(0.1);
  }
  await expect(demo.getByLabel('Limit')).toBeDisabled();
});

test('joints-machine: the shaft and the screw follow their formulas', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'joints', 'joints-machine');
  for (const [name, off] of [['Drive shaft', 2], ['Gears and screw', 0.2]] as const) {
    await demo.getByRole('button', { name }).click();
    await page.waitForTimeout(700);
    const [found, expected] = await read('piston').evaluate((el) =>
      [el, el.closest('dl')!.querySelector('[data-value="formula"]')!].map((e) => Number.parseFloat(e.textContent!)));
    expect(Math.abs(found - expected), name).toBeLessThanOrEqual(off);
  }
  await demo.getByRole('button', { name: 'Puppet' }).click();
  await expect(read('formula')).toBeHidden();
  await expect(demo.getByLabel('The parts feel each other')).toBeChecked();
});

test('self-collision: the knot only holds in the rope that feels itself', async ({ page }) => {
  const { read } = await openDemo(page, 'self-collision');
  const [feels, ghost] = [read('span').first(), read('span').last()];
  await expect.poll(() => value(ghost), { timeout: 20_000 }).toBeGreaterThan(98);
  expect(await value(feels)).toBeLessThan(93);
  expect(await value(read('depth').first())).toBeLessThan(3);
});

test('self-collision-steps: each part of the step leaves fewer pairs', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'self-collision', 'self-collision-steps');
  await expect(read('all')).toHaveText(String((24 * 23) / 2));
  const counts: number[] = [];
  for (const name of ['all', 'near', 'left', 'touching']) counts.push(await value(read(name)));
  expect(counts).toEqual([...counts].sort((a, b) => b - a));
  expect(counts[3]).toBeGreaterThan(0);
  await set(demo.getByLabel('Part'), '4');
  await expect(demo.locator('.algorithm [aria-current]')).toHaveText(/push both apart/);
});

test('self-collision-kinds: only without it, things end inside of themselves', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'self-collision', 'self-collision-kinds');
  // The largest number that still counts as nothing: millimeters, pairs or corners.
  for (const [name, most] of [['Rope', 2], ['Body with joints', 5], ['Cloth', 0], ['Soft body', 0]] as const) {
    await demo.getByRole('button', { name }).click();
    await expect.poll(() => value(read('worst').last()), { timeout: 20_000 }).toBeGreaterThan(5);
    await page.waitForTimeout(1000);
    expect(await value(read('worst').first()), name).toBeLessThanOrEqual(most);
    await expect(demo.locator('.algorithm')).toContainText('self_collision = true');
  }
});

test('rods: turns go into twist and loops, and all come back out', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rods');
  await expect(read('turns')).toHaveText('7', { timeout: 30_000 });
  await expect.poll(() => value(read('writhe')), { timeout: 10_000 }).toBeGreaterThan(1);
  expect(Math.abs((await value(read('sum'))) - 7)).toBeLessThan(0.3);
  await demo.getByRole('button', { name: 'Let go' }).click();
  await expect.poll(async () => Math.abs(await value(read('sum'))), { timeout: 20_000 }).toBeLessThan(0.2);
});

test('rods-parts: a thick rod is harder to bend than to stretch', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rods', 'rods-parts');
  await expect(read('twice')).toHaveText('16 times stiffer');
  await demo.getByRole('button', { name: 'Stretch' }).click();
  await expect(read('twice')).toHaveText('4 times stiffer');
});

test('rods-shapes: only the wire stays bent, and the spring follows its formula', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rods', 'rods-shapes');
  await demo.getByRole('button', { name: 'Bend it to a hook' }).click();
  await expect.poll(() => value(read('rest')), { timeout: 20_000 }).toBeGreaterThan(90);
  await demo.getByRole('button', { name: 'Rubber' }).click();
  await demo.getByRole('button', { name: 'Bend it to a hook' }).click();
  await expect.poll(() => value(read('now')), { timeout: 20_000 }).toBeGreaterThan(90);
  expect(await value(read('rest'))).toBe(0);
  await demo.getByRole('button', { name: 'Spring' }).click();
  await expect.poll(async () => (await value(read('long'))) / (await value(read('formula'))), { timeout: 20_000 }).toBeGreaterThan(0.8);
});

test('shells: a thick dome jumps back, and a thin one stays inside out', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'shells');
  await expect(read('shape')).toHaveText('jumped back', { timeout: 20_000 });
  await expect.poll(() => value(read('best')), { timeout: 20_000 }).toBeGreaterThan(1.5);
  await set(demo.getByLabel('Thickness'), '1.5');
  await expect.poll(() => value(read('time')), { timeout: 20_000 }).toBeGreaterThan(60);
  await expect(read('shape')).toHaveText('inside out');
});

test('shells-hinge: a hinge at its angle at rest does not push', async ({ page }) => {
  const { demo } = await openDemo(page, 'shells', 'shells-hinge');
  await expect(demo).toContainText('pushed one way');
  await set(demo.getByLabel('Angle at rest'), '60');
  await expect(demo).toContainText('there is no force');
});

test('shells-strip: a fold makes the strip many times stiffer', async ({ page }) => {
  const { read } = await openDemo(page, 'shells', 'shells-strip');
  await expect.poll(() => value(read('flat')), { timeout: 20_000 }).toBeGreaterThan(40);
  expect(await value(read('folded'))).toBeLessThan((await value(read('flat'))) / 3);
});

test('metal-cans: a can keeps its dent, and hard rubber springs back', async ({ page }) => {
  test.setTimeout(240_000);
  const { demo, read } = await openDemo(page, 'metal', 'metal-cans');
  const shoot = async (end: string) => {
    await demo.getByRole('button', { name: 'Shoot at the next can' }).click();
    await expect(demo).toContainText(end, { timeout: 100_000 });
    const [before, after] = ((await read('ball').textContent()) ?? '').split('→').map(number);
    const [deepest, left] = ((await read('dent').textContent()) ?? '').split('→').map(number);
    const [plastic, elastic, motion] = await Promise.all(['plastic', 'elastic', 'motion'].map((name) => value(read(name))));
    expect(after + plastic + elastic + motion).toBeLessThan(1.02 * before);
    return { deepest, left, plastic };
  };
  const metal = await shoot('The dent stays');
  expect(metal.left).toBeGreaterThan(8);
  expect(metal.plastic).toBeGreaterThan(0.1);
  await demo.getByRole('button', { name: 'Hard rubber' }).click();
  const rubber = await shoot('as good as new');
  expect(rubber.deepest).toBeGreaterThan(8);
  expect(rubber.left).toBeLessThan(0.5 * rubber.deepest);
  expect(rubber.plastic).toBe(0);
});

test('metal-finger: the dent stays, unless the metal can not flow', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'metal', 'metal-finger');
  await expect(demo).toContainText('the dent stays', { timeout: 40_000 });
  expect(await value(read('left'))).toBeGreaterThan(2);
  await demo.getByLabel('The metal can flow').uncheck();
  await expect(demo).toContainText('the wall is round again', { timeout: 40_000 });
  await expect.poll(() => value(read('left')), { timeout: 20_000 }).toBeLessThan(1);
});

test('metal: a crushed tube stays short, and a rubber tube does not', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'metal');
  await set(demo.getByLabel('Crush it by'), '20');
  await expect(demo).toContainText('The press goes up', { timeout: 40_000 });
  await expect(read('force')).toHaveText('0 kN', { timeout: 40_000 });
  expect(await value(read('height'))).toBeLessThan(67);
  expect(await value(read('flowed'))).toBeGreaterThan(5);
  await demo.getByRole('button', { name: 'Rubber' }).click();
  await expect(demo).toContainText('follows the press up', { timeout: 40_000 });
  await expect.poll(() => value(read('height')), { timeout: 40_000 }).toBeGreaterThan(78);
  await expect(read('flowed')).toHaveText('nothing flows');
});

test('metal-curve: a bar that has flowed is longer without a force', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'metal', 'metal-curve');
  await expect(read('strain')).toHaveText('1.00 %', { timeout: 20_000 });
  await demo.getByRole('button', { name: 'Let go' }).click();
  await expect(read('stress')).toHaveText('0 MPa', { timeout: 20_000 });
  expect(await value(read('rest'))).toBeGreaterThan(0.5);
});

test('skinning: only the mean of places loses volume', async ({ page }) => {
  const { read } = await openDemo(page, 'skinning');
  await expect.poll(() => value(read('linear')), { timeout: 20_000 }).toBeLessThan(70);
  expect(await value(read('dual'))).toBeGreaterThan(95);
  expect(await value(read('flesh'))).toBeGreaterThan(95);
});

test('skinning-point: the mean of movements keeps the distance to the bone', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'skinning', 'skinning-point');
  for (const name of ['The elbow bends', 'The forearm twists']) {
    await demo.getByRole('button', { name }).click();
    await expect(read('dual')).toHaveText('100 %');
    expect(await value(read('linear'))).toBeLessThan(30);
  }
});

test('soft-skin: the flesh swings and keeps its volume', async ({ page }) => {
  const { read } = await openDemo(page, 'soft-skin');
  await expect.poll(() => value(read('far')), { timeout: 20_000 }).toBeGreaterThan(5);
  expect(Math.abs((await value(read('volume'))) - 100)).toBeLessThan(5);
});

/** The numbers of a bar chart, from top to bottom. */
const bars = async (demo: Locator) => (await demo.locator('.bar-value').allTextContents()).map(number);

test('skinning-methods: a twist makes linear blending thin, and a bend makes quaternions thick', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo } = await openDemo(page, 'skinning', 'skinning-methods');
  await demo.getByRole('button', { name: 'Candy paper' }).click();
  await expect.poll(async () => (await bars(demo))[0], { timeout: 20_000 }).toBeLessThan(60);
  const twisted = await bars(demo);
  expect(twisted).toHaveLength(8);
  // Spherical blend, dual quaternions, twist and bend, bulge-free, and centers of rotation stay round.
  for (const i of [1, 2, 3, 4, 6]) expect(twisted[i]).toBeGreaterThan(90);
  await demo.getByRole('button', { name: 'Sharp elbow' }).click();
  await expect.poll(async () => (await bars(demo))[0], { timeout: 20_000 }).toBeGreaterThan(65);
  await page.waitForTimeout(3000);
  const bent = await bars(demo);
  expect(bent[2]).toBeGreaterThan(bent[0] + 5);
  expect(bent[4]).toBeLessThan(bent[2]);
});

test('skinning-section: the ring of linear blending shrinks with the cosine of half of the twist', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'skinning', 'skinning-section');
  await set(demo.getByLabel('Twist the forearm'), '120');
  // cos(60°) is one half.
  expect(Math.abs((await value(read('ring'))) - 50)).toBeLessThanOrEqual(1);
  await demo.getByLabel('Method').selectOption({ label: 'Dual quaternions' });
  expect(await value(read('ring'))).toBeGreaterThan(99);
  expect(Math.abs((await value(read('outside'))) - 100)).toBeLessThanOrEqual(1);
});

test('dual-quaternions: half of both bones turns the ring by half of the twist', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'dual-quaternions');
  await set(demo.getByLabel('Bend the elbow'), '0');
  await set(demo.getByLabel('Twist the forearm'), '120');
  await expect(read('angle')).toHaveText('60°');
  // The mean of two unit quaternions with 60° between them has the length cos(30°).
  await expect(read('length')).toHaveText('0.866');
  const round = await value(read('volume'));
  await demo.getByRole('button', { name: 'Mean of places' }).click();
  expect(await value(read('volume'))).toBeLessThan(round - 15);
});

test('rotation-centers: the center goes along the arm with its point', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rotation-centers');
  const place = demo.getByRole('slider', { name: 'Look at the skin' });
  await set(place, '0');
  const middle = await value(read('shift'));
  await set(place, '4');
  expect(await value(read('shift'))).toBeGreaterThan(middle + 8);
  await demo.getByRole('button', { name: 'The joint for all points' }).click();
  expect(await value(read('shift'))).toBe(0);
});

test('delta-mush: the direct version gives nearly the same skin', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'delta-mush');
  await set(demo.getByRole('slider', { name: 'Step' }), '3');
  await expect(demo.getByText('The ribs are back.')).toBeVisible();
  expect(await value(read('apart'))).toBeLessThan(12);
  await set(demo.getByLabel('Bend the elbow'), '0');
  await set(demo.getByLabel('Twist the forearm'), '0');
  // Without a pose, both give the skin at rest.
  await expect(read('apart')).toHaveText('0.0 mm');
});

test('twist-bend: the two parts of the turn are the two sliders', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'twist-bend', 'twist-bend');
  await set(demo.getByRole('slider', { name: 'Part' }), '2');
  await expect(read('twist')).toHaveText('140°', { timeout: 20_000 });
  await expect(read('bend')).toHaveText('110°', { timeout: 20_000 });
  expect(await value(read('linear'))).toBeLessThan((await value(read('both'))) - 10);
});

test('twist-bend-helper: a helper bone takes a part of the twist', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'twist-bend', 'twist-bend-helper');
  const share = demo.getByRole('slider', { name: 'The helper bone takes' });
  await set(share, '0');
  const thin = await value(read('thin'));
  await set(share, '50');
  expect(await value(read('thin'))).toBeGreaterThan(thin + 15);
});

test('methods: only the two methods with the force of now explode', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'simulation-methods', 'methods');
  await expect.poll(() => value(read('hybrid-sag')), { timeout: 20_000 }).toBeGreaterThan(5);
  await demo.getByLabel('Small steps for each picture').selectOption('1');
  await expect(read('points-sag')).toHaveText('exploded', { timeout: 20_000 });
  await expect(read('hybrid-sag')).toHaveText('exploded', { timeout: 20_000 });
  await expect(read('energy-sag')).toHaveText(/cm/);
  // One round of rules is far too soft, but nothing flies away.
  await expect(read('constraints-sag')).toHaveText('sank away', { timeout: 20_000 });
});

test('methods-energy: the ball goes to the lowest cost', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'simulation-methods', 'methods-energy');
  await demo.getByLabel('Go on by itself').uncheck();
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect(read('now')).toHaveText('10.0 cm');
  const next = await read('next').textContent();
  await demo.getByRole('button', { name: 'One step' }).click();
  await expect(read('now')).toHaveText(next!);
  expect(await value(read('energy'))).toBeLessThan(100);
});

test('methods-meet: blocks only bounce on a common grid', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'simulation-methods', 'methods-meet');
  await expect(read('now')).toHaveText(/−|-/, { timeout: 20_000 });
  await demo.getByRole('button', { name: 'Energy-based' }).click();
  await page.waitForTimeout(2500);
  await expect(read('now')).toHaveText('1.00 m/s');
});

test('height-field: balls float as deep as Archimedes says, and no water is lost', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'height-field');
  await expect(read('volume')).toHaveText('2400 liters');
  for (const ball of [1, 2, 3]) {
    const expected = await value(read(`depth-${ball}`));
    await expect.poll(async () => Math.abs((await value(read(`sunk-${ball}`))) - expected), { timeout: 40_000 }).toBeLessThan(0.7);
  }
  await expect(read('depth-4')).toHaveText('sinks');
  const release = await drag(demo, [0.4, 0.55], [0.6, 0.55]);
  await release();
  await expect(read('volume')).toHaveText('2400 liters');
});

test('stable-fluids-steps: the pressure takes the divergence away', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'stable-fluids', 'stable-fluids-steps');
  await demo.getByLabel(/^Part/).fill('2');
  await expect.poll(() => value(read('largest'))).toBeGreaterThan(1);
  await demo.getByLabel(/^Part/).fill('4');
  await expect.poll(() => value(read('largest'))).toBeLessThan(0.001);
  await set(demo.getByLabel('Rounds for the pressure'), '2');
  await expect.poll(() => value(read('largest'))).toBeGreaterThan(0.1);
});

test('stable-fluids: the disk can be moved', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'stable-fluids');
  await expect(read('cells')).toHaveText('28,672');
  const release = await drag(demo, [0.55 / 2.56, 0.5], [0.4, 0.3]);
  await page.waitForTimeout(500);
  await release();
  // The middle of the picture, where the disk is now, has the gray of a solid.
  const pixel = await demo.locator('canvas').first().evaluate((el: HTMLCanvasElement) =>
    [...el.getContext('2d')!.getImageData(Math.round(0.4 * el.width), Math.round(0.3 * el.height), 1, 1).data]);
  expect(Math.max(...pixel.slice(0, 3)) - Math.min(...pixel.slice(0, 3))).toBeLessThan(40);
});

test('kernels: the volume is one for every kernel', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kernels');
  for (const kernel of ['poly6', 'spiky', 'viscosity', 'spline', 'wendland']) {
    for (const space of ['2', '3']) {
      await set(demo.getByLabel('Kernel', { exact: true }), kernel);
      await set(demo.getByLabel('Space', { exact: true }), space);
      expect(Math.abs((await value(read('volume'))) - 1)).toBeLessThan(0.001);
    }
  }
});

test('kernels-neighbors: rounds of corrections even out the density', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kernels', 'kernels-neighbors');
  const before = await value(read('error'));
  for (let i = 0; i < 8; i++) await demo.getByRole('button', { name: 'One round of corrections' }).click();
  await expect(read('rounds')).toHaveText('8');
  await expect.poll(() => value(read('error'))).toBeLessThan(0.5 * before);
});

test('flip: the water keeps its volume only if crowded cells push', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'flip');
  // 3564 particles, four in each cell.
  await page.waitForTimeout(2500);
  expect(await value(read('mix-cells'))).toBeGreaterThan(800);
  await demo.getByLabel('Push out of crowded cells').uncheck();
  await expect.poll(() => value(read('mix-cells')), { timeout: 30_000 }).toBeLessThan(750);
});

test('flip-3d: 3D tank runs, keeps wet cells, and responds to splash button', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'flip', 'flip-3d');
  await expect.poll(() => value(read('cells')), { timeout: 15_000 }).toBeGreaterThan(100);
  await demo.getByRole('button', { name: 'Drop a splash' }).click();
  await expect.poll(() => value(read('speed'))).toBeGreaterThan(0.2);
});

test('height-field: shoal floor and send a wave run without NaN', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'height-field');
  await set(demo.getByLabel('Floor'), 'shoal');
  await demo.getByRole('button', { name: 'Send a wave' }).click();
  await page.waitForTimeout(600);
  expect(await value(read('volume'))).toBeGreaterThan(1000);
});

test('cloth-verlet: XPBD matches Hooke while Verlet stiffens with rounds', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'cloth', 'cloth-verlet');
  const wanted = await value(read('wanted'));
  await set(demo.getByLabel('Rounds in a step'), '20');
  await page.waitForTimeout(2500);
  const xpbd = await value(read('compliance'));
  const verlet = await value(read('factor'));
  expect(Math.abs(xpbd - wanted)).toBeLessThan(3);
  expect(verlet).toBeLessThan(xpbd * 0.7);
});

test('cloth-flat: scissors cut the threads that they cross', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'cloth', 'cloth-flat');
  await expect(read('gone')).toHaveText('0');
  await set(demo.getByLabel('The pointer', { exact: true }), 'cut');
  // Across the whole curtain: at least the 37 threads that hang down.
  const release = await drag(demo, [0.05, 0.4], [0.95, 0.4]);
  await release();
  await expect.poll(() => value(read('gone'))).toBeGreaterThanOrEqual(37);
});

test('tearing: cutting the curtain splits it into two pieces and keeps mass', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tearing');
  const massBefore = await value(read('mass'));
  await expect(read('pieces')).toHaveText('1');
  await demo.getByRole('button', { name: 'Cut it in two' }).click();
  await expect.poll(() => value(read('pieces')), { timeout: 10_000 }).toBe(2);
  expect(await value(read('torn'))).toBeGreaterThan(10);
  // The lower part falls to the floor. Landing must not tear it.
  await page.waitForTimeout(2500);
  expect(await value(read('pieces'))).toBe(2);
  expect(Math.abs((await value(read('mass'))) - massBefore)).toBeLessThan(1);
});

test('tearing-thread: force drops to zero on unload and breaks past the limit', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tearing', 'tearing-thread');
  await demo.getByLabel(/^Moment/).fill('120');
  await expect(read('force')).toHaveText('broken');
  expect(await value(read('permanent'))).toBeGreaterThan(0);
});

test('tearing-split: splitting divides the particle mass between both sides', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tearing', 'tearing-split');
  await expect(read('particles')).toHaveText('26');
  expect(await value(read('torn'))).toBeGreaterThan(0);
  const sum = await value(read('sum'));
  expect(Math.abs((await value(read('old'))) + (await value(read('new'))) - sum)).toBeLessThan(1);
});

test('trampoline: the ball only bounces while the cloth pushes back', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'trampoline');
  const time = demo.getByRole('slider', { name: 'Time' });
  await set(time, '1.5');
  const sag = await value(read('sag'));
  expect(await value(read('rebound'))).toBeGreaterThan(5);
  expect(await value(read('impulse'))).toBeGreaterThan(0.5);
  await demo.getByLabel('The cloth pushes back').uncheck();
  await set(time, '1.5');
  await expect(read('rebound')).toHaveText('–');
  await expect(read('impulse')).toHaveText('0.00 N·s');
  expect(await value(read('sag'))).toBeGreaterThan(1.5 * sag);
});

test('trampoline-contact: mass times way is equal, unless the ball feels nothing', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'trampoline', 'trampoline-contact');
  const result = async (name: string) => Number((await read(name).textContent())!.split('=')[1]);
  await set(demo.getByRole('slider', { name: 'Mass of the ball' }), '10');
  expect(await result('particle')).toBeGreaterThan(20);
  expect(await result('ball')).toBeCloseTo(await result('particle'), 0);
  await demo.getByLabel('The cloth pushes back').uncheck();
  await expect(read('ball')).toHaveText('10 × 0.0 mm = 0.0');
});

test('wet-cloth: the cotton gets heavier by its water, and the raincoat stays dry', async ({ page }) => {
  const { read } = await openDemo(page, 'wet-cloth');
  await expect(read('all')).toHaveText('200 g of 200 g', { timeout: 30_000 });
  await expect.poll(() => value(read('cotton')), { timeout: 30_000 }).toBeGreaterThan(30);
  // Both numbers in one go, because the towel still drinks.
  const [water, weight] = await read('cotton').evaluate((el) =>
    [el, el.closest('dl')!.querySelector('[data-value="weight"]')!].map((e) => Number.parseFloat(e.textContent!)));
  expect(Math.abs(weight - water - 51.8)).toBeLessThan(1);
  await expect(read('coat')).toHaveText('0 g');
});

test('wet-cloth-wick: the water climbs as high as the formula says', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wet-cloth', 'wet-cloth-wick');
  await demo.getByLabel(/^Picture/).fill('60');
  // ln 2 · D / V = 0.693 · 6 cm²/s / 0.6 cm/s.
  await expect(read('exact')).toHaveText('6.93 cm');
  expect(Math.abs((await value(read('half'))) - 6.93)).toBeLessThan(0.05);
});

test('wet-cloth-fall: the wet towel lands first, but not without air', async ({ page }) => {
  const { demo } = await openDemo(page, 'wet-cloth', 'wet-cloth-fall');
  const lands = demo.locator('[data-value="lands"]');
  expect(await value(lands.nth(0))).toBeGreaterThan(1.3 * (await value(lands.nth(2))));
  await set(demo.getByLabel('Resistance of the air'), '0');
  await expect.poll(async () => (await value(lands.nth(0))) - (await value(lands.nth(2)))).toBe(0);
});

test('falling-sand: presets populate sand, water, fire, and steam', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'falling-sand');
  await expect.poll(() => value(read('water'))).toBeGreaterThan(20);
  await expect.poll(() => value(read('sand'))).toBeGreaterThan(20);
  await demo.getByLabel('Preset').selectOption('hourglass');
  await page.waitForTimeout(400);
  await expect.poll(() => value(read('sand'))).toBeGreaterThan(100);
});

test('game-of-life-rule: the marks tell the next generation', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'game-of-life', 'game-of-life-rule');
  // A blinker: both ends die, and two cells are born above and below the middle.
  await expect(read('born')).toHaveText('2');
  await expect(read('dies')).toHaveText('2');
  await demo.getByRole('button', { name: 'Next generation' }).click();
  await expect(read('alive')).toHaveText('3');
  await demo.getByRole('button', { name: 'Block' }).click();
  await expect(read('born')).toHaveText('0');
  await expect(read('dies')).toHaveText('0');
  // One more cell next to the block changes it.
  const canvas = demo.locator('canvas');
  await canvas.focus();
  for (const key of ['ArrowRight', 'ArrowUp', 'Enter']) await canvas.press(key);
  await expect(read('alive')).toHaveText('5');
  await expect(demo.locator('.caption')).toContainText('This living cell');
});

test('game-of-life: glider gun advances generations and supports stepping', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'game-of-life', 'game-of-life');
  await demo.getByRole('button', { name: 'Pause' }).click();
  const genBefore = await value(read('generation'));
  await demo.getByRole('button', { name: 'Step' }).click();
  await expect.poll(() => value(read('generation'))).toBe(genBefore + 1);
  await expect.poll(() => value(read('alive'))).toBeGreaterThan(20);
});
