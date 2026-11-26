import { expect, test } from '@playwright/test';

// SPEC 20.2: open the app, load the sample replay, play for 3 seconds, take a screenshot,
// check there are no console errors and that the frame counter advanced.
test('loads and plays the sample replay without console errors', async ({ page }) => {
  const errors: string[] = [];
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/');
  await expect(page.locator('h1')).toContainText('CloseQuartersCombat');
  await page.getByTestId('load-sample').click();
  await expect(page.getByTestId('arena')).toBeVisible();
  const frame = page.getByTestId('frame');
  await expect(frame).toHaveText('0');
  await page.getByTestId('play').click();
  await page.waitForTimeout(3000);
  const advanced = Number(await frame.textContent());
  expect(advanced).toBeGreaterThan(60);
  await page.screenshot({ path: 'test-results/smoke.png' });
  expect(errors).toEqual([]);
});
