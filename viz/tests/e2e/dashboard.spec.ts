import { expect, test } from '@playwright/test';

function collectErrors(page: import('@playwright/test').Page): string[] {
  const errors: string[] = [];
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });
  page.on('pageerror', (e) => errors.push(String(e)));
  return errors;
}

test('training dashboard charts the demo run and opens its replays', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/');
  await page.getByTestId('dashboard').click();
  const charts = page.getByTestId('charts');
  await expect(charts.locator('.chart')).toHaveCount(8);
  await expect(charts.locator('canvas').first()).toBeVisible();
  // Click the middle of the win-rate chart to list replays near that generation.
  const over = charts.locator('.chart').nth(1).locator('.u-over');
  await over.click({ position: { x: 200, y: 80 } });
  const replayButtons = page.locator('.gen-replays button');
  await expect(replayButtons.first()).toBeVisible();
  await replayButtons.first().click();
  await expect(page.getByTestId('arena')).toBeVisible();
  await expect(page.getByTestId('frame')).toHaveText('0');
  await page.screenshot({ path: 'test-results/dashboard-replay.png' });
  expect(errors).toEqual([]);
});

test('audio can be unmuted and played without errors', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/');
  await page.getByTestId('load-sample').click();
  await expect(page.getByTestId('arena')).toBeVisible();
  await page.getByTestId('mute').click();
  await expect(page.getByTestId('mute')).toHaveText('🔊');
  await page.getByTestId('play').click();
  await page.waitForTimeout(1500);
  await page.keyboard.press('m');
  await expect(page.getByTestId('mute')).toHaveText('🔇');
  expect(errors).toEqual([]);
});

test('demo run replays are listed in the library', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('demo-run').click();
  await expect(page.locator('.replay-list tr.clickable')).toHaveCount(10);
});
