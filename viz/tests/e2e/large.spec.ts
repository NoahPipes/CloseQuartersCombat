import { expect, test } from '@playwright/test';

test('a large-army replay (40 per team) plays with compact team panels and no errors', async ({ page }) => {
  const errors: string[] = [];
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/?replay=./replays/sample_large.cqr');
  await expect(page.getByTestId('arena')).toBeVisible({ timeout: 20000 });
  // Compact grids of health cells instead of 40 rows per team.
  await expect(page.locator('.cells .cell')).toHaveCount(80);
  await expect(page.locator('.tally').first()).toContainText('40/40 alive');
  await page.getByTestId('play').click();
  await page.waitForTimeout(2500);
  expect(Number(await page.getByTestId('frame').textContent())).toBeGreaterThan(60);
  // Clicking a cell selects that soldier (inspector appears).
  await page.locator('.cells .cell').nth(5).click();
  await expect(page.locator('.cells .cell.selected')).toHaveCount(1);
  expect(errors).toEqual([]);
});
