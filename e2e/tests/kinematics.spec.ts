import { test, expect } from '@playwright/test';
import { colors, open3d } from './3d';

test('kinematics: every solver brings the hand to the target', async ({ page }) => {
  const { problems } = await open3d(page, '/kinematics/');
  expect(await colors(page)).toBeGreaterThan(3);
  const distance = async () => Number(await page.locator('#distance').textContent());
  const solvers = page.getByRole('group', { name: 'Solver of this arm' }).getByRole('button');
  await expect(solvers).toHaveCount(6);
  for (const solver of await solvers.all()) {
    await solver.click();
    await page.getByRole('button', { name: 'Target to the hand' }).click();
    await expect.poll(distance, { message: (await solver.textContent())! }).toBeLessThan(0.1);
  }
  expect(problems).toEqual([]);
});

test('kinematics: the matrix and the list of joints open', async ({ page }) => {
  await open3d(page, '/kinematics/');
  await page.getByText('Matrix of the solver', { exact: true }).click();
  await page.getByRole('button', { name: 'CCD' }).click();
  await expect(page.locator('#matrix-note')).toContainText('has no matrix');
  await page.getByRole('button', { name: 'Jacobian' }).click();
  await expect(page.locator('#matrix-note')).toContainText('one column per joint movement');
  await expect(page.locator('#matrix')).toBeVisible();
  await page.getByText('Joints and your own skeleton').click();
  await expect(page.locator('pre.tree')).toContainText(/\w/);
  for (const arm of ['snake', 'prismatic', 'spherical']) await page.getByLabel('Its joints').selectOption(arm);
  await page.getByRole('button', { name: 'Start again' }).click();
});

test('kinematics: the limits show up, and the targets move on their own', async ({ page }) => {
  await open3d(page, '/kinematics/');
  const photo = async () => (await page.locator('#canvas').screenshot()).toString('base64');
  await expect.poll(async () => (await photo()) === (await photo()), { message: 'the arms come to rest' }).toBe(true);
  for (const name of ['Show how far the joints can turn', 'Keep moving the targets']) {
    const before = await photo();
    const button = page.getByRole('button', { name });
    await button.click();
    await expect(button).toHaveAttribute('aria-pressed', 'true');
    await expect.poll(photo, { message: name }).not.toBe(before);
  }
});

test('kinematics: a skeleton can be loaded', async ({ page }) => {
  await open3d(page, '/kinematics/');
  await page.getByText('Joints and your own skeleton').click();
  const file = (name: string, text: string) => ({ name, mimeType: 'text/plain', buffer: Buffer.from(text) });
  const input = page.getByLabel('Load a skeleton');
  await input.setInputFiles(file('broken.bvh', 'not a skeleton'));
  await expect(page.locator('#bvh-note')).toHaveText('broken.bvh could not be read as BVH.');
  await input.setInputFiles(file('arm.bvh', `HIERARCHY
ROOT Hip
{
  OFFSET 0 0 0
  CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation
  JOINT Knee
  {
    OFFSET 0 60 0
    CHANNELS 3 Zrotation Xrotation Yrotation
    End Site
    {
      OFFSET 0 60 0
    }
  }
}
MOTION
Frames: 1
Frame Time: 0.033333
0 0 0 0 0 0 0 0 0
`));
  await expect(page.locator('#bvh-note')).toHaveText('arm.bvh is loaded.');

  // The solver moves it like the other arms.
  const distance = async () => Number(await page.locator('#distance').textContent());
  await page.getByRole('button', { name: 'Move the targets', exact: true }).click();
  await expect.poll(distance).toBeLessThan(0.05);
});
